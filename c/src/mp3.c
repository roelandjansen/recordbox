// Copyright (c) 2019-2022 The Project Symphonia Developers.
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
// distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "mp3.h"

#include <math.h>
#include <pthread.h>
#include <string.h>

#include "bytes.h"
#include "mp3_tables.h"
#include "sound_read_bits.h"

#define PI 3.14159265358979323846
#define ROOT_HALF 0.707106781186547524400844362104849039f
#define TREE_MAX 1600
#define BOOKS 20
#define FAST 8

enum block {
	BLOCK_LONG,
	BLOCK_START,
	BLOCK_SHORT,
	BLOCK_END,
};

// One channel of a granule: 576 samples
struct part {
	uint32_t bits;				// of the scale factors and the samples
	unsigned pairs;
	int gain;
	unsigned compress;
	enum block block;
	bool mixed;				// the lowest sounds of a short block are in a long one
	unsigned window_gain[3];
	unsigned table[3];
	unsigned region[2];			// where the second and the third one begin
	bool emphasis;
	unsigned scale_shift;
	unsigned quads;
	uint8_t scale[40];
	unsigned end;				// from here on there is nothing
};

struct side {
	unsigned back;				// how many bytes before this frame its sound begins
	bool same[2][4];			// scale factors of the first granule that the second one has too
	struct part part[2][2];
};

//
// Tables that are made once
//

// A code is looked up by its first bits, and a longer one is followed from there.
struct fast {
	int16_t node;
	uint8_t len;				// 0 for a longer one
	uint8_t value;
};

static struct fast fast[BOOKS][1 << FAST];
static int16_t tree[TREE_MAX][2];		// the next node, -1 - value at the end, or 0 for a code that does not exist
static int tree_len = 1;
static float power43[8207];
static float long_windows[4][36];
static float cos12[6][6];
static float alias_s[8];
static float alias_a[8];
static float ratios1[7][2];
static float ratios2[2][32][2];

static void add_code(int root, unsigned code, unsigned len, unsigned value)
{
	int node = root;

	while (len-- > 1) {
		int16_t *const next = &tree[node][code >> len & 1];

		if (*next == 0)
			*next = (int16_t)tree_len++;
		node = *next;
	}
	tree[node][code & 1] = (int16_t)(-1 - (int)value);
}

static void make_book(unsigned book, const uint16_t *codes, const uint8_t *bits, unsigned count, unsigned wrap)
{
	const int root = tree_len++;

	for (unsigned i = 0; i < count; i++)
		add_code(root, codes[i], bits[i], i / wrap << 4 | i % wrap);
	for (unsigned i = 0; i < 1 << FAST; i++) {
		struct fast *const f = &fast[book][i];
		int node = root;

		for (unsigned k = 1; k <= FAST && node > 0; k++) {
			node = tree[node][i >> (FAST - k) & 1];
			if (node < 0) {
				f->len = (uint8_t)k;
				f->value = (uint8_t)(-1 - node);
			}
		}
		f->node = (int16_t)(node > 0 ? node : 0);
	}
}

static void make_tables(void)
{
	static const double c[8] = { -0.6, -0.535, -0.33, -0.185, -0.095, -0.041, -0.0142, -0.0037 };
	const double steps[2] = { 1.0 / sqrt(1.41421356237309504880), 0.707106781186547524400844362104849039 };

	make_book(1, CODES_1, BITS_1, 4, 2);
	make_book(2, CODES_2, BITS_2, 9, 3);
	make_book(3, CODES_3, BITS_3, 9, 3);
	make_book(5, CODES_5, BITS_5, 16, 4);
	make_book(6, CODES_6, BITS_6, 16, 4);
	make_book(7, CODES_7, BITS_7, 36, 6);
	make_book(8, CODES_8, BITS_8, 36, 6);
	make_book(9, CODES_9, BITS_9, 36, 6);
	make_book(10, CODES_10, BITS_10, 64, 8);
	make_book(11, CODES_11, BITS_11, 64, 8);
	make_book(12, CODES_12, BITS_12, 64, 8);
	make_book(13, CODES_13, BITS_13, 256, 16);
	make_book(15, CODES_15, BITS_15, 256, 16);
	make_book(16, CODES_16, BITS_16, 256, 16);
	make_book(17, CODES_24, BITS_24, 256, 16);
	make_book(18, QUADS_CODES_A, QUADS_BITS_A, 16, 16);
	make_book(19, QUADS_CODES_B, QUADS_BITS_B, 16, 16);
	for (int i = 0; i < 8207; i++)
		power43[i] = powf((float)i, 4.0f / 3.0f);
	for (int i = 0; i < 36; i++) {
		const float l = (float)sin(PI / 36.0 * (i + 0.5));

		long_windows[BLOCK_LONG][i] = l;
		long_windows[BLOCK_START][i] = i < 18 ? l : i < 24 ? 1.0f : i < 30 ? (float)sin(PI / 12.0 * (i - 18 + 0.5)) : 0.0f;
		long_windows[BLOCK_SHORT][i] = i < 12 ? (float)sin(PI / 12.0 * (i + 0.5)) : 0.0f;
		long_windows[BLOCK_END][i] = i < 6 ? 0.0f : i < 12 ? (float)sin(PI / 12.0 * (i - 6 + 0.5)) : i < 18 ? 1.0f : l;
	}
	for (int i = 0; i < 6; i++) {
		for (int k = 0; k < 6; k++)
			cos12[i][k] = (float)cos(PI / 24.0 * ((2 * (i + 3) + 7) * (2 * k + 1)));
	}
	for (int i = 0; i < 8; i++) {
		const double root = sqrt(1.0 + c[i] * c[i]);

		alias_s[i] = (float)(1.0 / root);
		alias_a[i] = (float)(c[i] / root);
	}
	for (int i = 0; i < 6; i++) {
		const double ratio = tan(PI / 12.0 * i);

		ratios1[i][0] = (float)(ratio / (1.0 + ratio));
		ratios1[i][1] = (float)(1.0 / (1.0 + ratio));
	}
	ratios1[6][0] = 1.0f;
	for (int k = 0; k < 2; k++) {
		for (int i = 0; i < 32; i++) {
			ratios2[k][i][0] = i & 1 ? (float)pow(steps[k], (i + 1) / 2.0) : 1.0f;
			ratios2[k][i][1] = i & 1 ? 1.0f : (float)pow(steps[k], i / 2.0);
		}
	}
}

//
// The start of a frame
//

bool mp3_head_read(struct mp3_head *h, const uint8_t *s)
{
	static const uint16_t rates[3] = { 44100, 48000, 32000 };
	// For MPEG 1 with its layers 1 to 3, then for the others with layer 1, and with 2 and 3
	static const uint16_t kilobits[5][15] = {
		{ 0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448 },
		{ 0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384 },
		{ 0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320 },
		{ 0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256 },
		{ 0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160 },
	};
	const unsigned version = s[1] >> 3 & 3;
	const unsigned layer = s[1] >> 1 & 3;
	const unsigned rate = s[2] >> 2 & 3;
	const unsigned mode = s[3] >> 6;
	const unsigned padding = s[2] >> 1 & 1;
	uint32_t kilo;

	// (With 0 for its bits per second a frame does not say how long it is; such files are very rare.)
	if (s[0] != 0xff || (s[1] & 0xe0) != 0xe0 || version == 1 || layer == 0 || s[2] >> 4 == 15 || s[2] >> 4 == 0 || rate == 3)
		return false;
	h->version = version == 3 ? 1 : version == 2 ? 2 : 3;
	h->layer = 4 - layer;
	h->channels = mode == 3 ? 1 : 2;
	h->rate_index = rate + 3 * (h->version - 1);
	h->rate = (uint32_t)rates[rate] >> (h->version - 1);
	h->sum = !(s[1] & 1);
	h->middle = h->layer == 3 && mode == 1 && s[3] & 0x20;
	h->intensity = h->layer == 3 && mode == 1 && s[3] & 0x10;
	kilo = kilobits[h->version == 1 ? h->layer - 1 : h->layer == 1 ? 3 : 4][s[2] >> 4];
	if (h->layer == 2 && (mode == 3 ? kilo == 224 || kilo == 256 || kilo == 320 || kilo == 384 : kilo == 32 || kilo == 48 || kilo == 56 || kilo == 80))
		return false;
	h->frames = h->layer == 1 ? 384 : h->layer == 3 && h->version > 1 ? 576 : 1152;
	if (h->layer == 1)
		h->size = (size_t)(12 * kilo * 1000 / h->rate + padding) * 4;
	else
		h->size = h->frames / 8 * kilo * 1000 / h->rate + padding;
	return true;
}

size_t mp3_side_size(const struct mp3_head *h)
{
	return h->version == 1 ? (h->channels == 1 ? 17 : 32) : h->channels == 1 ? 9 : 17;
}

//
// What a frame says of its parts
//

static bool read_part(struct bits *b, struct part *p, const struct mp3_head *h)
{
	const uint16_t *const bands = BANDS_LONG[h->rate_index];

	p->bits = take_bits(b, 12);
	p->pairs = take_bits(b, 9);
	if (p->pairs > 288)
		return false;
	p->gain = (int)take_bits(b, 8) - 210;
	p->compress = take_bits(b, h->version == 1 ? 4 : 9);
	if (take_bits(b, 1)) {
		p->block = (enum block)take_bits(b, 2);
		p->mixed = take_bits(b, 1) && p->block == BLOCK_SHORT;
		if (p->block == BLOCK_LONG)
			return false;
		for (int i = 0; i < 2; i++)
			p->table[i] = take_bits(b, 5);
		for (int i = 0; i < 3; i++)
			p->window_gain[i] = take_bits(b, 3);
		if (h->version == 3)
			p->region[0] = bands[p->block == BLOCK_SHORT && !p->mixed ? 6 : 8];
		else
			p->region[0] = h->version == 1 || p->block == BLOCK_SHORT ? 36 : 54;
		p->region[1] = 576;
	} else {
		unsigned first;
		unsigned second;

		for (int i = 0; i < 3; i++)
			p->table[i] = take_bits(b, 5);
		first = take_bits(b, 4) + 1;
		second = take_bits(b, 3) + first + 1;
		p->region[0] = bands[first];
		p->region[1] = second <= 22 ? bands[second] : 576;
	}
	p->emphasis = h->version == 1 && take_bits(b, 1);
	p->scale_shift = take_bits(b, 1) + 1;
	p->quads = take_bits(b, 1);
	return true;
}

static bool read_side(struct bits *b, struct side *side, const struct mp3_head *h)
{
	memset(side, 0, sizeof(*side));
	if (h->version == 1) {
		side->back = take_bits(b, 9);
		take_bits(b, h->channels == 1 ? 5 : 3);
		for (unsigned c = 0; c < h->channels; c++) {
			for (int i = 0; i < 4; i++)
				side->same[c][i] = take_bits(b, 1);
		}
	} else {
		side->back = take_bits(b, 8);
		take_bits(b, h->channels);
	}
	for (uint32_t g = 0; g < h->frames / 576; g++) {
		for (unsigned c = 0; c < h->channels; c++) {
			if (!read_part(b, &side->part[g][c], h))
				return false;
		}
	}
	return true;
}

//
// Scale factors: how loud each band is. They return their number of bits.
//

static uint32_t read_scales1(struct bits *b, struct side *side, unsigned g, unsigned c)
{
	static const uint8_t lengths[16][2] = {
		{ 0, 0 }, { 0, 1 }, { 0, 2 }, { 0, 3 }, { 3, 0 }, { 1, 1 }, { 1, 2 }, { 1, 3 },
		{ 2, 1 }, { 2, 2 }, { 2, 3 }, { 3, 1 }, { 3, 2 }, { 3, 3 }, { 4, 2 }, { 4, 3 },
	};
	static const uint8_t groups[5] = { 0, 6, 11, 16, 21 };
	struct part *const p = &side->part[g][c];
	const uint8_t *const len = lengths[p->compress];
	uint32_t bits = 0;

	if (p->block == BLOCK_SHORT) {
		const unsigned first = p->mixed ? 17 : 18;

		for (unsigned i = 0; i < first + 18; i++)
			p->scale[i] = (uint8_t)take_bits(b, len[i >= first]);
		return first * len[0] + 18u * len[1];
	}
	for (unsigned k = 0; k < 4; k++) {
		for (unsigned i = groups[k]; i < groups[k + 1]; i++) {
			if (g > 0 && side->same[c][k]) {
				p->scale[i] = side->part[0][c].scale[i];
			} else {
				p->scale[i] = (uint8_t)take_bits(b, len[k / 2]);
				bits += len[k / 2];
			}
		}
	}
	return bits;
}

static uint32_t read_scales2(struct bits *b, struct part *p, bool intensity)
{
	// How many factors have which length: for long, short and mixed blocks
	static const uint8_t counts[6][3][4] = {
		{ { 7, 7, 7, 0 }, { 12, 12, 12, 0 }, { 6, 15, 12, 0 } },
		{ { 6, 6, 6, 3 }, { 12, 9, 9, 6 }, { 6, 12, 9, 6 } },
		{ { 8, 8, 5, 0 }, { 15, 12, 9, 0 }, { 6, 18, 9, 0 } },
		{ { 6, 5, 5, 5 }, { 9, 9, 9, 9 }, { 6, 9, 9, 9 } },
		{ { 6, 5, 7, 3 }, { 9, 9, 12, 6 }, { 6, 9, 12, 6 } },
		{ { 11, 10, 0, 0 }, { 18, 18, 0, 0 }, { 15, 18, 0, 0 } },
	};
	const unsigned v = intensity ? p->compress >> 1 : p->compress;
	unsigned len[4] = { 0 };
	unsigned kind;
	uint32_t bits = 0;
	uint8_t *out = p->scale;

	if (intensity && v < 180) {
		kind = 0;
		len[0] = v / 36;
		len[1] = v % 36 / 6;
		len[2] = v % 36 % 6;
	} else if (intensity && v < 244) {
		kind = 1;
		len[0] = (v - 180) >> 4;
		len[1] = (v - 180) % 16 >> 2;
		len[2] = (v - 180) % 4;
	} else if (intensity) {
		kind = 2;
		len[0] = (v - 244) / 3;
		len[1] = (v - 244) % 3;
	} else if (v < 400) {
		kind = 3;
		len[0] = (v >> 4) / 5;
		len[1] = (v >> 4) % 5;
		len[2] = v % 16 >> 2;
		len[3] = v % 4;
	} else if (v < 500) {
		kind = 4;
		len[0] = (v - 400) >> 2;
		len[1] = len[0] % 5;
		len[0] /= 5;
		len[2] = (v - 400) % 4;
	} else {
		kind = 5;
		len[0] = (v - 500) / 3;
		len[1] = (v - 500) % 3;
	}
	p->emphasis = !intensity && v >= 500;
	for (int k = 0; k < 4; k++) {
		const unsigned count = counts[kind][p->block == BLOCK_SHORT ? 1 + p->mixed : 0][k];

		for (unsigned i = 0; i < count; i++)
			*out++ = (uint8_t)take_bits(b, len[k]);
		bits += count * len[k];
	}
	return bits;
}

//
// Samples
//

// The value of the next code, or -1 when there is no such code. Adds its length to `*used`.
static int take_code(struct bits *b, unsigned book, uint32_t *used)
{
	const struct fast *f;
	int node;

	if (b->count < 24)
		refill(b);
	f = &fast[book][b->cache >> (64 - FAST)];
	if (f->len) {
		take_bits(b, f->len);
		*used += f->len;
		return f->value;
	}
	take_bits(b, FAST);
	*used += FAST;
	for (node = f->node; node > 0; (*used)++)
		node = tree[node][take_bits(b, 1)];
	return -1 - node;
}

static float take_value(struct bits *b, unsigned v, unsigned more, uint32_t *used)
{
	if (v == 0)
		return 0.0f;
	if (v == 15 && more) {
		v += take_bits(b, more);
		*used += more;
	}
	++*used;
	return take_bits(b, 1) ? -power43[v] : power43[v];
}

// The samples of one channel, each to the power of 4/3
static bool read_samples(struct bits *b, struct part *p, uint32_t bits, float *out)
{
	static const uint8_t more[32] = { [16] = 1, 2, 3, 4, 6, 8, 10, 13, 4, 5, 6, 7, 8, 9, 11, 13 };
	const unsigned pairs_end = 2 * p->pairs;
	uint32_t used = 0;
	unsigned i = 0;

	p->end = 0;
	if (bits == 0) {
		memset(out, 0, 576 * sizeof(*out));
		return true;
	}
	for (int k = 0; k < 3; k++) {
		const unsigned want = k < 2 ? p->region[k] : 576;
		const unsigned end = want < pairs_end ? want : pairs_end;
		const unsigned table = p->table[k];

		if (table == 0 || table == 4 || table == 14) {
			for (; i < end; i++)
				out[i] = 0.0f;
			continue;
		}
		while (i < end && used < bits) {
			const int v = take_code(b, table < 16 ? table : table < 24 ? 16 : 17, &used);

			if (v < 0)
				return false;
			out[i++] = take_value(b, (unsigned)v >> 4, more[table], &used);
			out[i++] = take_value(b, v & 15, more[table], &used);
		}
	}
	// Then only 0, 1 and -1, four at a time
	while (i <= 572 && used < bits) {
		const int v = take_code(b, 18 + p->quads, &used);

		if (v < 0)
			return false;
		for (int k = 0; k < 4; k++)
			out[i + (unsigned)k] = v & 8 >> k ? take_value(b, 1, 0, &used) : 0.0f;
		i += 4;
	}
	// (Some encoders do not fill up the last bits well, so they look like samples.)
	if (used > bits && i > pairs_end)
		i -= 4;
	memset(out + i, 0, (576 - i) * sizeof(*out));
	p->end = i;
	return true;
}

static void scale_band(float *s, unsigned from, unsigned to, unsigned end, int quarters)
{
	const float factor = (float)pow(2.0, 0.25 * quarters);

	for (unsigned i = from; i < to && i < end; i++)
		s[i] *= factor;
}

// The short bands of a block, with where the first one of them is among the scale factors
static const uint16_t *short_bands(const struct part *p, unsigned rate, unsigned *first, unsigned *count)
{
	// How many long bands there are in a mixed block, and how many bands in all
	static const uint8_t longs[9] = { 8, 8, 8, 6, 6, 6, 6, 6, 3 };
	static const uint8_t all[9] = { 38, 38, 38, 36, 36, 36, 36, 36, 39 };

	*first = p->mixed ? longs[rate] : 0;
	*count = p->mixed ? all[rate] : 39;
	return p->mixed ? BANDS_MIXED[rate] : BANDS_SHORT[rate];
}

static void scale_samples(const struct part *p, unsigned rate, float *s)
{
	static const uint8_t emphasis[22] = { 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 3, 2, 0 };
	const uint16_t *bands = BANDS_LONG[rate];
	unsigned first = 22;
	unsigned count = 22;

	if (p->block == BLOCK_SHORT)
		bands = short_bands(p, rate, &first, &count);
	for (unsigned i = 0; i < count && bands[i] < p->end; i++) {
		if (i < first)
			scale_band(s, bands[i], bands[i + 1], p->end, p->gain - ((p->scale[i] + (p->emphasis ? emphasis[i] : 0)) << p->scale_shift));
		else
			scale_band(s, bands[i], bands[i + 1], p->end, p->gain - 8 * (int)p->window_gain[(i - first) % 3] - (p->scale[i] << p->scale_shift));
	}
}

//
// Two channels that are stored together
//

static void undo_middle(float *a, float *b, unsigned from, unsigned to)
{
	for (unsigned i = from; i < to; i++) {
		const float left = (a[i] + b[i]) * ROOT_HALF;
		const float right = (a[i] - b[i]) * ROOT_HALF;

		a[i] = left;
		b[i] = right;
	}
}

static bool is_silent(const float *s, unsigned from, unsigned to)
{
	for (unsigned i = from; i < to; i++) {
		if (s[i] != 0.0f)
			return false;
	}
	return true;
}

static void spread(const struct mp3_head *h, const struct part *p, unsigned place, float *a, float *b, unsigned from, unsigned to)
{
	const float *ratio;

	if (place >= (h->version == 1 ? 7u : 31u)) {
		if (h->middle)
			undo_middle(a, b, from, to);
		return;
	}
	ratio = h->version == 1 ? ratios1[place] : ratios2[p->compress & 1][place];
	for (unsigned i = from; i < to; i++) {
		const float s = a[i];

		a[i] = ratio[0] * s;
		b[i] = ratio[1] * s;
	}
}

// The bands from the highest down to the last one with something of its own in the second channel. Below what is returned
// nothing was done yet.
static unsigned undo_intensity(const struct mp3_head *h, const struct part *p, float *a, float *b, unsigned end)
{
	const uint16_t *bands = BANDS_LONG[h->rate_index];
	unsigned first = 22;
	unsigned count = 22;
	uint8_t places[40] = { 0 };
	bool silent[3] = { true, true, true };

	memcpy(places, p->scale, 39);
	if (p->block == BLOCK_SHORT) {
		bands = short_bands(p, h->rate_index, &first, &count);
		// (The last band has no place of its own.)
		for (unsigned k = 0; k < 3; k++)
			places[count - 3 + k] = places[count - 6 + k];
		for (unsigned i = count; i > first; i--) {
			bool *const quiet = &silent[(i - 1 - first) % 3];

			*quiet = *quiet && is_silent(b, bands[i - 1], bands[i]);
			if (*quiet)
				spread(h, p, places[i - 1], a, b, bands[i - 1], bands[i]);
			else if (h->middle)
				undo_middle(a, b, bands[i - 1], bands[i]);
			if ((i - 1 - first) % 3 == 0) {
				end = bands[i - 1];
				if (!silent[0] && !silent[1] && !silent[2])
					return end;
			}
		}
	} else {
		places[21] = places[20];
	}
	for (unsigned i = first; i-- > 0 && is_silent(b, bands[i], bands[i + 1]);) {
		spread(h, p, places[i], a, b, bands[i], bands[i + 1]);
		end = bands[i];
	}
	return end;
}

static bool undo_joint(struct mp3 *m, const struct mp3_head *h, struct part *p)
{
	const unsigned end = p[0].end > p[1].end ? p[0].end : p[1].end;
	unsigned below = end;

	if (!h->middle && !h->intensity)
		return true;
	if (p[0].block != p[1].block || p[0].mixed != p[1].mixed)
		return false;
	if (h->intensity)
		below = undo_intensity(h, &p[1], m->spectrum[0], m->spectrum[1], end);
	if (h->middle)
		undo_middle(m->spectrum[0], m->spectrum[1], 0, below);
	p[0].end = p[1].end = end;
	return true;
}

//
// From frequencies to sound
//

// The three windows of a short block come one after the other; here their samples are mixed.
static void reorder(struct part *p, unsigned rate, float *s)
{
	float mixed[576];
	unsigned first;
	unsigned count;
	const uint16_t *const bands = short_bands(p, rate, &first, &count);
	unsigned at = bands[first];

	for (unsigned i = first; i < count && bands[i] < p->end; i += 3) {
		const unsigned len = bands[i + 1] - bands[i];

		for (unsigned k = 0; k < len; k++) {
			for (unsigned w = 0; w < 3; w++)
				mixed[at++] = s[bands[i + w] + k];
		}
	}
	memcpy(s + bands[first], mixed + bands[first], (at - bands[first]) * sizeof(*s));
	if (p->end < at)
		p->end = at;
}

static void smooth_borders(struct part *p, float *s)
{
	const unsigned most = p->block == BLOCK_SHORT ? 2 : 32;
	const unsigned parts = p->end / 18 + 2 < most ? p->end / 18 + 2 : most;

	for (unsigned border = 18; border < 18 * parts; border += 18) {
		for (unsigned i = 0; i < 8; i++) {
			const float low = s[border - 1 - i];
			const float high = s[border + i];

			s[border - 1 - i] = low * alias_s[i] - high * alias_a[i];
			s[border + i] = high * alias_s[i] + low * alias_a[i];
		}
	}
	// (symphonia takes the samples behind the long part of a mixed block for silence.)
	if (p->block != BLOCK_SHORT || p->end < 18 * parts)
		p->end = 18 * parts;
}

static void transform9(const float *x, float *y)
{
	static const float d[7] = { -1.7320508075688772f, 1.8793852415718166f, -0.3472963553338608f, -1.5320888862379560f, -0.6840402866513378f, -1.9696155060244160f, -1.2855752193730785f };
	const float a01 = x[3] + x[5];
	const float a02 = x[3] - x[5];
	const float a03 = x[6] + x[2];
	const float a04 = x[6] - x[2];
	const float a05 = x[1] + x[7];
	const float a06 = x[1] - x[7];
	const float a07 = x[8] + x[0];
	const float a08 = x[8] - x[0];
	const float a09 = x[4] + a05;
	const float a10 = a01 + a03;
	const float a11 = a10 + a07;
	const float a12 = a03 - a07;
	const float a13 = a01 - a07;
	const float a14 = a01 - a03;
	const float a15 = a02 - a04;
	const float a16 = a15 + a08;
	const float a17 = a04 + a08;
	const float a18 = a02 - a08;
	const float a19 = a02 + a04;
	const float a20 = 2.0f * x[4] - a05;
	const float m1 = d[0] * a06;
	const float m2 = d[1] * a12;
	const float m3 = d[2] * a13;
	const float m4 = d[3] * a14;
	const float m5 = d[0] * a16;
	const float m6 = d[4] * a17;
	const float m7 = d[5] * a18;
	const float m8 = d[6] * a19;
	const float a21 = a20 + m2;
	const float a22 = a20 - m2;
	const float a23 = a20 + m3;
	const float a24 = m1 + m6;
	const float a25 = m1 - m6;
	const float a26 = m1 + m7;

	y[0] = a09 + a11;
	y[2] = m8 - a26;
	y[4] = m4 - a21;
	y[6] = m5;
	y[8] = a22 - m3;
	y[10] = a25 - m7;
	y[12] = a11 - 2.0f * a09;
	y[14] = a24 + m8;
	y[16] = a23 + m4;
}

// Szu-Wei Lee, "Improved algorithm for efficient computation of the forward and backward MDCT in MPEG audio coder", 2001
static void transform_long(float *x, const float *window, float *overlap)
{
	static const float outer[18] = {
		1.9980964431637156f, 1.9828897227476208f, 1.9525920142398667f, 1.9074339014964539f, 1.8477590650225735f, 1.7740216663564434f,
		1.6867828916257714f, 1.5867066805824706f, 1.4745546736202479f, 1.3511804152313207f, 1.2175228580174413f, 1.0745992166936478f,
		0.9234972264700677f, 0.7653668647301797f, 0.6014115990085461f, 0.4328792278762058f, 0.2610523844401030f, 0.0872387747306720f,
	};
	static const float inner[9] = {
		1.9923893961834911f, 1.9318516525781366f, 1.8126155740732999f, 1.6383040885779836f, 1.41421356237309504880f,
		1.1471528727020923f, 0.8452365234813989f, 0.5176380902050419f, 0.1743114854953163f,
	};
	float s[18];
	float even[9];
	float odd[9];
	float y[19];

	for (int i = 0; i < 18; i++)
		s[i] = outer[i] * x[i];
	for (int i = 0; i < 9; i++) {
		even[i] = s[i] + s[17 - i];
		odd[i] = inner[i] * (s[i] - s[17 - i]);
	}
	transform9(even, y);
	transform9(odd, y + 1);
	for (int i = 3; i < 18; i += 2)
		y[i] -= y[i - 2];
	y[0] /= 2.0f;
	for (int i = 1; i < 18; i++)
		y[i] = y[i] / 2.0f - y[i - 1];
	for (int i = 0; i < 9; i++)
		x[i] = overlap[i] + y[9 + i] * window[i];
	for (int i = 9; i < 18; i++)
		x[i] = overlap[i] - y[26 - i] * window[i];
	for (int i = 18; i < 27; i++)
		overlap[i - 18] = -y[26 - i] * window[i];
	for (int i = 27; i < 36; i++)
		overlap[i - 18] = -y[i - 27] * window[i];
}

static void transform_short(float *x, float *overlap)
{
	const float *const window = long_windows[BLOCK_SHORT];
	float out[36] = { 0 };

	for (int w = 0; w < 3; w++) {
		float *const o = out + 6 + 6 * w;

		for (int i = 0; i < 3; i++) {
			float l = x[w] * cos12[i][0];
			float r = x[w] * cos12[i + 3][0];

			for (int k = 1; k < 6; k++) {
				l += x[3 * k + w] * cos12[i][k];
				r += x[3 * k + w] * cos12[i + 3][k];
			}
			o[2 - i] += -l * window[2 - i];
			o[i + 3] += l * window[i + 3];
			o[i + 6] += r * window[i + 6];
			o[11 - i] += r * window[11 - i];
		}
	}
	for (int i = 0; i < 18; i++) {
		x[i] = out[i] + overlap[i];
		overlap[i] = out[i + 18];
	}
}

static void transform(const struct part *p, float (*overlap)[18], float *s)
{
	const unsigned parts = (p->end + 17) / 18;
	const unsigned longs = p->block != BLOCK_SHORT ? 32 : p->mixed ? 2 : 0;
	const float *const window = long_windows[p->block == BLOCK_SHORT ? BLOCK_LONG : p->block];

	for (unsigned i = 0; i < 32; i++, s += 18) {
		if (i >= parts) {
			memcpy(s, overlap[i], sizeof(overlap[i]));
			memset(overlap[i], 0, sizeof(overlap[i]));
		} else if (i < longs) {
			transform_long(s, window, overlap[i]);
		} else {
			transform_short(s, overlap[i]);
		}
		for (int k = 1; i & 1 && k < 18; k += 2)
			s[k] = -s[k];
	}
}

// Byeong Gi Lee's fast cosine transform: a half with the sums and one with the differences, each transformed, and mixed again
static inline void split(const float *x, float *out, unsigned n, const float *cosines)
{
	for (unsigned i = 0; i < n / 2; i++) {
		out[i] = x[i] + x[n - 1 - i];
		out[n / 2 + i] = (x[i] - x[n - 1 - i]) * cosines[i];
	}
}

static inline void join(const float *s, float *out, unsigned n)
{
	for (unsigned i = 0; i < n / 2 - 1; i++) {
		out[2 * i] = s[i];
		out[2 * i + 1] = s[n / 2 + i] + s[n / 2 + i + 1];
	}
	out[n - 2] = s[n / 2 - 1];
	out[n - 1] = s[n - 1];
}

static inline void cosine4(float *x)
{
	static const float cosines[2] = { 0.5411961001461970f, 1.3065629648763764f };
	float s[4];
	float t[4];

	split(x, s, 4, cosines);
	for (int i = 0; i < 4; i += 2) {
		t[i] = s[i] + s[i + 1];
		t[i + 1] = (s[i] - s[i + 1]) * ROOT_HALF;
	}
	join(t, x, 4);
}

static inline void cosine8(float *x)
{
	static const float cosines[4] = { 0.5097955791041592f, 0.6013448869350453f, 0.8999762231364156f, 2.5629154477415055f };
	float s[8];

	split(x, s, 8, cosines);
	cosine4(s);
	cosine4(s + 4);
	join(s, x, 8);
}

static inline void cosine16(float *x)
{
	static const float cosines[8] = {
		0.5024192861881557f, 0.5224986149396889f, 0.5669440348163577f, 0.6468217833599901f, 0.7881546234512502f, 1.0606776859903471f,
		1.7224470982383342f, 5.1011486186891553f,
	};
	float s[16];

	split(x, s, 16, cosines);
	cosine8(s);
	cosine8(s + 8);
	join(s, x, 16);
}

static void cosine32(float *x)
{
	static const float cosines[16] = {
		0.5006029982351963f, 0.5054709598975436f, 0.5154473099226246f, 0.5310425910897841f, 0.5531038960344445f, 0.5829349682061339f,
		0.6225041230356648f, 0.6748083414550057f, 0.7445362710022986f, 0.8393496454155268f, 0.9725682378619608f, 1.1694399334328847f,
		1.4841646163141662f, 2.0577810099534108f, 3.4076084184687190f, 10.1900081235480329f,
	};
	float s[32];

	split(x, s, 32, cosines);
	cosine16(s);
	cosine16(s + 16);
	join(s, x, 32);
}

static void synthesize(struct mp3 *m, unsigned c, float *out)
{
	const float *const in = m->spectrum[c];

	for (int k = 0; k < 18; k++, out += 32) {
		float (*const all)[64] = m->history[c];
		float *const v = all[m->newest[c]];
		float d[32];
		float sum[32] = { 0 };

		for (int i = 0; i < 32; i++)
			d[i] = in[18 * i + k];
		cosine32(d);
		for (int i = 1; i < 16; i++) {
			v[48 - i] = v[48 + i] = -d[i];
			v[32 - i] = -d[16 + i];
			v[i] = d[16 + i];
		}
		v[0] = d[16];
		v[32] = -d[16];
		v[48] = -d[0];
		v[16] = 0.0f;
		for (unsigned j = 0; j < 8; j++) {
			const float *const v0 = all[(m->newest[c] + 2 * j) & 15];
			const float *const v1 = all[(m->newest[c] + 2 * j + 1) & 15] + 32;
			const float *const w = WINDOW_D + 64 * j;

			for (int i = 0; i < 32; i++) {
				sum[i] += v0[i] * w[i];
				sum[i] += v1[i] * w[32 + i];
			}
		}
		for (int i = 0; i < 32; i++)
			out[i] = sum[i] < -1.0f ? -1.0f : sum[i] > 1.0f ? 1.0f : sum[i];
		m->newest[c] = (m->newest[c] + 15) & 15;
	}
}

//
// Frames
//

// Adds the sound of a frame to the stock. How many bytes of it are missing, because frames before this one are.
static uint32_t stock_up(struct mp3 *m, const uint8_t *data, size_t len, size_t back)
{
	const size_t have = m->stock_len - m->stock_used;
	const size_t keep = back < have ? back : have;

	memmove(m->stock, m->stock + m->stock_len - keep, keep);
	memcpy(m->stock + keep, data, len);
	m->stock_len = keep + len;
	m->stock_used = 0;
	return (uint32_t)(back - keep);
}

// The samples of all granules, as they are in the stock
static bool read_granules(struct mp3 *m, const struct mp3_head *h, struct side *side, uint32_t missing, float (*samples)[2][576])
{
	struct bits b = { 0 };
	uint32_t skipped = 0;
	size_t at = 0;

	for (uint32_t g = 0; g < h->frames / 576; g++) {
		if (skipped < missing) {
			// A part of it is missing, so it is silent.
			for (unsigned c = 0; c < h->channels; c++) {
				memset(samples[g][c], 0, sizeof(samples[g][c]));
				skipped += side->part[g][c].bits;
			}
			if (skipped > missing)
				at = skipped - missing;
			continue;
		}
		for (unsigned c = 0; c < h->channels; c++) {
			struct part *const p = &side->part[g][c];
			uint32_t scales;

			if (at / 8 >= m->stock_len)
				return false;
			b = (struct bits){ .data = m->stock, .at = at / 8, .end = m->stock_len };
			take_bits(&b, at % 8);
			scales = h->version == 1 ? read_scales1(&b, side, g, c) : read_scales2(&b, p, c > 0 && h->intensity);
			if (scales > p->bits || !read_samples(&b, p, p->bits - scales, samples[g][c]))
				return false;
			at += p->bits;
			if (8 * b.at - b.count > 8 * m->stock_len || at > 8 * m->stock_len)
				return false;
		}
	}
	at = (at + 7) / 8;
	m->stock_used = at < m->stock_len ? at : m->stock_len;
	return true;
}

bool mp3_decode(struct mp3 *m, const struct mp3_head *h, const uint8_t *data)
{
	static pthread_once_t once = PTHREAD_ONCE_INIT;
	const size_t side_at = h->sum ? 6 : 4;
	const size_t sound_at = side_at + mp3_side_size(h);
	struct bits b = { .data = data, .at = side_at, .end = h->size };
	float samples[2][2][576];
	struct side side;
	uint32_t missing;

	pthread_once(&once, make_tables);
	if (sound_at > h->size || !read_side(&b, &side, h)) {
		m->stock_len = m->stock_used = 0;
		return false;
	}
	if (side.back + h->size - sound_at > sizeof(m->stock))
		return false;
	missing = 8 * stock_up(m, data + sound_at, h->size - sound_at, side.back);
	if (!read_granules(m, h, &side, missing, samples)) {
		m->stock_len = m->stock_used = 0;
		return false;
	}
	for (uint32_t g = 0; g < h->frames / 576; g++) {
		struct part *const p = side.part[g];

		for (unsigned c = 0; c < h->channels; c++) {
			memcpy(m->spectrum[c], samples[g][c], sizeof(m->spectrum[c]));
			scale_samples(&p[c], h->rate_index, m->spectrum[c]);
		}
		if (h->channels == 2 && !undo_joint(m, h, p))
			return false;
		for (unsigned c = 0; c < h->channels; c++) {
			if (p[c].block == BLOCK_SHORT)
				reorder(&p[c], h->rate_index, m->spectrum[c]);
			if (p[c].block != BLOCK_SHORT || p[c].mixed)
				smooth_borders(&p[c], m->spectrum[c]);
			transform(&p[c], m->overlap[c], m->spectrum[c]);
			synthesize(m, c, m->out[c] + 576 * g);
		}
	}
	return true;
}
