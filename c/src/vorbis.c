// Copyright (c) 2019-2022 The Project Symphonia Developers.
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
// distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "vorbis.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "bytes.h"

#define PI 3.14159265358979323846
#define FAST 10
#define POINTS_MAX 65
// Real files have far less than this.
#define ENTRIES_MAX (1u << 22)
#define VALUES_MAX (1u << 24)

// Bits, the lowest first
struct bits {
	const uint8_t *data;
	size_t len;				// in bits
	size_t at;
	bool over;				// more was asked for than there is
};

struct code {
	uint32_t code;				// from the top
	uint32_t entry;
	uint8_t len;
};

struct vorbis_book {
	unsigned dimensions;
	uint32_t entries;
	struct code *codes;			// in order
	uint32_t count;
	struct code fast[1 << FAST];
	float *values;				// `dimensions` for each entry; NULL if it has none
};

struct floor_class {
	unsigned count;
	unsigned bits;
	unsigned main;
	int books[8];				// -1 for none
};

// A curve through points: how loud each part of the spectrum is, roughly
struct vorbis_floor {
	unsigned parts;
	uint8_t kinds[32];
	struct floor_class classes[16];
	unsigned step;
	unsigned count;
	uint32_t x[POINTS_MAX];
	uint8_t order[POINTS_MAX];
	uint8_t below[POINTS_MAX];		// the points next to it, of those before it in the list
	uint8_t above[POINTS_MAX];
};

// What is left when the curve is taken out
struct vorbis_residue {
	unsigned type;
	uint32_t begin;
	uint32_t end;
	uint32_t part;
	unsigned classes;
	unsigned book;
	unsigned passes;
	int books[64][8];			// -1 for none
};

struct vorbis_mapping {
	unsigned pairs;
	uint8_t middle[256];
	uint8_t side[256];
	uint8_t group[VORBIS_CHANNELS];
	unsigned groups;
	uint8_t floors[16];
	uint8_t residues[16];
};

static const float LOUDNESS[256] = {
	1.0649863e-07f, 1.1341951e-07f, 1.2079015e-07f, 1.2863978e-07f,
	1.3699951e-07f, 1.4590251e-07f, 1.5538408e-07f, 1.6548181e-07f,
	1.7623575e-07f, 1.8768855e-07f, 1.9988561e-07f, 2.1287530e-07f,
	2.2670913e-07f, 2.4144197e-07f, 2.5713223e-07f, 2.7384213e-07f,
	2.9163793e-07f, 3.1059021e-07f, 3.3077411e-07f, 3.5226968e-07f,
	3.7516214e-07f, 3.9954229e-07f, 4.2550680e-07f, 4.5315863e-07f,
	4.8260743e-07f, 5.1396998e-07f, 5.4737065e-07f, 5.8294187e-07f,
	6.2082472e-07f, 6.6116941e-07f, 7.0413592e-07f, 7.4989464e-07f,
	7.9862701e-07f, 8.5052630e-07f, 9.0579828e-07f, 9.6466216e-07f,
	1.0273513e-06f, 1.0941144e-06f, 1.1652161e-06f, 1.2409384e-06f,
	1.3215816e-06f, 1.4074654e-06f, 1.4989305e-06f, 1.5963394e-06f,
	1.7000785e-06f, 1.8105592e-06f, 1.9282195e-06f, 2.0535261e-06f,
	2.1869758e-06f, 2.3290978e-06f, 2.4804557e-06f, 2.6416497e-06f,
	2.8133190e-06f, 2.9961443e-06f, 3.1908506e-06f, 3.3982101e-06f,
	3.6190449e-06f, 3.8542308e-06f, 4.1047004e-06f, 4.3714470e-06f,
	4.6555282e-06f, 4.9580707e-06f, 5.2802740e-06f, 5.6234160e-06f,
	5.9888572e-06f, 6.3780469e-06f, 6.7925283e-06f, 7.2339451e-06f,
	7.7040476e-06f, 8.2047000e-06f, 8.7378876e-06f, 9.3057248e-06f,
	9.9104632e-06f, 1.0554501e-05f, 1.1240392e-05f, 1.1970856e-05f,
	1.2748789e-05f, 1.3577278e-05f, 1.4459606e-05f, 1.5399272e-05f,
	1.6400004e-05f, 1.7465768e-05f, 1.8600792e-05f, 1.9809576e-05f,
	2.1096914e-05f, 2.2467911e-05f, 2.3928002e-05f, 2.5482978e-05f,
	2.7139006e-05f, 2.8902651e-05f, 3.0780908e-05f, 3.2781225e-05f,
	3.4911534e-05f, 3.7180282e-05f, 3.9596466e-05f, 4.2169667e-05f,
	4.4910090e-05f, 4.7828601e-05f, 5.0936773e-05f, 5.4246931e-05f,
	5.7772202e-05f, 6.1526565e-05f, 6.5524908e-05f, 6.9783085e-05f,
	7.4317983e-05f, 7.9147585e-05f, 8.4291040e-05f, 8.9768747e-05f,
	9.5602426e-05f, 0.00010181521f, 0.00010843174f, 0.00011547824f,
	0.00012298267f, 0.00013097477f, 0.00013948625f, 0.00014855085f,
	0.00015820453f, 0.00016848555f, 0.00017943469f, 0.00019109536f,
	0.00020351382f, 0.00021673929f, 0.00023082423f, 0.00024582449f,
	0.00026179955f, 0.00027881276f, 0.00029693158f, 0.00031622787f,
	0.00033677814f, 0.00035866388f, 0.00038197188f, 0.00040679456f,
	0.00043323036f, 0.00046138411f, 0.00049136745f, 0.00052329927f,
	0.00055730621f, 0.00059352311f, 0.00063209358f, 0.00067317058f,
	0.00071691700f, 0.00076350630f, 0.00081312324f, 0.00086596457f,
	0.00092223983f, 0.00098217216f, 0.0010459992f,  0.0011139742f,
	0.0011863665f,  0.0012634633f,  0.0013455702f,  0.0014330129f,
	0.0015261382f,  0.0016253153f,  0.0017309374f,  0.0018434235f,
	0.0019632195f,  0.0020908006f,  0.0022266726f,  0.0023713743f,
	0.0025254795f,  0.0026895994f,  0.0028643847f,  0.0030505286f,
	0.0032487691f,  0.0034598925f,  0.0036847358f,  0.0039241906f,
	0.0041792066f,  0.0044507950f,  0.0047400328f,  0.0050480668f,
	0.0053761186f,  0.0057254891f,  0.0060975636f,  0.0064938176f,
	0.0069158225f,  0.0073652516f,  0.0078438871f,  0.0083536271f,
	0.0088964928f,  0.009474637f,   0.010090352f,   0.010746080f,
	0.011444421f,   0.012188144f,   0.012980198f,   0.013823725f,
	0.014722068f,   0.015678791f,   0.016697687f,   0.017782797f,
	0.018938423f,   0.020169149f,   0.021479854f,   0.022875735f,
	0.024362330f,   0.025945531f,   0.027631618f,   0.029427276f,
	0.031339626f,   0.033376252f,   0.035545228f,   0.037855157f,
	0.040315199f,   0.042935108f,   0.045725273f,   0.048696758f,
	0.051861348f,   0.055231591f,   0.058820850f,   0.062643361f,
	0.066714279f,   0.071049749f,   0.075666962f,   0.080584227f,
	0.085821044f,   0.091398179f,   0.097337747f,   0.10366330f,
	0.11039993f,    0.11757434f,    0.12521498f,    0.13335215f,
	0.14201813f,    0.15124727f,    0.16107617f,    0.17154380f,
	0.18269168f,    0.19456402f,    0.20720788f,    0.22067342f,
	0.23501402f,    0.25028656f,    0.26655159f,    0.28387361f,
	0.30232132f,    0.32196786f,    0.34289114f,    0.36517414f,
	0.38890521f,    0.41417847f,    0.44109412f,    0.46975890f,
	0.50028648f,    0.53279791f,    0.56742212f,    0.60429640f,
	0.64356699f,    0.68538959f,    0.72993007f,    0.77736504f,
	0.82788260f,    0.88168307f,    0.9389798f,     1.0f,
};

static uint32_t peek(const struct bits *b)
{
	uint64_t v = 0;

	for (size_t i = b->at / 8, k = 0; k < 5 && i < (b->len + 7) / 8; i++, k++)
		v |= (uint64_t)b->data[i] << (8 * k);
	return (uint32_t)(v >> b->at % 8);
}

static uint32_t take(struct bits *b, unsigned n)
{
	const uint32_t v = n ? peek(b) & (UINT32_MAX >> (32 - n)) : 0;

	if (b->len - b->at < n) {
		b->over = true;
		return 0;
	}
	b->at += n;
	return v;
}

static unsigned width(uint32_t v)
{
	return v ? 32 - (unsigned)__builtin_clz(v) : 0;
}

static uint32_t turn_round(uint32_t v)
{
	v = __builtin_bswap32(v);
	v = (v >> 4 & 0x0f0f0f0f) | (v & 0x0f0f0f0f) << 4;
	v = (v >> 2 & 0x33333333) | (v & 0x33333333) << 2;
	return (v >> 1 & 0x55555555) | (v & 0x55555555) << 1;
}

//
// Books
//

static int by_code(const void *a, const void *b)
{
	const uint32_t x = ((const struct code *)a)->code;
	const uint32_t y = ((const struct code *)b)->code;

	return (x > y) - (x < y);
}

// The place of the code at the start of `bits`, which come from the top
static const struct code *find_code(const struct vorbis_book *book, uint32_t bits)
{
	uint32_t low = 0;
	uint32_t high = book->count;

	while (high - low > 1) {
		const uint32_t middle = low + (high - low) / 2;

		if (book->codes[middle].code <= bits)
			low = middle;
		else
			high = middle;
	}
	return &book->codes[low];
}

// Each code is the first one that is still free for its length.
static bool make_codes(struct vorbis_book *book, const uint8_t *lens)
{
	uint32_t next[33] = { 0 };
	uint32_t n = 0;

	for (uint32_t i = 0; i < book->entries; i++)
		book->count += lens[i] != 0;
	book->codes = malloc(((size_t)book->count + 1) * sizeof(*book->codes));
	if (!book->codes || !book->count)
		return false;
	for (uint32_t i = 0; i < book->entries; i++) {
		const unsigned len = lens[i];
		const uint32_t code = next[len];

		if (len == 0)
			continue;
		if (len < 32 && code >> len)
			return false;
		for (unsigned k = len; k > 0; k--) {
			if (next[k] & 1) {
				next[k] = next[k - 1] << 1;
				break;
			}
			next[k]++;
		}
		for (unsigned k = len + 1; k <= 32 && next[k] == code << (k - len); k++)
			next[k] = next[len] << (k - len);
		book->codes[n++] = (struct code){ code << (32 - len), i, (uint8_t)len };
	}
	// (A book with one entry has codes that mean nothing; others may not.)
	for (unsigned k = 1; k <= 32 && book->count > 1; k++) {
		if (next[k] & UINT32_MAX >> (32 - k))
			return false;
	}
	qsort(book->codes, book->count, sizeof(*book->codes), by_code);
	for (uint32_t i = 0; i < 1 << FAST; i++) {
		const struct code *const c = find_code(book, turn_round(i));

		if (c->len <= FAST)
			book->fast[i] = *c;
	}
	return true;
}

static float unpack(uint32_t v)
{
	const float f = ldexpf((float)(v & 0x1fffff), (int)(v >> 21 & 0x3ff) - 788);

	return v >> 31 ? -f : f;
}

static bool read_values(struct vorbis_book *book, struct bits *b, unsigned type, uint32_t *room)
{
	const size_t count = (size_t)book->entries * book->dimensions;
	const float least = unpack(take(b, 32));
	const float step = unpack(take(b, 32));
	const unsigned bits = take(b, 4) + 1;
	const bool add_up = take(b, 1);
	uint32_t numbers = (uint32_t)count;
	float *list;

	if (type == 1) {
		// The largest number that, to the power of the dimensions, is not more than the entries
		for (numbers = 0;; numbers++) {
			uint64_t power = 1;

			for (unsigned k = 0; k < book->dimensions && power <= book->entries; k++)
				power *= numbers + 1;
			if (power > book->entries)
				break;
		}
	}
	if (numbers == 0 || count > *room || numbers > (b->len - b->at) / bits)
		return false;
	*room -= (uint32_t)count;
	list = malloc(numbers * sizeof(*list));
	book->values = malloc(count * sizeof(*book->values));
	if (!list || !book->values) {
		free(list);
		return false;
	}
	for (uint32_t i = 0; i < numbers; i++)
		list[i] = (float)take(b, bits);
	for (uint32_t i = 0; i < book->entries; i++) {
		float *const out = book->values + (size_t)i * book->dimensions;
		float last = 0;
		uint32_t left = i;

		for (unsigned k = 0; k < book->dimensions; k++) {
			out[k] = list[type == 1 ? left % numbers : i * book->dimensions + k] * step + least + last;
			left /= numbers;
			if (add_up)
				last = out[k];
		}
	}
	free(list);
	return true;
}

static bool read_lens(const struct vorbis_book *book, struct bits *b, uint8_t *lens)
{
	if (take(b, 1)) {
		unsigned len = take(b, 5) + 1;

		for (uint32_t at = 0; at < book->entries; len++) {
			const uint32_t n = take(b, width(book->entries - at));

			if (b->over || n > book->entries - at || len > 32)
				return false;
			memset(lens + at, (int)len, n);
			at += n;
		}
		return true;
	}
	{
		const bool gaps = take(b, 1);

		for (uint32_t i = 0; i < book->entries && !b->over; i++)
			lens[i] = gaps && !take(b, 1) ? 0 : (uint8_t)(take(b, 5) + 1);
	}
	return !b->over;
}

static bool read_book(struct vorbis_book *book, struct bits *b, uint32_t *room, uint32_t *entries)
{
	uint8_t *lens;
	unsigned type;
	bool right;

	if (take(b, 24) != 0x564342)
		return false;
	book->dimensions = take(b, 16);
	book->entries = take(b, 24);
	if (b->over || !book->entries || !book->dimensions || width(book->dimensions) + width(book->entries) > 24 || book->entries > *entries)
		return false;
	*entries -= book->entries;
	lens = calloc(book->entries, 1);
	right = lens && read_lens(book, b, lens);
	type = take(b, 4);
	right = right && type <= 2 && (type == 0 || read_values(book, b, type, room)) && !b->over && make_codes(book, lens);
	free(lens);
	return right;
}

// -1 when the packet ends in it
static int32_t take_entry(struct bits *b, const struct vorbis_book *book)
{
	const uint32_t bits = peek(b);
	const struct code *c = &book->fast[bits & ((1 << FAST) - 1)];

	if (!c->len)
		c = find_code(book, turn_round(bits));
	if (c->len > b->len - b->at) {
		b->over = true;
		return -1;
	}
	b->at += c->len;
	return (int32_t)c->entry;
}

//
// Floors
//

static bool read_floor(struct vorbis_floor *f, struct bits *b, unsigned books)
{
	unsigned classes = 0;
	unsigned wide;

	// (The other kind was only used before Vorbis was finished.)
	if (take(b, 16) != 1)
		return false;
	f->parts = take(b, 5);
	for (unsigned i = 0; i < f->parts; i++) {
		f->kinds[i] = (uint8_t)take(b, 4);
		if (f->kinds[i] >= classes)
			classes = f->kinds[i] + 1u;
	}
	for (unsigned i = 0; i < classes; i++) {
		struct floor_class *const c = &f->classes[i];

		c->count = take(b, 3) + 1;
		c->bits = take(b, 2);
		c->main = c->bits ? take(b, 8) : 0;
		if (c->main >= books)
			return false;
		for (unsigned k = 0; k < 1u << c->bits; k++) {
			c->books[k] = (int)take(b, 8) - 1;
			if (c->books[k] >= (int)books)
				return false;
		}
	}
	f->step = take(b, 2) + 1;
	wide = take(b, 4);
	f->x[1] = 1u << wide;
	f->count = 2;
	for (unsigned i = 0; i < f->parts; i++) {
		for (unsigned k = 0; k < f->classes[f->kinds[i]].count; k++) {
			if (f->count == POINTS_MAX)
				return false;
			f->x[f->count++] = take(b, wide);
		}
	}
	for (unsigned i = 0; i < f->count; i++) {
		unsigned place = i;

		f->above[i] = 1;
		for (unsigned k = 0; k < i; k++) {
			if (f->x[k] == f->x[i])
				return false;
			if (f->x[k] < f->x[i] && f->x[k] > f->x[f->below[i]])
				f->below[i] = (uint8_t)k;
			if (f->x[k] > f->x[i] && f->x[k] < f->x[f->above[i]])
				f->above[i] = (uint8_t)k;
		}
		for (; place > 0 && f->x[f->order[place - 1]] > f->x[i]; place--)
			f->order[place] = f->order[place - 1];
		f->order[place] = (uint8_t)i;
	}
	return !b->over;
}

static float loudness_at(int y)
{
	return LOUDNESS[y < 0 ? 0 : y > 255 ? 255 : y];
}

static void draw_line(int x0, int y0, int x1, int y1, int n, float *out)
{
	const int dy = y1 - y0;
	const int dx = x1 - x0;
	const int base = dy / dx;
	const int rest = abs(dy) - abs(base) * dx;
	int error = 0;

	for (int x = x0; x < (x1 < n ? x1 : n); x++) {
		out[x] = loudness_at(y0);
		error += rest;
		y0 += base;
		if (error >= dx) {
			error -= dx;
			y0 += dy < 0 ? -1 : 1;
		}
	}
}

static void draw_floor(const struct vorbis_floor *f, const int *y, unsigned n, float *out)
{
	const int range = (int[]){ 256, 128, 86, 64 }[f->step - 1];
	bool used[POINTS_MAX] = { true, true };
	int real[POINTS_MAX] = { y[0], y[1] };
	int x0 = 0;
	int y0;

	for (unsigned i = 2; i < f->count; i++) {
		const unsigned low = f->below[i];
		const unsigned high = f->above[i];
		const int dy = real[high] - real[low];
		const int64_t off = (int64_t)abs(dy) * (f->x[i] - f->x[low]) / (f->x[high] - f->x[low]);
		const int guess = real[low] + (int)(dy < 0 ? -off : off);
		const int up = range - guess;
		const int room = 2 * (up < guess ? up : guess);

		real[i] = guess;
		if (y[i] == 0)
			continue;
		used[low] = used[high] = used[i] = true;
		if (y[i] >= room)
			real[i] = up > guess ? y[i] : guess - y[i] + up - 1;
		else
			real[i] = y[i] & 1 ? guess - (y[i] + 1) / 2 : guess + y[i] / 2;
		// (Only a damaged file goes beyond these.)
		real[i] = real[i] < 0 ? 0 : real[i] > 255 ? 255 : real[i];
	}
	y0 = real[0] * (int)f->step;
	for (unsigned i = 1; i < f->count; i++) {
		const unsigned k = f->order[i];

		if (used[k]) {
			const int x1 = (int)f->x[k];
			const int y1 = real[k] * (int)f->step;

			draw_line(x0, y0, x1, y1, (int)n, out);
			x0 = x1;
			y0 = y1;
		}
	}
	for (unsigned x = (unsigned)x0; x < n; x++)
		out[x] = loudness_at(y0);
}

// The curve of one channel. False when it has none, so the channel is silent; that is also so when the packet ends here.
static bool take_floor(const struct vorbis *v, const struct vorbis_floor *f, struct bits *b, unsigned n, float *out)
{
	static const uint8_t wide[4] = { 8, 7, 7, 6 };
	int y[POINTS_MAX];
	unsigned at = 2;

	if (!take(b, 1))
		return false;
	y[0] = (int)take(b, wide[f->step - 1]);
	y[1] = (int)take(b, wide[f->step - 1]);
	for (unsigned i = 0; i < f->parts && !b->over; i++) {
		const struct floor_class *const c = &f->classes[f->kinds[i]];
		uint32_t which = c->bits ? (uint32_t)take_entry(b, &v->books[c->main]) : 0;

		for (unsigned k = 0; k < c->count && !b->over; k++) {
			const int book = c->books[which & ((1u << c->bits) - 1)];

			which >>= c->bits;
			y[at++] = book < 0 ? 0 : take_entry(b, &v->books[book]);
		}
	}
	if (b->over)
		return false;
	draw_floor(f, y, n, out);
	return true;
}

//
// Residues
//

static bool read_residue(struct vorbis_residue *r, struct bits *b, unsigned books)
{
	unsigned passes[64];

	r->type = take(b, 16);
	r->begin = take(b, 24);
	r->end = take(b, 24);
	r->part = take(b, 24) + 1;
	r->classes = take(b, 6) + 1;
	r->book = take(b, 8);
	if (r->type > 2 || r->end < r->begin || r->book >= books)
		return false;
	for (unsigned i = 0; i < r->classes; i++) {
		passes[i] = take(b, 3);
		if (take(b, 1))
			passes[i] |= take(b, 5) << 3;
	}
	for (unsigned i = 0; i < r->classes; i++) {
		for (unsigned k = 0; k < 8; k++) {
			r->books[i][k] = -1;
			if (!(passes[i] >> k & 1))
				continue;
			r->books[i][k] = (int)take(b, 8);
			if (r->books[i][k] >= (int)books)
				return false;
			if (k >= r->passes)
				r->passes = k + 1;
		}
	}
	return !b->over;
}

// Adds to one part. False when the packet ends here; `damaged` when the book cannot be used for this.
static bool take_part(struct bits *b, const struct vorbis_book *book, bool spread, unsigned count, float *out, bool *damaged)
{
	const unsigned n = book->dimensions;
	const unsigned steps = count / n;

	if (!book->values) {
		*damaged = true;
		return false;
	}
	for (unsigned i = 0; i < steps; i++) {
		const int32_t entry = take_entry(b, book);
		const float *const values = book->values + (size_t)entry * n;

		if (entry < 0)
			return false;
		for (unsigned k = 0; k < n; k++)
			out[spread ? i + k * steps : i * n + k] += values[k];
	}
	return true;
}

// The parts of all vectors, each with `n` numbers. NULL for a vector that has none.
static bool take_parts(struct vorbis *v, const struct vorbis_residue *r, struct bits *b, unsigned n, float *const *vectors, unsigned count)
{
	const struct vorbis_book *const book = &v->books[r->book];
	const unsigned begin = r->begin < n ? r->begin : n;
	const unsigned end = r->end < n ? r->end : n;
	const unsigned parts = (end - begin) / r->part;
	bool damaged = false;

	for (unsigned pass = 0; pass < r->passes; pass++) {
		for (unsigned first = 0; first < parts; first += book->dimensions) {
			const unsigned last = parts - first < book->dimensions ? parts : first + book->dimensions;

			for (unsigned c = 0; c < count && pass == 0; c++) {
				uint32_t which;

				if (!vectors[c])
					continue;
				which = (uint32_t)take_entry(b, book);
				if (b->over)
					return true;
				for (unsigned i = first + book->dimensions; i-- > first; which /= r->classes) {
					if (i < last)
						v->classes[c * parts + i] = (uint8_t)(which % r->classes);
				}
			}
			for (unsigned i = first; i < last; i++) {
				for (unsigned c = 0; c < count; c++) {
					const int which = vectors[c] ? r->books[v->classes[c * parts + i]][pass] : -1;

					// (A packet may end early: then the rest is 0.)
					if (which >= 0 && !take_part(b, &v->books[which], r->type == 0, r->part, vectors[c] + begin + i * r->part, &damaged))
						return !damaged;
				}
			}
		}
	}
	return true;
}

// `used` says which channels have something, `mine` which ones belong to this residue.
static bool take_residue(struct vorbis *v, const struct vorbis_residue *r, struct bits *b, unsigned n, const bool *mine, const bool *used)
{
	float *vectors[VORBIS_CHANNELS] = { 0 };
	unsigned count = 0;
	bool any = false;
	bool right = true;

	for (unsigned c = 0; c < v->channels; c++) {
		if (!mine[c])
			continue;
		memset(v->residue[c], 0, n * sizeof(float));
		vectors[count++] = used[c] ? v->residue[c] : NULL;
		any = any || used[c];
	}
	if (!any)
		return true;
	if (r->type != 2)
		return take_parts(v, r, b, n, vectors, count);
	memset(v->mixed, 0, (size_t)n * count * sizeof(float));
	right = take_parts(v, r, b, n * count, &v->mixed, 1);
	for (unsigned c = 0, k = 0; c < v->channels; c++) {
		if (!mine[c])
			continue;
		for (unsigned i = 0; i < n; i++)
			v->residue[c][i] = v->mixed[i * count + k];
		k++;
	}
	return right;
}

//
// The first packets
//

static bool read_mapping(const struct vorbis *v, struct vorbis_mapping *m, struct bits *b)
{
	const unsigned wide = width(v->channels - 1);

	if (take(b, 16) != 0)
		return false;
	m->groups = take(b, 1) ? take(b, 4) + 1 : 1;
	m->pairs = take(b, 1) ? take(b, 8) + 1 : 0;
	for (unsigned i = 0; i < m->pairs; i++) {
		m->middle[i] = (uint8_t)take(b, wide);
		m->side[i] = (uint8_t)take(b, wide);
		if (m->middle[i] == m->side[i] || m->middle[i] >= v->channels || m->side[i] >= v->channels)
			return false;
	}
	if (take(b, 2) != 0)
		return false;
	for (unsigned c = 0; c < v->channels && m->groups > 1; c++) {
		m->group[c] = (uint8_t)take(b, 4);
		if (m->group[c] >= m->groups)
			return false;
	}
	for (unsigned i = 0; i < m->groups; i++) {
		take(b, 8);
		m->floors[i] = (uint8_t)take(b, 8);
		m->residues[i] = (uint8_t)take(b, 8);
		if (m->floors[i] >= v->floor_count || m->residues[i] >= v->residue_count)
			return false;
	}
	return !b->over;
}

static bool read_all(struct vorbis *v, struct bits *b)
{
	uint32_t room = VALUES_MAX;
	uint32_t entries = ENTRIES_MAX;

	v->book_count = take(b, 8) + 1;
	v->books = calloc(v->book_count, sizeof(*v->books));
	for (unsigned i = 0; i < v->book_count; i++) {
		if (!v->books || !read_book(&v->books[i], b, &room, &entries))
			return false;
	}
	for (unsigned i = take(b, 6) + 1; i > 0; i--) {
		if (take(b, 16) != 0)
			return false;
	}
	v->floor_count = take(b, 6) + 1;
	v->floors = calloc(v->floor_count, sizeof(*v->floors));
	for (unsigned i = 0; i < v->floor_count; i++) {
		if (!v->floors || !read_floor(&v->floors[i], b, v->book_count))
			return false;
	}
	v->residue_count = take(b, 6) + 1;
	v->residues = calloc(v->residue_count, sizeof(*v->residues));
	for (unsigned i = 0; i < v->residue_count; i++) {
		if (!v->residues || !read_residue(&v->residues[i], b, v->book_count))
			return false;
	}
	v->mapping_count = take(b, 6) + 1;
	v->mappings = calloc(v->mapping_count, sizeof(*v->mappings));
	for (unsigned i = 0; i < v->mapping_count; i++) {
		if (!v->mappings || !read_mapping(v, &v->mappings[i], b))
			return false;
	}
	v->mode_count = take(b, 6) + 1;
	for (unsigned i = 0; i < v->mode_count; i++) {
		v->modes[i].wide = take(b, 1);
		if (take(b, 32) != 0)
			return false;
		v->modes[i].mapping = take(b, 8);
		if (v->modes[i].mapping >= v->mapping_count)
			return false;
	}
	return take(b, 1);
}

bool vorbis_begin(struct vorbis *v, const uint8_t *data, size_t len)
{
	if (len < 30 || memcmp(data, "\x01vorbis\0\0\0", 11) != 0 || !(data[29] & 1))
		return false;
	v->channels = data[11];
	v->rate = get_le32(data + 12);
	if (v->channels < 1 || v->channels > VORBIS_CHANNELS || !v->rate || (data[28] & 15) < 6 || data[28] >> 4 > 13 || (data[28] & 15) > data[28] >> 4)
		return false;
	v->sizes[0] = 1u << (data[28] & 15) >> 1;
	v->sizes[1] = 1u << (data[28] >> 4) >> 1;
	return true;
}

bool vorbis_setup(struct vorbis *v, const uint8_t *data, size_t len)
{
	struct bits b = { .data = data + 7, .len = len < 7 ? 0 : 8 * (len - 7) };

	if (len < 7 || memcmp(data, "\x05vorbis", 7) != 0 || !read_all(v, &b))
		return false;
	for (unsigned k = 0; k < 2; k++) {
		unmix_begin(&v->unmix[k], v->sizes[k], 1.0);
		for (unsigned i = 0; i < v->sizes[k]; i++) {
			const double s = sin(PI / 2 * ((i + 0.5) / v->sizes[k]));

			v->windows[k][i] = (float)sin(PI / 2 * (s * s));
		}
	}
	v->mixed = malloc((size_t)v->sizes[1] * v->channels * sizeof(float));
	// (A part has one number or more.)
	v->classes = malloc((size_t)v->sizes[1] * v->channels);
	v->before = -1;
	return v->mixed && v->classes;
}

//
// Sound
//

static int mode_of(const struct vorbis *v, struct bits *b)
{
	unsigned mode;

	if (take(b, 1) || b->over)
		return -1;
	mode = take(b, width(v->mode_count - 1));
	return b->over || mode >= v->mode_count ? -1 : (int)mode;
}

unsigned vorbis_length(const struct vorbis *v, const uint8_t *data, size_t len, int *before)
{
	struct bits b = { .data = data, .len = 8 * len };
	const int mode = mode_of(v, &b);
	unsigned n = 0;

	if (mode < 0)
		return 0;
	if (*before >= 0)
		n = (v->sizes[*before] + v->sizes[v->modes[mode].wide]) / 2;
	*before = v->modes[mode].wide;
	return n;
}

static void apart(float *middle, float *side, unsigned n)
{
	for (unsigned i = 0; i < n; i++) {
		const float m = middle[i];
		const float a = side[i];

		if (a > 0) {
			side[i] = m > 0 ? m - a : m + a;
		} else {
			side[i] = m;
			middle[i] = m > 0 ? m + a : m - a;
		}
	}
}

static void lap(float *out, const float *before, const float *now, const float *window, unsigned n)
{
	for (unsigned i = 0; i < n; i++)
		out[i] = before[i] * window[n - 1 - i] + now[i] * window[i];
}

static void sound_of(struct vorbis *v, unsigned c, bool wide)
{
	const unsigned n = v->sizes[wide];
	const unsigned brief = v->sizes[0];
	const unsigned start = (v->sizes[1] - brief) / 2;
	float *const out = v->out[c];
	float *const rest = v->rest[c];
	float sound[2 * VORBIS_BLOCK_MAX];
	unsigned count = n;

	unmix_do(&v->unmix[wide], v->floor[c], sound);
	if (v->before == wide) {
		lap(out, rest, sound, v->windows[wide], n);
	} else if (v->before == 1) {
		memcpy(out, rest, start * sizeof(*out));
		lap(out + start, rest + start, sound, v->windows[0], brief);
		count = start + brief;
	} else if (v->before == 0) {
		lap(out, rest, sound + start, v->windows[0], brief);
		memcpy(out + brief, sound + start + brief, start * sizeof(*out));
		count = start + brief;
	}
	for (unsigned i = 0; i < count && v->before >= 0; i++)
		out[i] = out[i] < -1 ? -1 : out[i] > 1 ? 1 : out[i];
	memcpy(rest, sound + n, n * sizeof(*rest));
}

static bool read_block(struct vorbis *v, struct bits *b, const struct vorbis_mapping *m, unsigned n)
{
	bool has_floor[VORBIS_CHANNELS];
	bool used[VORBIS_CHANNELS];

	for (unsigned c = 0; c < v->channels; c++) {
		has_floor[c] = take_floor(v, &v->floors[m->floors[m->group[c]]], b, n, v->floor[c]);
		used[c] = has_floor[c];
	}
	for (unsigned i = 0; i < m->pairs; i++)
		used[m->middle[i]] = used[m->side[i]] = used[m->middle[i]] || used[m->side[i]];
	for (unsigned g = 0; g < m->groups; g++) {
		bool mine[VORBIS_CHANNELS];

		for (unsigned c = 0; c < v->channels; c++)
			mine[c] = m->group[c] == g;
		if (!take_residue(v, &v->residues[m->residues[g]], b, n, mine, used))
			return false;
	}
	for (unsigned i = 0; i < m->pairs; i++)
		apart(v->residue[m->middle[i]], v->residue[m->side[i]], n);
	for (unsigned c = 0; c < v->channels; c++) {
		for (unsigned i = 0; i < n; i++)
			v->floor[c][i] = has_floor[c] ? v->floor[c][i] * v->residue[c][i] : 0;
	}
	return true;
}

bool vorbis_decode(struct vorbis *v, const uint8_t *data, size_t len)
{
	struct bits b = { .data = data, .len = 8 * len };
	const int mode = mode_of(v, &b);
	bool wide;
	bool right;

	if (mode < 0)
		return false;
	wide = v->modes[mode].wide;
	// (What the blocks before and after it are is known from these blocks.)
	if (wide)
		take(&b, 2);
	right = !b.over && read_block(v, &b, &v->mappings[v->modes[mode].mapping], v->sizes[wide]);
	for (unsigned c = 0; c < v->channels; c++) {
		if (right)
			sound_of(v, c, wide);
		else
			memset(v->rest[c], 0, sizeof(v->rest[c]));
	}
	v->before = wide;
	return right;
}

void vorbis_free(struct vorbis *v)
{
	for (unsigned i = 0; v->books && i < v->book_count; i++) {
		free(v->books[i].codes);
		free(v->books[i].values);
	}
	free(v->books);
	free(v->floors);
	free(v->residues);
	free(v->mappings);
	free(v->mixed);
	free(v->classes);
}
