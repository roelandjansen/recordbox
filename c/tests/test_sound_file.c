// Files with sound: WAV, AIFF, and FLAC, which is read again here

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/sound_file.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

//
// A reader of FLAC files, for what the writer makes
//

struct reader {
	const uint8_t *data;
	size_t len;
	size_t at;					// in bits
	bool wrong;
};

static uint64_t take(struct reader *r, uint32_t bits)
{
	uint64_t v = 0;

	while (bits--) {
		if (r->at / 8 >= r->len) {
			r->wrong = true;
			return 0;
		}
		v = v << 1 | (r->data[r->at / 8] >> (7 - r->at % 8) & 1);
		r->at++;
	}
	return v;
}

static int32_t take_sample(struct reader *r, uint32_t bits)
{
	const int64_t v = (int64_t)take(r, bits);

	return (int32_t)(v >> (bits - 1) ? v - (INT64_C(1) << bits) : v);
}

static bool read_channel(struct reader *r, int32_t *x, size_t n, uint32_t bits)
{
	const uint64_t kind = take(r, 8) >> 1;
	size_t order;
	uint32_t size;
	uint32_t splits;
	size_t i = 0;

	if (kind == 1) {
		for (; i < n; i++)
			x[i] = take_sample(r, bits);
		return !r->wrong;
	}
	if (kind < 8 || kind > 12)
		return false;
	order = kind - 8;
	for (; i < order; i++)
		x[i] = take_sample(r, bits);
	size = (uint32_t)take(r, 2) + 4;
	splits = (uint32_t)take(r, 4);
	for (size_t p = 0; p < (size_t)1 << splits; p++) {
		const uint32_t k = (uint32_t)take(r, size);

		if (k == (1u << size) - 1)
			return false;
		for (; i < (p + 1) * (n >> splits); i++) {
			uint64_t v = 0;
			int64_t d;

			while (!take(r, 1) && !r->wrong)
				v++;
			if (r->wrong)
				return false;
			v = v << k | take(r, k);
			d = v & 1 ? -(int64_t)(v >> 1) - 1 : (int64_t)(v >> 1);
			if (order == 1)
				d += x[i - 1];
			else if (order == 2)
				d += 2 * (int64_t)x[i - 1] - x[i - 2];
			else if (order == 3)
				d += 3 * (int64_t)x[i - 1] - 3 * (int64_t)x[i - 2] + x[i - 3];
			else if (order == 4)
				d += 4 * (int64_t)x[i - 1] - 6 * (int64_t)x[i - 2] + 4 * (int64_t)x[i - 3] - x[i - 4];
			x[i] = (int32_t)d;
		}
	}
	return !r->wrong && i == n;
}

static uint32_t sum(const uint8_t *data, size_t len, uint32_t bits, uint32_t polynomial)
{
	uint32_t c = 0;

	for (size_t i = 0; i < len * 8; i++) {
		const uint32_t in = data[i / 8] >> (7 - i % 8) & 1;
		const uint32_t top = c >> (bits - 1) & 1;

		c = (c << 1 & ((1u << bits) - 1)) ^ (in ^ top ? polynomial : 0);
	}
	return c;
}

// Whether the file has just this sound.
static bool is_flac(const struct buf *b, const struct sound *s)
{
	static int32_t x[2][4096];
	struct reader r = { b->data, b->len, 0, false };
	size_t block;
	size_t at = 0;
	uint32_t number = 0;

	if (take(&r, 32) != 0x664c6143 || take(&r, 32) != 0x80000022)
		return false;
	block = take(&r, 16);
	if (take(&r, 16) != block || take(&r, 48) || take(&r, 20) != s->rate || take(&r, 3) + 1 != s->channels || take(&r, 5) + 1 != s->bits || take(&r, 36) != s->count / s->channels)
		return false;
	r.at += 128;
	while (at < s->count) {
		const size_t start = r.at / 8;
		size_t n;
		uint64_t size;
		uint64_t way;
		uint32_t own;

		if (take(&r, 16) != 0xfff8)
			return false;
		size = take(&r, 4);
		if (take(&r, 4) != (s->rate == 44100 ? 9 : s->rate == 48000 ? 10 : 0))
			return false;
		way = take(&r, 4);
		if (take(&r, 4) != (s->bits == 24 ? 12 : 8))
			return false;
		own = (uint32_t)take(&r, 8);
		if (own >= 0xc0) {
			uint32_t more = own >= 0xf0 ? 3 : own >= 0xe0 ? 2 : 1;

			own &= 0x3fu >> more;
			while (more--)
				own = own << 6 | ((uint32_t)take(&r, 8) & 0x3f);
		}
		if (own != number++)
			return false;
		n = size == 12 ? 4096 : size == 3 ? 1152 : take(&r, 16) + 1;
		if (n > block || (size == 7 && at + n * s->channels != s->count))
			return false;
		own = sum(b->data + start, r.at / 8 - start, 8, 0x07);
		if (take(&r, 8) != own || way != (way == 10 ? 10 : s->channels - 1u))
			return false;
		for (size_t c = 0; c < s->channels; c++) {
			if (!read_channel(&r, x[c], n, s->bits + (way == 10 && c == 1 ? 1u : 0u)))
				return false;
		}
		r.at = (r.at + 7) / 8 * 8;
		own = sum(b->data + start, r.at / 8 - start, 16, 0x8005);
		if (take(&r, 16) != own)
			return false;
		for (size_t i = 0; i < n; i++) {
			for (size_t c = 0; c < s->channels; c++) {
				const int32_t both = x[0][i] * 2 + (x[1][i] & 1);
				const int32_t v = way != 10 ? x[c][i] : (c ? both - x[1][i] : both + x[1][i]) >> 1;

				if (at >= s->count || s->samples[at++] != v)
					return false;
			}
		}
	}
	return !r.wrong && r.at == b->len * 8;
}

static uint32_t next_random(void)
{
	static uint32_t x = 2463534242u;

	x ^= x << 13;
	x ^= x >> 17;
	x ^= x << 5;
	return x;
}

// Sound of several kinds: silence, a tone, one with noise, only noise, and the loudest there can be
static void make_sound(int32_t *x, size_t count, uint16_t channels, uint16_t bits, int kind)
{
	const int32_t most = (INT32_C(1) << (bits - 1)) - 1;

	for (size_t i = 0; i < count; i++) {
		const double tone = sin((double)(i / channels) * 0.03 + (double)(i % channels) * 0.1) * most * 0.7;
		const int32_t noise = (int32_t)(next_random() >> (32 - bits)) - most - 1;

		x[i] = kind == 0 ? 0 : kind == 1 ? (int32_t)tone : kind == 2 ? (int32_t)tone + noise / 64 : kind == 3 ? noise : (next_random() & 1 ? most : -most - 1);
	}
}

static void test_flac(void)
{
	static const size_t frames[] = { 0, 1, 3, 1151, 1152, 4095, 4096, 4097, 9000, 150000 };
	static int32_t x[300000];
	size_t sizes[9] = { 0 };

	for (size_t f = 0; f < 10; f++) {
		for (int kind = 0; kind < 5; kind++) {
			for (int level = 0; level <= 8; level++) {
				const uint16_t channels = (uint16_t)(1 + (level + kind) % 2);
				const uint16_t bits = (level + kind) % 3 ? 16 : 24;
				const struct sound s = { x, frames[f] * channels, channels, bits, level % 3 == 0 ? 44100 : level % 3 == 1 ? 48000 : 96000 };
				struct buf out = { 0 };

				// (The long one is for the numbers of the blocks: once for each level.)
				if (f == 9 && kind != level % 5)
					continue;
				make_sound(x, s.count, channels, bits, kind);
				sound_flac(&out, &s, level);
				if (out.failed || !is_flac(&out, &s)) {
					printf("FLAC of kind %d, level %d, %zu frames: wrong\n", kind, level, frames[f]);
					failures++;
				}
				buf_free(&out);
			}
		}
	}
	for (uint16_t bits = 16; bits <= 24; bits = (uint16_t)(bits + 8)) {
		const struct sound s = { x, 80000, 2, bits, 44100 };

		make_sound(x, s.count, 2, bits, 2);
		for (int level = 0; level <= 8; level++) {
			struct buf out = { 0 };

			sound_flac(&out, &s, level);
			CHECK(is_flac(&out, &s));
			sizes[level] = out.len;
			buf_free(&out);
		}
		// Smaller than the samples as they are, and no larger at a higher level
		CHECK(sizes[8] <= sizes[5] && sizes[5] <= sizes[0] && sizes[8] < s.count * bits / 8 * 17 / 20);
		if (failures)
			printf("%zu %zu %zu of %zu\n", sizes[0], sizes[5], sizes[8], s.count * bits / 8);
	}
}

static bool is(const struct buf *b, const char *wanted, size_t len)
{
	return b->len == len && memcmp(b->data, wanted, len) == 0;
}

int main(void)
{
	static const int32_t two[] = { 1, -2 };
	static const int32_t one[] = { -2 };
	struct buf out = { 0 };

	sound_wav(&out, &(struct sound){ two, 2, 2, 16, 44100 });
	CHECK(is(&out, "RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\1\0\2\0\x44\xac\0\0\x10\xb1\2\0\4\0\x10\0data\4\0\0\0\1\0\xfe\xff", 48));
	out.len = 0;
	sound_wav(&out, &(struct sound){ one, 1, 1, 24, 48000 });
	CHECK(is(&out, "RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\1\0\1\0\x80\xbb\0\0\x80\x32\2\0\3\0\x18\0data\3\0\0\0\xfe\xff\xff\0", 48));
	out.len = 0;
	sound_aiff(&out, &(struct sound){ two, 2, 2, 16, 44100 });
	CHECK(is(&out, "FORM\0\0\0\x32" "AIFFCOMM\0\0\0\x12\0\2\0\0\0\1\0\x10\x40\x0e\xac\x44\0\0\0\0\0\0SSND\0\0\0\x0c\0\0\0\0\0\0\0\0\0\1\xff\xfe", 58));
	out.len = 0;
	sound_aiff(&out, &(struct sound){ one, 1, 1, 24, 48000 });
	CHECK(is(&out, "FORM\0\0\0\x32" "AIFFCOMM\0\0\0\x12\0\1\0\0\0\1\0\x18\x40\x0e\xbb\x80\0\0\0\0\0\0SSND\0\0\0\x0b\0\0\0\0\0\0\0\0\xff\xff\xfe\0", 58));
	buf_free(&out);
	test_flac();
	printf("%s (sound files)\n", failures ? "failed" : "ok");
	return failures != 0;
}
