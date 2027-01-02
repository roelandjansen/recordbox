// Copyright (c) 2019-2022 The Project Symphonia Developers.
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
// distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "aac.h"

#include <math.h>
#include <pthread.h>
#include <string.h>

#include "aac_tables.h"
#include "sound_read_bits.h"

#define PI 3.14159265358979323846
#define ROOT_HALF 0.707106781186547524400844362104849039f
#define TREE_MAX 2048
#define BOOK_SCALE 0
#define FAST 9
#define SHORT (AAC_BLOCK / 8)
#define POINT_0 (AAC_BLOCK / 2 - SHORT / 2)
#define POINT_1 (AAC_BLOCK / 2 + SHORT / 2)

// What a band can have instead of the number of a book
enum {
	BAND_EMPTY = 0,
	BAND_ESCAPE = 11,			// the last book
	BAND_WRONG = 12,
	BAND_NOISE = 13,
	BAND_SHARED_OPPOSITE = 14,		// the right channel is the left one, less loud
	BAND_SHARED = 15,
};

// The first bits of a code: what it means, or where to go on
struct fast {
	uint8_t len;
	uint16_t value;
	int16_t node;
};

struct complex {
	float re;
	float im;
};

// The change from a spectrum to sound
struct change {
	unsigned size;				// of the Fourier transform
	struct complex turns[AAC_BLOCK / 2];
	uint16_t places[AAC_BLOCK / 2];
};

static struct fast fast[12][1 << FAST];
static int16_t tree[TREE_MAX][2];		// the next node, -1 - value at the end, or 0 for a code that does not exist
static int tree_len = 1;
static float power43[8192];
static float loudness[256];
static float shared[256];
static float windows_long[2][AAC_BLOCK];	// sine and Kaiser-Bessel
static float windows_short[2][SHORT];
static struct complex circle[10][AAC_BLOCK / 4];	// for each size of the Fourier transform
static struct change change_long;
static struct change change_short;

static const struct {
	uint32_t least;
	const uint16_t *bands_long;
	const uint16_t *bands_short;
	unsigned count_long;
	unsigned count_short;
	unsigned filter_long;			// the filters go up to this band
	unsigned filter_short;
} rates[12] = {
	{ 92017, AAC_BANDS_96K_LONG, AAC_BANDS_64K_SHORT, 41, 12, 31, 9 },
	{ 75132, AAC_BANDS_96K_LONG, AAC_BANDS_64K_SHORT, 41, 12, 31, 9 },
	{ 55426, AAC_BANDS_64K_LONG, AAC_BANDS_64K_SHORT, 47, 12, 34, 10 },
	{ 46009, AAC_BANDS_48K_LONG, AAC_BANDS_48K_SHORT, 49, 14, 40, 14 },
	{ 37566, AAC_BANDS_48K_LONG, AAC_BANDS_48K_SHORT, 49, 14, 42, 14 },
	{ 27713, AAC_BANDS_32K_LONG, AAC_BANDS_48K_SHORT, 51, 14, 51, 14 },
	{ 23004, AAC_BANDS_24K_LONG, AAC_BANDS_24K_SHORT, 47, 15, 46, 14 },
	{ 18783, AAC_BANDS_24K_LONG, AAC_BANDS_24K_SHORT, 47, 15, 46, 14 },
	{ 13856, AAC_BANDS_16K_LONG, AAC_BANDS_16K_SHORT, 43, 15, 42, 14 },
	{ 11502, AAC_BANDS_16K_LONG, AAC_BANDS_16K_SHORT, 43, 15, 42, 14 },
	{ 9391, AAC_BANDS_16K_LONG, AAC_BANDS_16K_SHORT, 43, 15, 42, 14 },
	{ 0, AAC_BANDS_8K_LONG, AAC_BANDS_8K_SHORT, 40, 15, 39, 14 },
};

//
// Tables
//

static void add_code(int root, uint32_t code, unsigned len, unsigned value)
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

static void make_book(unsigned book, const uint32_t *codes, const uint8_t *lens, unsigned count)
{
	const int root = tree_len++;

	for (unsigned i = 0; i < count; i++)
		add_code(root, codes[i], lens[i], i);
	for (unsigned i = 0; i < 1 << FAST; i++) {
		struct fast *const f = &fast[book][i];
		int node = root;

		for (unsigned k = 1; k <= FAST && node > 0; k++) {
			node = tree[node][i >> (FAST - k) & 1];
			if (node < 0) {
				f->len = (uint8_t)k;
				f->value = (uint16_t)(-1 - node);
			}
		}
		f->node = (int16_t)(node > 0 ? node : 0);
	}
}

static double bessel(double v)
{
	double sum = 1;

	for (int n = 63; n > 0; n--)
		sum = sum * (v / (double)(n * n)) + 1;
	return sum;
}

// The first half of both kinds of windows
static void make_windows(float *sine, float *kaiser, unsigned size, float alpha)
{
	const float step = (float)PI / (float)(2 * size);
	const float slope = alpha * (float)PI / (float)size;
	const double square = (double)(slope * slope);
	double sums[AAC_BLOCK];
	double sum = 0;

	for (unsigned i = 0; i < size; i++) {
		sine[i] = sinf(((float)i + 0.5f) * step);
		sum += bessel((double)(i * (size - i)) * square);
		sums[i] = sum;
	}
	sum += 1;
	for (unsigned i = 0; i < size; i++)
		kaiser[i] = (float)sqrt(sums[i] / sum);
}

static void make_change(struct change *c, unsigned samples)
{
	const double scale = sqrt(1.0 / (2.0 * samples));
	const unsigned bits = (unsigned)__builtin_ctz(samples / 2);

	c->size = samples / 2;
	for (unsigned i = 0; i < c->size; i++) {
		const double angle = PI / samples * (0.125 + i);
		unsigned place = 0;

		for (unsigned k = 0; k < bits; k++)
			place |= (i >> k & 1) << (bits - 1 - k);
		c->turns[i] = (struct complex){ (float)(scale * cos(angle)), (float)(scale * sin(angle)) };
		c->places[i] = (uint16_t)place;
	}
}

static void make_tables(void)
{
	make_book(BOOK_SCALE, AAC_BOOK_SCALE_CODES, AAC_BOOK_SCALE_LENS, 121);
	make_book(1, AAC_BOOK_1_CODES, AAC_BOOK_1_LENS, 81);
	make_book(2, AAC_BOOK_2_CODES, AAC_BOOK_2_LENS, 81);
	make_book(3, AAC_BOOK_3_CODES, AAC_BOOK_3_LENS, 81);
	make_book(4, AAC_BOOK_4_CODES, AAC_BOOK_4_LENS, 81);
	make_book(5, AAC_BOOK_5_CODES, AAC_BOOK_5_LENS, 81);
	make_book(6, AAC_BOOK_6_CODES, AAC_BOOK_6_LENS, 81);
	make_book(7, AAC_BOOK_7_CODES, AAC_BOOK_7_LENS, 64);
	make_book(8, AAC_BOOK_8_CODES, AAC_BOOK_8_LENS, 64);
	make_book(9, AAC_BOOK_9_CODES, AAC_BOOK_9_LENS, 169);
	make_book(10, AAC_BOOK_10_CODES, AAC_BOOK_10_LENS, 169);
	make_book(BAND_ESCAPE, AAC_BOOK_11_CODES, AAC_BOOK_11_LENS, 289);
	for (int i = 0; i < 8192; i++)
		power43[i] = powf((float)i, 4.0f / 3.0f);
	for (int i = 0; i < 256; i++) {
		loudness[i] = powf(2.0f, 0.25f * (float)(i - 156));
		shared[i] = powf(0.5f, 0.25f * (float)(i - 155));
	}
	make_windows(windows_long[0], windows_long[1], AAC_BLOCK, 4.0f);
	make_windows(windows_short[0], windows_short[1], SHORT, 6.0f);
	for (unsigned bits = 1; bits < 10; bits++) {
		const unsigned half = 1u << (bits - 1);

		for (unsigned k = 0; k < half; k++)
			circle[bits][k] = (struct complex){ (float)cos(PI / half * k), -(float)sin(PI / half * k) };
	}
	make_change(&change_long, AAC_BLOCK);
	make_change(&change_short, SHORT);
}

void aac_begin(struct aac *a, uint32_t rate, unsigned channels)
{
	static pthread_once_t once = PTHREAD_ONCE_INIT;

	pthread_once(&once, make_tables);
	memset(a, 0, sizeof(*a));
	while (rate < rates[a->kind].least)
		a->kind++;
	a->channels = channels;
	a->noise[0] = a->noise[1] = 0x1f2e3d4c;
}

//
// What a block says of itself
//

static bool past_end(const struct bits *b)
{
	return place_of_bits(b) > b->end;
}

// -1 for a code that does not exist
static int take_code(struct bits *b, unsigned book)
{
	const struct fast *f;
	int node;

	if (b->count < 24)
		refill(b);
	f = &fast[book][b->cache >> (64 - FAST)];
	if (f->len) {
		take_bits(b, f->len);
		return f->value;
	}
	take_bits(b, FAST);
	node = f->node;
	while (node > 0)
		node = tree[node][take_bits(b, 1)];
	return -1 - node;
}

static unsigned most_bands(const struct aac *a, const struct aac_channel *c)
{
	return c->shape == AAC_SHORT ? rates[a->kind].count_short : rates[a->kind].count_long;
}

static const uint16_t *places_of_bands(const struct aac *a, const struct aac_channel *c)
{
	return c->shape == AAC_SHORT ? rates[a->kind].bands_short : rates[a->kind].bands_long;
}

static bool read_windows(const struct aac *a, struct aac_channel *c, struct bits *b)
{
	c->kaiser_before = c->kaiser;
	if (take_bits(b, 1))
		return false;
	c->shape = take_bits(b, 2);
	c->kaiser = take_bits(b, 1);
	c->groups = 1;
	c->windows = 1;
	if (c->shape == AAC_SHORT) {
		c->windows = 8;
		c->bands = take_bits(b, 4);
		for (unsigned i = 0; i < 7; i++) {
			c->same_group[i] = take_bits(b, 1);
			if (!c->same_group[i])
				c->starts[c->groups++] = i + 1;
		}
	} else {
		c->bands = take_bits(b, 6);
		// (Prediction from earlier blocks belongs to other kinds of AAC.)
		if (take_bits(b, 1))
			return false;
	}
	c->starts[c->groups] = c->windows;
	return c->bands <= most_bands(a, c);
}

static void copy_windows(struct aac_channel *to, const struct aac_channel *from)
{
	to->kaiser_before = to->kaiser;
	to->shape = from->shape;
	to->kaiser = from->kaiser;
	memcpy(to->same_group, from->same_group, sizeof(to->same_group));
	memcpy(to->starts, from->starts, sizeof(to->starts));
	to->groups = from->groups;
	to->windows = from->windows;
	to->bands = from->bands;
}

static bool read_books(struct aac_channel *c, struct bits *b)
{
	const unsigned wide = c->shape == AAC_SHORT ? 3 : 5;
	const unsigned more = (1u << wide) - 1;

	for (unsigned g = 0; g < c->groups; g++) {
		for (unsigned k = 0; k < c->bands;) {
			const unsigned book = take_bits(b, 4);
			unsigned len = 0;
			unsigned n;

			do {
				n = take_bits(b, wide);
				len += n;
			} while (n == more && len <= c->bands);
			if (book == BAND_WRONG || len > c->bands - k || past_end(b))
				return false;
			memset(c->books[g] + k, (int)book, len);
			k += len;
		}
	}
	return true;
}

static bool read_scales(struct aac_channel *c, struct bits *b, int gain)
{
	bool first_noise = true;
	int share = 155;
	int noise = gain + 10;

	for (unsigned g = 0; g < c->groups; g++) {
		for (unsigned k = 0; k < c->bands; k++) {
			const unsigned book = c->books[g][k];
			int *const v = book == BAND_NOISE ? &noise : book >= BAND_SHARED_OPPOSITE ? &share : &gain;
			int step;

			c->scales[g][k] = 0;
			if (book == BAND_EMPTY)
				continue;
			if (book == BAND_NOISE && first_noise) {
				first_noise = false;
				step = (int)take_bits(b, 9) - 256;
			} else {
				step = take_code(b, BOOK_SCALE);
				if (step < 0)
					return false;
				step -= 60;
			}
			*v += step;
			if (*v < 0 || *v > 255)
				return false;
			c->scales[g][k] = book >= BAND_SHARED_OPPOSITE ? shared[*v] : loudness[*v];
		}
	}
	return true;
}

static bool read_pulses(struct aac_channel *c, struct bits *b)
{
	c->pulses = 0;
	if (!take_bits(b, 1))
		return true;
	c->pulses = take_bits(b, 2) + 1;
	c->pulse_band = take_bits(b, 6);
	for (unsigned i = 0; i < c->pulses; i++) {
		c->pulse_steps[i] = (uint8_t)take_bits(b, 5);
		c->pulse_sizes[i] = (uint8_t)take_bits(b, 4);
	}
	return c->shape != AAC_SHORT;
}

static bool read_filter(struct aac_filter *f, struct bits *b, bool is_short, bool fine)
{
	const float half_turn = (float)(PI / 2);
	const float up = ((fine ? 8.0f : 4.0f) - 0.5f) / half_turn;
	const float down = ((fine ? 8.0f : 4.0f) + 0.5f) / half_turn;
	unsigned wide;

	f->length = take_bits(b, is_short ? 4 : 6);
	f->order = take_bits(b, is_short ? 3 : 5);
	if (f->order > (is_short ? 7 : 12))
		return false;
	if (f->order == 0)
		return true;
	f->down = take_bits(b, 1);
	wide = (fine ? 4 : 3) - take_bits(b, 1);
	for (unsigned m = 0; m < f->order; m++) {
		const float v = (float)take_signed(b, wide);
		const float last = sinf(v >= 0 ? v / up : v / down);
		float before[20];

		memcpy(before, f->factors, sizeof(before));
		for (unsigned i = 0; i < m; i++)
			f->factors[i] = before[i] + last * before[m - 1 - i];
		f->factors[m] = last;
	}
	return true;
}

static bool read_filters(struct aac_channel *c, struct bits *b)
{
	const bool is_short = c->shape == AAC_SHORT;

	memset(c->filter_counts, 0, sizeof(c->filter_counts));
	if (!take_bits(b, 1))
		return true;
	for (unsigned w = 0; w < c->windows; w++) {
		bool fine;

		c->filter_counts[w] = take_bits(b, is_short ? 1 : 2);
		fine = c->filter_counts[w] && take_bits(b, 1);
		for (unsigned i = 0; i < c->filter_counts[w]; i++) {
			if (!read_filter(&c->filters[w][i], b, is_short, fine))
				return false;
		}
	}
	return true;
}

//
// The spectrum
//

static void make_noise(uint32_t *noise, float scale, float *out, unsigned count)
{
	float energy = 0;

	for (unsigned i = 0; i < count; i++) {
		*noise = *noise * 1664525 + 1013904223;
		out[i] = (float)(int16_t)(*noise >> 16);
		energy += out[i] * out[i];
	}
	scale /= sqrtf(energy);
	for (unsigned i = 0; i < count; i++)
		out[i] *= scale;
}

static float take_sign(struct bits *b, float v)
{
	return v != 0 && take_bits(b, 1) ? -v : v;
}

// A number too large for the book. 0 when there is no such number.
static unsigned take_large(struct bits *b)
{
	unsigned n = 4;

	while (take_bits(b, 1)) {
		if (++n > 12)
			return 0;
	}
	return (1u << n) + take_bits(b, n);
}

static bool read_band(struct bits *b, unsigned book, float scale, float *out, unsigned count)
{
	if (book <= 4) {
		const float steps[3] = { 0, scale, 2.51984209978974632953f * scale };

		for (unsigned i = 0; i < count; i += 4) {
			int v = take_code(b, book);

			if (v < 0)
				return false;
			for (unsigned k = 4; k-- > 0; v /= 3)
				out[i + k] = book <= 2 ? (float)(v % 3 - 1) * scale : steps[v % 3];
			for (unsigned k = 0; book > 2 && k < 4; k++)
				out[i + k] = take_sign(b, out[i + k]);
		}
		return true;
	}
	for (unsigned i = 0; i < count; i += 2) {
		static const uint8_t sizes[12] = { [5] = 9, 9, 8, 8, 13, 13, 17 };
		const int v = take_code(b, book);
		int pair[2] = { v / sizes[book], v % sizes[book] };

		if (v < 0)
			return false;
		if (book <= 6) {
			for (unsigned k = 0; k < 2; k++)
				out[i + k] = (pair[k] < 4 ? -power43[4 - pair[k]] : power43[pair[k] - 4]) * scale;
			continue;
		}
		if (book == BAND_ESCAPE) {
			const bool minus[2] = { pair[0] && take_bits(b, 1), pair[1] && take_bits(b, 1) };

			for (unsigned k = 0; k < 2; k++) {
				const unsigned large = pair[k] == 16 ? take_large(b) : (unsigned)pair[k];

				if (pair[k] && !large)
					return false;
				out[i + k] = (minus[k] ? -power43[large] : power43[large]) * scale;
			}
			continue;
		}
		for (unsigned k = 0; k < 2; k++)
			out[i + k] = take_sign(b, power43[pair[k]]) * scale;
	}
	return true;
}

static bool read_spectrum(const struct aac *a, struct aac_channel *c, struct bits *b, uint32_t *noise)
{
	const uint16_t *const places = places_of_bands(a, c);

	memset(c->spectrum, 0, sizeof(c->spectrum));
	for (unsigned g = 0; g < c->groups; g++) {
		for (unsigned k = 0; k < c->bands; k++) {
			const unsigned book = c->books[g][k];
			const unsigned count = places[k + 1] - places[k];

			for (unsigned w = c->starts[g]; w < c->starts[g + 1]; w++) {
				float *const out = c->spectrum + w * SHORT + places[k];

				if (book == BAND_NOISE)
					make_noise(noise, c->scales[g][k], out, count);
				else if (book >= 1 && book <= BAND_ESCAPE && !read_band(b, book, c->scales[g][k], out, count))
					return false;
			}
			if (past_end(b))
				return false;
		}
	}
	return true;
}

static bool read_channel(const struct aac *a, struct aac_channel *c, struct bits *b, uint32_t *noise, bool have_windows)
{
	const int gain = (int)take_bits(b, 8);

	if (!have_windows && !read_windows(a, c, b))
		return false;
	// (The bit after the filters belongs to another kind of AAC.)
	return read_books(c, b) && read_scales(c, b, gain) && read_pulses(c, b) && read_filters(c, b) && !take_bits(b, 1) && read_spectrum(a, c, b, noise);
}

// What the two channels have in common
static void join(const struct aac *a, struct aac_channel *left, struct aac_channel *right, bool (*middle)[AAC_BANDS], bool opposite)
{
	const uint16_t *const places = places_of_bands(a, left);
	unsigned g = 0;

	for (unsigned w = 0; w < left->windows; w++) {
		if (w > 0 && !left->same_group[w - 1])
			g++;
		for (unsigned k = 0; k < left->bands; k++) {
			float *const l = left->spectrum + w * SHORT + places[k];
			float *const r = right->spectrum + w * SHORT + places[k];
			const unsigned count = places[k + 1] - places[k];
			const unsigned book = right->books[g][k];

			if (book >= BAND_SHARED_OPPOSITE) {
				const bool minus = (book == BAND_SHARED_OPPOSITE) != (opposite && middle[g][k]);
				const float scale = minus ? -right->scales[g][k] : right->scales[g][k];

				for (unsigned i = 0; i < count; i++)
					r[i] = scale * l[i];
			} else if (book != BAND_NOISE && left->books[g][k] != BAND_NOISE && middle[g][k]) {
				for (unsigned i = 0; i < count; i++) {
					const float side = l[i] - r[i];

					l[i] += r[i];
					r[i] = side;
				}
			}
		}
	}
}

static bool read_pair(struct aac *a, struct bits *b)
{
	struct aac_channel *const left = &a->channel[0];
	struct aac_channel *const right = &a->channel[1];
	const bool together = take_bits(b, 1);
	bool middle[AAC_WINDOWS][AAC_BANDS] = { 0 };
	unsigned kind = 0;

	if (together) {
		if (!read_windows(a, left, b))
			return false;
		kind = take_bits(b, 2);
		if (kind == 3)
			return false;
		for (unsigned g = 0; g < left->groups; g++) {
			for (unsigned k = 0; k < left->bands; k++)
				middle[g][k] = kind == 2 || (kind == 1 && take_bits(b, 1));
		}
		copy_windows(right, left);
	}
	if (!read_channel(a, left, b, &a->noise[0], together) || !read_channel(a, right, b, &a->noise[0], together))
		return false;
	if (together)
		join(a, left, right, middle, kind == 1);
	return true;
}

//
// From the spectrum to sound
//

static void add_pulses(const struct aac *a, struct aac_channel *c)
{
	const uint16_t *const places = places_of_bands(a, c);
	unsigned band = c->pulse_band;
	unsigned at;

	if (c->pulses == 0 || band >= most_bands(a, c))
		return;
	at = places[band];
	for (unsigned i = 0; i < c->pulses; i++) {
		float scale;
		float v;

		at += c->pulse_steps[i];
		if (at >= AAC_BLOCK)
			return;
		while (places[band + 1] <= at)
			band++;
		if (band >= c->bands || c->books[0][band] >= BAND_WRONG || c->scales[0][band] == 0)
			continue;
		scale = c->scales[0][band];
		v = c->spectrum[at] / scale;
		v = v > 0 ? powf(v, 0.75f) + (float)c->pulse_sizes[i] : -powf(-v, 0.75f) - (float)c->pulse_sizes[i];
		c->spectrum[at] = (v > 0 ? powf(v, 4.0f / 3.0f) : -powf(-v, 4.0f / 3.0f)) * scale;
	}
}

static void filter(const struct aac *a, struct aac_channel *c)
{
	const uint16_t *const places = places_of_bands(a, c);
	unsigned most = c->shape == AAC_SHORT ? rates[a->kind].filter_short : rates[a->kind].filter_long;

	if (most > c->bands)
		most = c->bands;
	for (unsigned w = 0; w < c->windows; w++) {
		unsigned bottom = most_bands(a, c);

		for (unsigned n = 0; n < c->filter_counts[w]; n++) {
			const struct aac_filter *const f = &c->filters[w][n];
			const unsigned top = bottom;
			unsigned first;
			unsigned count;

			bottom = top > f->length ? top - f->length : 0;
			first = places[bottom < most ? bottom : most];
			count = places[top < most ? top : most] - first;
			for (unsigned m = 0; m < count; m++) {
				float *const s = c->spectrum + w * SHORT + (f->down ? first + count - 1 - m : first + m);

				for (unsigned j = 0; j < (m < f->order ? m : f->order); j++)
					*s -= (f->down ? s[j + 1] : s[-(int)j - 1]) * f->factors[j];
			}
		}
	}
}

// One pair of numbers in a step of the Fourier transform: `q` has been turned already.
static void cross(struct complex *p, struct complex *q, struct complex turned)
{
	*q = (struct complex){ p->re - turned.re, p->im - turned.im };
	*p = (struct complex){ p->re + turned.re, p->im + turned.im };
}

static struct complex turn(struct complex v, struct complex by)
{
	return (struct complex){ v.re * by.re - v.im * by.im, v.re * by.im + v.im * by.re };
}

static void fourier(struct complex *x, unsigned count)
{
	for (unsigned size = 2, bits = 1; size <= count; size *= 2, bits++) {
		const unsigned half = size / 2;
		const struct complex *const turns = circle[bits];

		if (size > 32) {
			for (unsigned at = 0; at < count; at += size) {
				for (unsigned k = 0; k < half; k++)
					cross(&x[at + k], &x[at + half + k], turn(x[at + half + k], turns[k]));
			}
			continue;
		}
		// (For these the turns by an eighth are written out, as in symphonia: that gives the same last bits.)
		for (unsigned k = 0; k < half; k++) {
			for (unsigned at = k; at < count; at += size) {
				struct complex v = x[at + half];
				const float a = ROOT_HALF * v.re;
				const float b = ROOT_HALF * v.im;

				if (8 * k == size)
					v = (struct complex){ a + b, b - a };
				else if (4 * k == size)
					v = (struct complex){ v.im, -v.re };
				else if (8 * k == 3 * size)
					v = (struct complex){ b - a, -a - b };
				else if (k)
					v = turn(v, turns[k]);
				cross(&x[at], &x[at + half], v);
			}
		}
	}
}

// 2 * size numbers in, 4 * size out
static void change(const struct change *c, const float *in, float *out)
{
	const unsigned n = c->size;
	struct complex x[AAC_BLOCK / 2];
	float *const parts[4] = { out, out + n, out + 2 * n, out + 3 * n };

	for (unsigned i = 0; i < n; i++) {
		const float even = in[2 * i];
		const float odd = -in[2 * n - 1 - 2 * i];
		const struct complex w = c->turns[i];

		x[c->places[i]] = (struct complex){ odd * w.im - even * w.re, odd * w.re + even * w.im };
	}
	fourier(x, n);
	for (unsigned i = 0; i < n; i++) {
		const struct complex w = c->turns[i];
		const float re = w.re * x[i].re + w.im * x[i].im;
		const float im = w.im * x[i].re - w.re * x[i].im;

		if (i < n / 2) {
			const unsigned up = 2 * i;
			const unsigned down = n - 1 - up;

			parts[0][down] = -im;
			parts[1][up] = im;
			parts[2][down] = re;
			parts[3][up] = re;
		} else {
			const unsigned up = 2 * i - n;
			const unsigned down = n - 1 - up;

			parts[0][up] = -re;
			parts[1][down] = re;
			parts[2][up] = im;
			parts[3][down] = im;
		}
	}
}

static void sound_of(const struct aac *a, struct aac_channel *c, float *out)
{
	const float *const before_long = windows_long[c->kaiser_before];
	const float *const before_short = windows_short[c->kaiser_before];
	const float *const after_long = windows_long[c->kaiser];
	const float *const after_short = windows_short[c->kaiser];
	float sound[2 * AAC_BLOCK];
	float eight[9 * SHORT] = { 0 };
	float *const rest = c->rest;

	add_pulses(a, c);
	filter(a, c);
	memcpy(out, rest, AAC_BLOCK * sizeof(*out));
	memset(rest, 0, AAC_BLOCK * sizeof(*rest));
	if (c->shape == AAC_SHORT) {
		for (unsigned w = 0; w < 8; w++) {
			const float *const rise = w ? after_short : before_short;
			float *const to = eight + w * SHORT;

			change(&change_short, c->spectrum + w * SHORT, sound);
			for (unsigned i = 0; i < SHORT; i++) {
				to[i] += sound[i] * rise[i];
				to[i + SHORT] += sound[i + SHORT] * after_short[SHORT - 1 - i];
			}
		}
		for (unsigned i = POINT_0; i < AAC_BLOCK; i++)
			out[i] += eight[i - POINT_0];
		memcpy(rest, eight + POINT_1, POINT_1 * sizeof(*rest));
		return;
	}
	change(&change_long, c->spectrum, sound);
	if (c->shape == AAC_STOP) {
		for (unsigned i = POINT_0; i < AAC_BLOCK; i++)
			out[i] += i < POINT_1 ? sound[i] * before_short[i - POINT_0] : sound[i];
	} else {
		for (unsigned i = 0; i < AAC_BLOCK; i++)
			out[i] += sound[i] * before_long[i];
	}
	if (c->shape == AAC_START) {
		for (unsigned i = 0; i < POINT_1; i++)
			rest[i] = i < POINT_0 ? sound[AAC_BLOCK + i] : sound[AAC_BLOCK + i] * after_short[SHORT - 1 - (i - POINT_0)];
	} else {
		for (unsigned i = 0; i < AAC_BLOCK; i++)
			rest[i] = sound[AAC_BLOCK + i] * after_long[AAC_BLOCK - 1 - i];
	}
}

//
// Blocks
//

static void skip_bytes(struct bits *b, unsigned n)
{
	while (n--)
		take_bits(b, 8);
}

// Which speakers there are; that is known already.
static void skip_speakers(struct bits *b)
{
	unsigned pairs;
	unsigned singles;
	unsigned others;

	take_bits(b, 10);
	pairs = take_bits(b, 4);
	pairs += take_bits(b, 4);
	pairs += take_bits(b, 4);
	singles = take_bits(b, 2);
	singles += take_bits(b, 3);
	others = take_bits(b, 4);
	if (take_bits(b, 1))
		take_bits(b, 4);
	if (take_bits(b, 1))
		take_bits(b, 4);
	if (take_bits(b, 1))
		take_bits(b, 3);
	for (unsigned i = 0; i < pairs + others; i++)
		take_bits(b, 5);
	for (unsigned i = 0; i < singles; i++)
		take_bits(b, 4);
	take_bits(b, b->count % 8);
	skip_bytes(b, take_bits(b, 8));
}

bool aac_decode(struct aac *a, const uint8_t *data, size_t len)
{
	struct bits b = { .data = data, .end = len };
	unsigned channels = 0;
	unsigned tag = 0;
	unsigned n;

	while (tag != 7 && 8 * ((int64_t)b.end - (int64_t)b.at) + b.count > 3) {
		tag = take_bits(&b, 3);
		switch (tag) {
		case 0:
		case 3:
			take_bits(&b, 4);
			if (channels >= a->channels || !read_channel(a, &a->channel[channels], &b, &a->noise[channels], false))
				return false;
			channels++;
			break;
		case 1:
			take_bits(&b, 4);
			if (channels + 2 > a->channels || !read_pair(a, &b))
				return false;
			channels += 2;
			break;
		case 2:
			return false;
		case 4:
			take_bits(&b, 4);
			{
				const bool whole = take_bits(&b, 1);

				n = take_bits(&b, 8);
				n += n == 255 ? take_bits(&b, 8) : 0;
				if (whole)
					take_bits(&b, b.count % 8);
			}
			skip_bytes(&b, n);
			break;
		case 5:
			skip_speakers(&b);
			break;
		case 6:
			n = take_bits(&b, 4);
			n += n == 15 ? take_bits(&b, 8) - 1 : 0;
			skip_bytes(&b, n);
			break;
		default:
			break;
		}
		if (past_end(&b))
			return false;
	}
	for (unsigned c = 0; c < a->channels; c++) {
		if (c < channels)
			sound_of(a, &a->channel[c], a->out[c]);
		else
			memset(a->out[c], 0, sizeof(a->out[c]));
	}
	return true;
}
