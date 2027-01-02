#define _GNU_SOURCE

#include "sound_read_alac.h"

#include <stdlib.h>
#include <string.h>

#include "bytes.h"
#include "sound_read_bits.h"

#define ORDER_MAX 32

//
// What the encoder chose
//

bool alac_look(struct alac *a, const struct mp4 *m, bool *damaged)
{
	struct mp4_part s = mp4_setting(m, "alac");

	*damaged = false;
	if (!mp4_is(m, "alac") || s.len < 28)
		return false;
	s.at += 4;
	a->block = get_be32(s.at);
	a->bits = s.at[5];
	a->change = s.at[6];
	a->mean = s.at[7];
	a->most = s.at[8];
	a->channels = s.at[9];
	a->rate = get_be32(s.at + 20);
	if (a->channels < 1 || a->channels > 2 || (a->bits != 16 && a->bits != 20 && a->bits != 24))
		return false;
	*damaged = a->block == 0 || a->block > ALAC_BLOCK_MAX || a->most == 0 || a->rate == 0 || !m->timed;
	a->frames = mp4_frames(m, a->rate);
	return true;
}

//
// Sound
//

// A number with a part in ones and a part of `k` bits; with many ones it is in `wide` bits.
static uint32_t take_adaptive(struct bits *b, unsigned k, unsigned wide)
{
	uint32_t n = 0;
	uint32_t v;

	while (n < 9 && take_bits(b, 1))
		n++;
	if (n == 9)
		return take_bits(b, wide);
	v = take_bits(b, k - 1);
	n *= (1u << k) - 1;
	// (The last bit is only there when those before it are not all 0.)
	return v ? n + (v << 1 | take_bits(b, 1)) - 1 : n;
}

static bool read_rest(struct bits *b, const struct alac *a, unsigned factor, unsigned bits, int32_t *out, uint32_t frames)
{
	const uint32_t change = a->change * factor / 4;
	uint32_t mean = a->mean;
	uint32_t at = 0;
	uint32_t less = 0;

	while (at < frames) {
		const uint32_t m = (mean >> 9) + 3;
		unsigned k = 31 - (unsigned)__builtin_clz(m);
		uint32_t n;

		n = take_adaptive(b, k < a->most ? k : a->most, bits) + less;
		out[at++] = (int32_t)((n + 1) >> 1 ^ (0 - (n & 1))) + (int32_t)(n & 1);
		mean = n - less > 0xffff ? 0xffff : change * n + mean - (change * mean >> 9);
		less = 0;
		if (mean < 128 && at < frames) {
			// Nothing but zeros for a while
			k = (mean ? (unsigned)__builtin_clz(mean) : 32) - 24 + ((mean + 16) >> 6);
			n = take_adaptive(b, k < a->most ? k : a->most, 16);
			if (n > frames - at)
				return false;
			memset(out + at, 0, n * sizeof(*out));
			at += n;
			less = n < 0xffff;
			mean = 0;
		}
		if (b->at > b->end + 8)
			return false;
	}
	return true;
}

static int32_t cut(uint32_t v, unsigned bits)
{
	return (int32_t)(v << (32 - bits)) >> (32 - bits);
}

static int sign_of(int32_t v)
{
	return (v > 0) - (v < 0);
}

static void add_before(int32_t *out, const int32_t *in, uint32_t frames, unsigned bits)
{
	out[0] = in[0];
	for (uint32_t i = 1; i < frames; i++)
		out[i] = cut((uint32_t)in[i] + (uint32_t)out[i - 1], bits);
}

// The factors change with every sample, in the direction that would have been better.
static void add_predicted(int32_t *out, const int32_t *in, uint32_t frames, int16_t *factors, unsigned order, unsigned bits, unsigned shift)
{
	const uint32_t half = shift ? 1u << (shift - 1) : 0;

	add_before(out, in, frames < order + 1 ? frames : order + 1, bits);
	for (uint32_t i = order + 1; i < frames; i++) {
		const int32_t *const last = out + i - 1;
		const int32_t top = out[i - order - 1];
		int32_t rest = in[i];
		const int way = sign_of(rest);
		uint32_t sum = half;

		for (unsigned k = 0; k < order; k++)
			sum += (uint32_t)factors[k] * ((uint32_t)*(last - k) - (uint32_t)top);
		out[i] = cut((uint32_t)rest + (uint32_t)top + (uint32_t)((int32_t)sum >> shift), bits);
		for (unsigned k = order; way && k-- > 0;) {
			const int32_t d = (int32_t)((uint32_t)top - (uint32_t)*(last - k));
			const int s = sign_of(d) * way;
			const int32_t size = s < 0 ? (int32_t)(0 - (uint32_t)d) : d;

			factors[k] = (int16_t)(factors[k] - s);
			rest = (int32_t)((uint32_t)rest - (order - k) * (uint32_t)((s ? size : 0) >> shift));
			if (way > 0 ? rest <= 0 : rest >= 0)
				break;
		}
	}
}

// One or two channels. `*frames` is how long the block is.
static bool read_element(struct alac *a, struct bits *b, unsigned channels, uint32_t *frames)
{
	struct bits low;
	int16_t factors[2][ORDER_MAX];
	unsigned order[2];
	unsigned mode[2];
	unsigned shift[2];
	unsigned factor[2];
	unsigned low_bits;
	unsigned bits;
	unsigned mix_shift;
	int32_t mix;
	bool partial;
	bool plain;

	take_bits(b, 4);
	if (take_bits(b, 12))
		return false;
	partial = take_bits(b, 1);
	low_bits = take_bits(b, 2) * 8;
	plain = take_bits(b, 1);
	*frames = partial ? take_bits(b, 32) : a->block;
	if (*frames == 0 || *frames > a->block || low_bits >= a->bits)
		return false;
	if (plain) {
		for (uint32_t i = 0; i < *frames; i++) {
			for (unsigned c = 0; c < channels; c++)
				a->samples[c * ALAC_BLOCK_MAX + i] = take_signed(b, a->bits);
		}
		return true;
	}
	bits = a->bits - low_bits + channels - 1;
	mix_shift = take_bits(b, 8);
	mix = take_signed(b, 8);
	for (unsigned c = 0; c < channels; c++) {
		mode[c] = take_bits(b, 4);
		shift[c] = take_bits(b, 4);
		factor[c] = take_bits(b, 3);
		order[c] = take_bits(b, 5);
		for (unsigned k = 0; k < order[c]; k++)
			factors[c][k] = (int16_t)take_signed(b, 16);
	}
	low = *b;
	if (low_bits) {
		// The lowest bits come first, as they are.
		for (uint32_t i = 0; i < *frames * channels; i++)
			take_bits(b, low_bits);
	}
	for (unsigned c = 0; c < channels; c++) {
		int32_t *const out = a->samples + c * ALAC_BLOCK_MAX;

		if (!read_rest(b, a, factor[c], bits, a->rest, *frames))
			return false;
		if (mode[c])
			add_before(a->rest, a->rest, *frames, bits);
		if (order[c] == 0)
			memcpy(out, a->rest, *frames * sizeof(*out));
		else if (order[c] == 31)
			add_before(out, a->rest, *frames, bits);
		else
			add_predicted(out, a->rest, *frames, factors[c], order[c], bits, shift[c]);
	}
	if (channels == 2 && mix) {
		if (mix_shift > 31)
			return false;
		for (uint32_t i = 0; i < *frames; i++) {
			int32_t *const l = a->samples + i;
			int32_t *const r = l + ALAC_BLOCK_MAX;

			*l = (int32_t)((uint32_t)*l + (uint32_t)*r - (uint32_t)((int32_t)((uint32_t)mix * (uint32_t)*r) >> mix_shift));
			*r = (int32_t)((uint32_t)*l - (uint32_t)*r);
		}
	}
	for (uint32_t i = 0; low_bits && i < *frames; i++) {
		for (unsigned c = 0; c < channels; c++) {
			int32_t *const s = a->samples + c * ALAC_BLOCK_MAX + i;

			*s = (int32_t)((uint32_t)*s << low_bits | take_bits(&low, low_bits));
		}
	}
	return true;
}

static uint32_t read_packet(struct alac *a, const uint8_t *data, size_t len)
{
	struct bits b = { .data = data, .end = len };
	uint32_t frames = 0;

	for (;;) {
		const unsigned tag = take_bits(&b, 3);
		uint32_t n;

		if (place_of_bits(&b) > len)
			return 0;
		switch (tag) {
		case 0:
		case 1:
		case 3:
			// (One that fits the channels, and only once)
			if (frames || (tag == 1) != (a->channels == 2) || !read_element(a, &b, a->channels, &frames) || place_of_bits(&b) > len)
				return 0;
			break;
		case 4:
			take_bits(&b, 4);
			{
				const bool whole = take_bits(&b, 1);

				n = take_bits(&b, 8);
				n += n == 255 ? take_bits(&b, 8) : 0;
				if (whole)
					take_bits(&b, b.count % 8);
			}
			while (n--)
				take_bits(&b, 8);
			break;
		case 6:
			n = take_bits(&b, 4);
			n += n == 15 ? take_bits(&b, 8) - 1 : 0;
			while (n--)
				take_bits(&b, 8);
			break;
		case 7:
			return frames;
		default:
			return 0;
		}
	}
}

bool alac_begin(struct alac *a)
{
	a->samples = malloc(sizeof(int32_t) * ALAC_BLOCK_MAX * a->channels);
	a->rest = malloc(sizeof(int32_t) * ALAC_BLOCK_MAX);
	return a->samples && a->rest;
}

uint32_t alac_read(struct alac *a, const uint8_t *data, size_t len)
{
	const uint32_t frames = data ? read_packet(a, data, len) : 0;

	if (frames)
		return frames;
	memset(a->samples, 0, sizeof(int32_t) * ALAC_BLOCK_MAX * a->channels);
	a->damaged++;
	return a->block;
}

void alac_free(struct alac *a)
{
	free(a->samples);
	free(a->rest);
}
