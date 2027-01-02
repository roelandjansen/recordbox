#include "picture.h"

#include <limits.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "stb_image_ours.h"

#define MOST_BYTES ((size_t)1 << 30)	// of a file, or of the pixels

void picture_free(struct picture *p)
{
	buf_free(&p->pixels);
	*p = (struct picture){ 0 };
}

static bool make(struct picture *p, uint32_t width, uint32_t height)
{
	*p = (struct picture){ .width = width, .height = height };
	if (!width || !height || (uint64_t)width * height > MOST_BYTES / 4)
		buf_free(&p->pixels);
	else
		buf_add_zeros(&p->pixels, (size_t)width * height * 4);
	if (p->pixels.len)
		return true;
	picture_free(p);
	return false;
}

//
// Reading
//

bool picture_read(const uint8_t *data, size_t len, struct picture *p)
{
	int width;
	int height;
	int channels;
	stbi_uc *pixels;

	*p = (struct picture){ 0 };
	// (First what it says it is: it can ask for a lot of memory.)
	if (len > INT_MAX || !stbi_info_from_memory(data, (int)len, &width, &height, &channels) || width <= 0 || height <= 0 || (uint64_t)width * (uint64_t)height > MOST_BYTES / 4)
		return false;
	pixels = stbi_load_from_memory(data, (int)len, &width, &height, &channels, 4);
	if (!pixels)
		return false;
	if (make(p, (uint32_t)width, (uint32_t)height))
		memcpy(p->pixels.data, pixels, p->pixels.len);
	stbi_image_free(pixels);
	return p->pixels.len > 0;
}

bool picture_read_file(const char *path, struct picture *p)
{
	FILE *const f = fopen(path, "rb");
	struct buf b = { 0 };
	bool good = false;

	*p = (struct picture){ 0 };
	if (!f)
		return false;
	while (b.len <= MOST_BYTES && buf_reserve(&b, 65536)) {
		const size_t n = fread(b.data + b.len, 1, 65536, f);

		b.len += n;
		if (!n)
			break;
	}
	if (!ferror(f) && !b.failed && b.len <= MOST_BYTES)
		good = picture_read(b.data, b.len, p);
	fclose(f);
	buf_free(&b);
	return good;
}

//
// Other sizes
//

// How much the numbers from `first` on count for one new number
struct share {
	size_t first;
	size_t count;
	float *part;
};

static void shares_free(struct share *s, size_t n)
{
	for (size_t i = 0; s && i < n; i++)
		free(s[i].part);
	free(s);
}

static size_t within(double v, size_t least, size_t most)
{
	return v <= (double)least ? least : v >= (double)most ? most : (size_t)v;
}

// A new number comes from the old ones around its place, less so when they are further away.
static struct share *shares(size_t from, size_t to)
{
	struct share *const s = calloc(to, sizeof(*s));
	const double ratio = (double)from / (double)to;
	const double reach = ratio < 1 ? 1 : ratio;

	for (size_t i = 0; s && i < to; i++) {
		const double at = ((double)i + 0.5) * ratio;
		const size_t first = within(floor(at - reach), 0, from - 1);
		const size_t end = within(ceil(at + reach), first + 1, from);
		double sum = 0;

		s[i] = (struct share){ first, end - first, calloc(end - first, sizeof(float)) };
		if (!s[i].part) {
			shares_free(s, to);
			return NULL;
		}
		for (size_t k = first; k < end; k++)
			sum += fmax(1 - fabs((double)k - (at - 0.5)) / reach, 0);
		for (size_t k = first; k < end; k++)
			s[i].part[k - first] = (float)(fmax(1 - fabs((double)k - (at - 0.5)) / reach, 0) / sum);
	}
	return s;
}

static uint8_t byte(float v)
{
	return v <= 0 ? 0 : v >= 255 ? 255 : (uint8_t)(v + 0.5f);
}

// Any size, for only a part of it: from column `left` and row `top` of the new size on
static bool stretch(const struct picture *from, size_t whole_width, size_t whole_height, size_t left, size_t top, struct picture *to)
{
	struct share *const across = shares(from->width, whole_width);
	struct share *const down = shares(from->height, whole_height);
	const size_t line = (size_t)from->width * 4;
	float *const row = malloc(line * sizeof(*row));
	const bool good = across && down && row;

	for (size_t y = 0; good && y < to->height; y++) {
		const struct share *const d = &down[top + y];
		uint8_t *out = to->pixels.data + y * to->width * 4;

		memset(row, 0, line * sizeof(*row));
		for (size_t k = 0; k < d->count; k++) {
			const uint8_t *const in = from->pixels.data + (d->first + k) * line;

			for (size_t i = 0; i < line; i++)
				row[i] += (float)in[i] * d->part[k];
		}
		for (size_t x = 0; x < to->width; x++) {
			const struct share *const a = &across[left + x];
			float sum[4] = { 0 };

			for (size_t k = 0; k < a->count; k++) {
				for (size_t c = 0; c < 4; c++)
					sum[c] += row[(a->first + k) * 4 + c] * a->part[k];
			}
			for (size_t c = 0; c < 4; c++)
				*out++ = byte(sum[c]);
		}
	}
	shares_free(across, whole_width);
	shares_free(down, whole_height);
	free(row);
	return good;
}

// Smaller: each new pixel is the average of the old ones that fall in it.
static void shrink(const struct picture *from, struct picture *to)
{
	const float wide = (float)from->width / (float)to->width;
	const float high = (float)from->height / (float)to->height;
	uint8_t *out = to->pixels.data;

	for (uint32_t y = 0; y < to->height; y++) {
		const float upper = (float)y * high;
		const size_t top = within((double)ceilf(upper), 0, from->height - 1);
		const size_t bottom = within((double)ceilf(upper + high), top + 1, from->height);

		for (uint32_t x = 0; x < to->width; x++) {
			const float start = (float)x * wide;
			const size_t left = within((double)ceilf(start), 0, from->width - 1);
			const size_t right = within((double)ceilf(start + wide), left + 1, from->width);
			const uint64_t count = (right - left) * (bottom - top);
			uint64_t sum[4] = { 0 };

			for (size_t v = top; v < bottom; v++) {
				const uint8_t *const in = from->pixels.data + v * from->width * 4;

				for (size_t i = left * 4; i < right * 4; i++)
					sum[i % 4] += in[i];
			}
			for (size_t c = 0; c < 4; c++)
				*out++ = (uint8_t)((sum[c] + count / 2) / count);
		}
	}
}

// The size with the shape of `from` of which one side is as asked for, and the other not larger, or with `cover` not smaller
static void shaped(const struct picture *from, uint32_t width, uint32_t height, bool cover, double size[2])
{
	const double a = (double)width / from->width;
	const double b = (double)height / from->height;
	const double scale = (a > b) == cover ? a : b;

	size[0] = fmax(round(from->width * scale), 1);
	size[1] = fmax(round(from->height * scale), 1);
}

bool picture_fit(const struct picture *from, uint32_t width, uint32_t height, struct picture *to)
{
	double size[2];

	*to = (struct picture){ 0 };
	if (!from->pixels.len || !width || !height)
		return false;
	shaped(from, width, height, false, size);
	if (!make(to, (uint32_t)size[0], (uint32_t)size[1]))
		return false;
	if (to->width <= from->width && to->height <= from->height) {
		shrink(from, to);
	} else if (!stretch(from, to->width, to->height, 0, 0, to)) {
		picture_free(to);
	}
	return to->pixels.len > 0;
}

bool picture_fill(const struct picture *from, uint32_t width, uint32_t height, struct picture *to)
{
	double size[2];

	*to = (struct picture){ 0 };
	if (!from->pixels.len || !width || !height)
		return false;
	shaped(from, width, height, true, size);
	// (A picture of one pixel high and very wide)
	if (size[0] * size[1] > (double)(MOST_BYTES / 4) || !make(to, width, height))
		return false;
	if (!stretch(from, (size_t)size[0], (size_t)size[1], ((size_t)size[0] - width) / 2, ((size_t)size[1] - height) / 2, to))
		picture_free(to);
	return to->pixels.len > 0;
}

//
// Writing JPEG: each pixel has its own colour (no "subsampling"), with the tables that the standard gives as examples
//

static const uint8_t zigzag[64] = {
	0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
	35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
};

// How coarse, for brightness and for colour
static const uint8_t coarse[2][64] = {
	{
		16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62,
		18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
	},
	{
		17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99, 99, 99, 99,
		99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
	},
};

// The codes: how many there are of each length, and what they stand for
struct codes {
	uint8_t lengths[16];
	uint8_t count;
	uint8_t values[162];
};

static const struct codes tables[4] = {
	// The first number of a block, for brightness and for colour
	{ { 0, 1, 5, 1, 1, 1, 1, 1, 1 }, 12, { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11 } },
	{ { 0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1 }, 12, { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11 } },
	// The other ones
	{ { 0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d }, 162, {
		0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08,
		0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28,
		0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59,
		0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
		0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6,
		0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2,
		0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
	} },
	{ { 0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77 }, 162, {
		0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91,
		0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26,
		0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58,
		0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87,
		0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4,
		0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda,
		0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
	} },
};

struct code {
	uint16_t bits;
	uint8_t length;
};

struct jpeg {
	struct buf *out;
	uint32_t bits;
	int bit_count;
	struct code codes[4][256];
	uint8_t steps[2][64];
	float waves[8][8];		// of each frequency, at each place
};

static void add_u16(struct buf *out, size_t v)
{
	buf_add_u8(out, (uint8_t)(v >> 8));
	buf_add_u8(out, (uint8_t)v);
}

static void part(struct buf *out, uint8_t kind, size_t len)
{
	buf_add_u8(out, 0xff);
	buf_add_u8(out, kind);
	add_u16(out, len + 2);
}

static void prepare(struct jpeg *j, int quality)
{
	const int scale = quality < 50 ? 5000 / quality : 200 - quality * 2;

	for (int t = 0; t < 4; t++) {
		uint16_t bits = 0;
		size_t at = 0;

		for (uint8_t length = 1; length <= 16; length++, bits = (uint16_t)(bits << 1)) {
			for (int n = 0; n < tables[t].lengths[length - 1]; n++)
				j->codes[t][tables[t].values[at++]] = (struct code){ bits++, length };
		}
	}
	for (int t = 0; t < 2; t++) {
		for (int i = 0; i < 64; i++) {
			const int v = (coarse[t][i] * scale + 50) / 100;

			j->steps[t][i] = (uint8_t)(v < 1 ? 1 : v > 255 ? 255 : v);
		}
	}
	for (int f = 0; f < 8; f++) {
		for (int x = 0; x < 8; x++)
			j->waves[f][x] = (float)((f ? 0.5 : sqrt(0.125)) * cos((2 * x + 1) * f * acos(-1) / 16));
	}
}

static void add_head(const struct jpeg *j, const struct picture *p)
{
	static const uint8_t jfif[] = { 'J', 'F', 'I', 'F', 0, 1, 2, 0, 0, 1, 0, 1, 0, 0 };
	struct buf *const out = j->out;

	buf_add(out, "\xff\xd8", 2);
	part(out, 0xe0, sizeof(jfif));
	buf_add(out, jfif, sizeof(jfif));
	part(out, 0xc0, 15);
	buf_add_u8(out, 8);
	add_u16(out, p->height);
	add_u16(out, p->width);
	buf_add(out, "\3\1\x11\0\2\x11\1\3\x11\1", 10);
	for (uint8_t t = 0; t < 2; t++) {
		part(out, 0xdb, 65);
		buf_add_u8(out, t);
		for (int i = 0; i < 64; i++)
			buf_add_u8(out, j->steps[t][zigzag[i]]);
	}
	for (int t = 0; t < 4; t++) {
		part(out, 0xc4, 17 + (size_t)tables[t].count);
		buf_add_u8(out, (uint8_t)((t / 2) << 4 | t % 2));
		buf_add(out, tables[t].lengths, 16);
		buf_add(out, tables[t].values, tables[t].count);
	}
	part(out, 0xda, 10);
	buf_add(out, "\3\1\0\2\x11\3\x11\0\x3f\0", 10);
}

static void add_bits(struct jpeg *j, uint32_t bits, int count)
{
	j->bits = j->bits << count | bits;
	j->bit_count += count;
	while (j->bit_count >= 8) {
		const uint8_t v = (uint8_t)(j->bits >> (j->bit_count - 8));

		buf_add_u8(j->out, v);
		if (v == 0xff)
			buf_add_u8(j->out, 0);
		j->bit_count -= 8;
	}
}

// A number, after the code for `zeros` of them and how long it is. A negative one is written one less.
static void add_number(struct jpeg *j, int table, int zeros, int v)
{
	const unsigned int size = (unsigned int)(v < 0 ? -v : v);
	struct code c;
	int length = 0;

	while (size >> length)
		length++;
	c = j->codes[table][zeros << 4 | length];
	add_bits(j, c.bits, c.length);
	if (length)
		add_bits(j, (uint32_t)(v < 0 ? v - 1 : v) & ((1u << length) - 1), length);
}

static int within_size(float v, int most)
{
	const int n = (int)lroundf(v);

	return n < -most ? -most : n > most ? most : n;
}

static void add_block(struct jpeg *j, const float in[64], bool color, int *before)
{
	float half[64];
	int found[64];
	int zeros = 0;

	for (int y = 0; y < 8; y++) {
		for (int f = 0; f < 8; f++) {
			float sum = 0;

			for (int x = 0; x < 8; x++)
				sum += in[y * 8 + x] * j->waves[f][x];
			half[y * 8 + f] = sum;
		}
	}
	for (int i = 0; i < 64; i++) {
		float sum = 0;

		for (int y = 0; y < 8; y++)
			sum += half[y * 8 + i % 8] * j->waves[i / 8][y];
		found[i] = within_size(sum / (float)j->steps[color][i], i ? 1023 : 1024);
	}
	add_number(j, color, 0, found[0] - *before);
	*before = found[0];
	for (int i = 1; i < 64; i++) {
		const int v = found[zigzag[i]];

		if (!v) {
			zeros++;
			continue;
		}
		for (; zeros > 15; zeros -= 16)
			add_bits(j, j->codes[2 + color][0xf0].bits, j->codes[2 + color][0xf0].length);
		add_number(j, 2 + color, zeros, v);
		zeros = 0;
	}
	if (zeros)
		add_bits(j, j->codes[2 + color][0].bits, j->codes[2 + color][0].length);
}

bool picture_write_jpeg(const struct picture *p, int quality, struct buf *out)
{
	struct jpeg *const j = calloc(1, sizeof(*j));
	int before[3] = { 0 };

	if (!j || !p->pixels.len || p->width > 65535 || p->height > 65535 || quality < 1 || quality > 100) {
		free(j);
		return false;
	}
	j->out = out;
	prepare(j, quality);
	add_head(j, p);
	for (size_t top = 0; top < p->height; top += 8) {
		for (size_t left = 0; left < p->width; left += 8) {
			float blocks[3][64];

			for (size_t i = 0; i < 64; i++) {
				// (At the edges the last pixel goes on.)
				const size_t x = left + i % 8 < p->width ? left + i % 8 : p->width - 1;
				const size_t y = top + i / 8 < p->height ? top + i / 8 : p->height - 1;
				const uint8_t *const c = p->pixels.data + (y * p->width + x) * 4;
				const float r = c[0];
				const float g = c[1];
				const float b = c[2];

				blocks[0][i] = 0.299f * r + 0.587f * g + 0.114f * b - 128;
				blocks[1][i] = -0.168736f * r - 0.331264f * g + 0.5f * b;
				blocks[2][i] = 0.5f * r - 0.418688f * g - 0.081312f * b;
			}
			for (int c = 0; c < 3; c++)
				add_block(j, blocks[c], c > 0, &before[c]);
		}
	}
	add_bits(j, 0x7f, 7);
	buf_add(out, "\xff\xd9", 2);
	free(j);
	return !out->failed;
}

//
// Writing PNG
//

static void add_u32(struct buf *out, uint32_t v)
{
	add_u16(out, v >> 16);
	add_u16(out, v & 0xffff);
}

static uint32_t check_sum(const uint8_t *data, size_t len)
{
	uint32_t table[256];
	uint32_t sum = UINT32_MAX;

	for (uint32_t i = 0; i < 256; i++) {
		table[i] = i;
		for (int k = 0; k < 8; k++)
			table[i] = table[i] & 1 ? 0xedb88320 ^ table[i] >> 1 : table[i] >> 1;
	}
	for (size_t i = 0; i < len; i++)
		sum = table[(sum ^ data[i]) & 0xff] ^ sum >> 8;
	return ~sum;
}

static size_t begin_chunk(struct buf *out, const char *kind)
{
	add_u32(out, 0);
	buf_add(out, kind, 4);
	return out->len;
}

static void end_chunk(struct buf *out, size_t start)
{
	const size_t len = out->len - start;

	if (out->failed)
		return;
	for (int i = 0; i < 4; i++)
		out->data[start - 8 + (size_t)i] = (uint8_t)(len >> (24 - 8 * i));
	add_u32(out, check_sum(out->data + start - 4, len + 4));
}

bool picture_write_png(const struct picture *p, struct buf *out)
{
	const size_t line = (size_t)p->width * 4;
	struct buf rows = { 0 };
	uint32_t a = 1;
	uint32_t b = 0;
	size_t chunk;

	if (!p->pixels.len)
		return false;
	for (size_t y = 0; y < p->height; y++) {
		buf_add_u8(&rows, 0);
		buf_add(&rows, p->pixels.data + y * line, line);
	}
	buf_add(out, "\x89PNG\r\n\x1a\n", 8);
	chunk = begin_chunk(out, "IHDR");
	add_u32(out, p->width);
	add_u32(out, p->height);
	buf_add(out, "\10\6\0\0\0", 5);
	end_chunk(out, chunk);
	chunk = begin_chunk(out, "IDAT");
	buf_add(out, "\x78\1", 2);
	for (size_t at = 0; at < rows.len;) {
		const size_t n = rows.len - at < 65535 ? rows.len - at : 65535;

		buf_add_u8(out, at + n == rows.len);
		buf_add_u8(out, (uint8_t)n);
		buf_add_u8(out, (uint8_t)(n >> 8));
		buf_add_u8(out, (uint8_t)~n);
		buf_add_u8(out, (uint8_t)(~n >> 8));
		buf_add(out, rows.data + at, n);
		at += n;
	}
	for (size_t i = 0; i < rows.len; i++) {
		a = (a + rows.data[i]) % 65521;
		b = (b + a) % 65521;
	}
	add_u32(out, b << 16 | a);
	end_chunk(out, chunk);
	end_chunk(out, begin_chunk(out, "IEND"));
	if (rows.failed)
		out->failed = true;
	buf_free(&rows);
	return !out->failed;
}
