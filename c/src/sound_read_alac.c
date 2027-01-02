#define _GNU_SOURCE

#include "sound_read_alac.h"

#include <stdlib.h>
#include <string.h>

#include "bytes.h"
#include "sound_read_bits.h"
#include "sound_read_file.h"

// What describes a file is not longer than this.
#define MOOV_MAX (256u << 20)
#define PACKET_MAX (1u << 24)
#define ORDER_MAX 32

//
// The parts of the file
//

struct part {
	const uint8_t *at;
	size_t len;
};

// The first part with this name among those in `in`
static struct part find(struct part in, const char *name)
{
	while (in.len >= 8) {
		uint64_t len = get_be32(in.at);
		size_t head = 8;

		if (len == 1 && in.len >= 16) {
			len = (uint64_t)get_be32(in.at + 8) << 32 | get_be32(in.at + 12);
			head = 16;
		} else if (len == 0) {
			len = in.len;
		}
		if (len < head || len > in.len)
			break;
		if (memcmp(in.at + 4, name, 4) == 0)
			return (struct part){ in.at + head, (size_t)len - head };
		in.at += len;
		in.len -= (size_t)len;
	}
	return (struct part){ 0 };
}

static struct part behind(struct part p, size_t n)
{
	return n <= p.len ? (struct part){ p.at + n, p.len - n } : (struct part){ 0 };
}

static uint8_t *load_moov(int fd, uint64_t size, struct part *moov)
{
	uint64_t at = 0;
	uint8_t s[16];

	while (sound_read_at(fd, at, s, 16) == 16) {
		uint64_t len = get_be32(s);
		size_t head = 8;
		uint8_t *data;

		if (len == 1) {
			len = (uint64_t)get_be32(s + 8) << 32 | get_be32(s + 12);
			head = 16;
		} else if (len == 0) {
			len = size - at;
		}
		if (len < head || len > size - at)
			break;
		if (memcmp(s + 4, "moov", 4) == 0) {
			if (len > MOOV_MAX)
				break;
			data = malloc((size_t)len);
			if (!data)
				break;
			*moov = (struct part){ data, sound_read_at(fd, at + head, data, (size_t)len - head) };
			return data;
		}
		at += len;
	}
	return NULL;
}

static bool read_settings(struct alac *a, struct part entry)
{
	const unsigned version = entry.len >= 28 ? get_be16(entry.at + 8) : 9;
	const struct part inside = version > 2 ? (struct part){ 0 } : behind(entry, version == 0 ? 28 : version == 1 ? 44 : 64);
	struct part s = find(inside, "alac");

	if (!s.at)
		s = find(find(inside, "wave"), "alac");
	if (s.len < 28)
		return false;
	s = behind(s, 4);
	a->block = get_be32(s.at);
	a->bits = s.at[5];
	a->change = s.at[6];
	a->mean = s.at[7];
	a->most = s.at[8];
	a->channels = s.at[9];
	a->rate = get_be32(s.at + 20);
	return true;
}

// A table behind `head` bytes, with its number of entries right before it. Not more than there are.
static const uint8_t *table(struct part p, size_t head, size_t width, uint32_t *count)
{
	if (p.len < head)
		return NULL;
	*count = get_be32(p.at + head - 4);
	if (*count > (p.len - head) / width)
		*count = (uint32_t)((p.len - head) / width);
	return p.at + head;
}

static bool read_places(struct alac *a, struct part stbl, uint64_t file)
{
	const struct part sizes = find(stbl, "stsz");
	struct part chunks = find(stbl, "stco");

	if (!chunks.at) {
		chunks = find(stbl, "co64");
		a->wide = true;
	}
	a->runs = table(find(stbl, "stsc"), 8, 12, &a->run_count);
	a->chunks = table(chunks, 8, a->wide ? 8 : 4, &a->chunk_count);
	if (sizes.len < 12 || !a->runs || !a->chunks || !a->run_count)
		return false;
	a->size = get_be32(sizes.at + 4);
	a->sizes = table(sizes, 12, 4, &a->size_count);
	if (a->size)
		a->size_count = get_be32(sizes.at + 8);
	// (Not more blocks than the file has room for)
	if (a->size && a->size_count > file / a->size)
		a->size_count = (uint32_t)(file / a->size);
	return a->sizes != NULL;
}

bool alac_find(struct alac *a, int fd, uint64_t size, bool *damaged)
{
	struct part moov = { 0 };

	*damaged = false;
	a->moov = load_moov(fd, size, &moov);
	while (a->moov && moov.len) {
		const struct part trak = find(moov, "trak");
		const struct part mdia = find(trak, "mdia");
		const struct part hdlr = find(mdia, "hdlr");
		const struct part mdhd = find(mdia, "mdhd");
		const struct part stbl = find(find(mdia, "minf"), "stbl");
		const struct part entries = behind(find(stbl, "stsd"), 8);
		uint32_t scale;
		uint64_t length;

		if (!trak.at)
			break;
		moov = behind(moov, (size_t)(trak.at + trak.len - moov.at));
		if (hdlr.len < 12 || memcmp(hdlr.at + 8, "soun", 4) != 0)
			continue;
		if (entries.len < 8 || memcmp(entries.at + 4, "alac", 4) != 0)
			return false;
		// (Files that come in pieces have no blocks here.)
		if (!read_settings(a, find(entries, "alac")) || !read_places(a, stbl, size) || !a->size_count)
			return false;
		if (a->channels < 1 || a->channels > 2 || (a->bits != 16 && a->bits != 20 && a->bits != 24))
			return false;
		*damaged = a->block == 0 || a->block > ALAC_BLOCK_MAX || a->most == 0 || a->rate == 0 || mdhd.len < 24 || (mdhd.at[0] == 1 && mdhd.len < 32);
		if (*damaged)
			return true;
		scale = get_be32(mdhd.at + (mdhd.at[0] == 1 ? 20 : 12));
		length = mdhd.at[0] == 1 ? (uint64_t)get_be32(mdhd.at + 24) << 32 | get_be32(mdhd.at + 28) : get_be32(mdhd.at + 16);
		if (scale && length < UINT32_MAX)
			a->frames = scale == a->rate ? length : length * a->rate / scale;
		return true;
	}
	return false;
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

// Where the next block is. False when there are no more.
static bool next_place(struct alac *a, uint64_t *at, uint32_t *len)
{
	if (a->index >= a->size_count)
		return false;
	// (A chunk can have no blocks in a file with errors.)
	while (a->in_chunk == 0) {
		const uint8_t *const place = a->chunks + (size_t)a->chunk * (a->wide ? 8 : 4);

		if (a->chunk >= a->chunk_count)
			return false;
		while (a->run + 1 < a->run_count && get_be32(a->runs + (size_t)(a->run + 1) * 12) <= a->chunk + 1)
			a->run++;
		a->in_chunk = get_be32(a->runs + (size_t)a->run * 12 + 4);
		a->at = a->wide ? (uint64_t)get_be32(place) << 32 | get_be32(place + 4) : get_be32(place);
		a->chunk++;
	}
	*at = a->at;
	*len = a->size ? a->size : get_be32(a->sizes + (size_t)a->index * 4);
	a->at += *len;
	a->index++;
	a->in_chunk--;
	return true;
}

size_t alac_next(struct alac *a, int fd)
{
	uint32_t frames = 0;
	uint8_t *packet;
	uint64_t at;
	uint32_t len;
	size_t have = 0;

	if (!next_place(a, &at, &len))
		return 0;
	packet = len <= PACKET_MAX ? malloc((size_t)len + 1) : NULL;
	if (packet)
		have = sound_read_at(fd, at, packet, len);
	if (packet && have == len)
		frames = read_packet(a, packet, len);
	free(packet);
	if (have < len && len <= PACKET_MAX) {
		// The file ends here.
		a->index = a->size_count;
		return 0;
	}
	if (!frames) {
		frames = a->block;
		memset(a->samples, 0, sizeof(int32_t) * ALAC_BLOCK_MAX * a->channels);
		a->damaged++;
	}
	return frames;
}

void alac_free(struct alac *a)
{
	free(a->moov);
	free(a->samples);
	free(a->rest);
}
