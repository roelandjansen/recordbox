#include "font.h"

#include <math.h>
#include <stdlib.h>

#include "../third_party/stb_truetype.h"

struct font {
	stbtt_fontinfo info;
	float em;
	float ascent;
	float descent;
	float line_gap;
};

static uint32_t read_u16(const uint8_t *p)
{
	return (uint32_t)(p[0] << 8 | p[1]);
}

static float read_i16(const uint8_t *p)
{
	return (float)(int16_t)read_u16(p);
}

// Where a table of the font starts. NULL: there is none.
static const uint8_t *table(const struct font *f, const char *name)
{
	const uint8_t *start = f->info.data + f->info.fontstart;
	const uint32_t count = read_u16(start + 4);

	for (uint32_t i = 0; i < count; i++) {
		const uint8_t *entry = start + 12 + 16 * i;

		if (entry[0] == name[0] && entry[1] == name[1] && entry[2] == name[2] && entry[3] == name[3])
			return f->info.data + (read_u16(entry + 8) << 16 | read_u16(entry + 10));
	}
	return NULL;
}

// A font has these sizes up to three times, and not all of them are always filled in.
static void read_sizes(struct font *f)
{
	const uint8_t *hhea = table(f, "hhea");
	const uint8_t *os2 = table(f, "OS/2");
	const bool typographic = os2 && read_u16(os2) >= 4 && read_u16(os2 + 62) & 1 << 7;

	f->ascent = read_i16(hhea + 4);
	f->descent = read_i16(hhea + 6);
	f->line_gap = read_i16(hhea + 8);
	if (!os2)
		return;
	if (typographic || f->ascent == 0 || f->descent == 0)
		f->line_gap = read_i16(os2 + 72);
	if (typographic || f->ascent == 0)
		f->ascent = read_i16(os2 + 68);
	if (typographic || f->descent == 0)
		f->descent = read_i16(os2 + 70);
	if (f->ascent == 0)
		f->ascent = (float)read_u16(os2 + 74);
	if (f->descent == 0)
		f->descent = -(float)read_u16(os2 + 76);
}

struct font *font_open(const uint8_t *data, int index)
{
	const int start = stbtt_GetFontOffsetForIndex(data, index);
	struct font *f = calloc(1, sizeof(*f));

	if (!f || start < 0 || !stbtt_InitFont(&f->info, data, start)) {
		free(f);
		return NULL;
	}
	// Only the table "kern", as egui: the looks of the app were made with that.
	f->info.gpos = 0;
	f->em = (float)read_u16(data + f->info.head + 18);
	read_sizes(f);
	if (f->em <= 0 || f->ascent - f->descent <= 0) {
		free(f);
		return NULL;
	}
	return f;
}

void font_close(struct font *f)
{
	free(f);
}

float font_em(const struct font *f)
{
	return f->em;
}

float font_ascent(const struct font *f)
{
	return f->ascent;
}

float font_descent(const struct font *f)
{
	return f->descent;
}

float font_line_gap(const struct font *f)
{
	return f->line_gap;
}

float font_height(const struct font *f)
{
	return f->ascent - f->descent;
}

int font_glyph(const struct font *f, uint32_t letter)
{
	return letter > 0x10ffff ? 0 : stbtt_FindGlyphIndex(&f->info, (int)letter);
}

float font_advance(const struct font *f, int glyph)
{
	int advance = 0;

	stbtt_GetGlyphHMetrics(&f->info, glyph, &advance, NULL);
	return (float)advance;
}

float font_kerning(const struct font *f, int before, int glyph)
{
	return (float)stbtt_GetGlyphKernAdvance(&f->info, before, glyph);
}

//
// Drawing. Every line of the outline adds, in each row of pixels that it passes, how much of the row is to the right of it.
// Lines that go up take away what lines that go down add, which leaves what is inside.
//

struct canvas {
	float *cover;			// how much each pixel differs from the one to its left
	int width;
	int height;
};

struct spot {
	float x;
	float y;
};

// Only within one row of pixels.
static void row_line(const struct canvas *c, float *row, float x0, float x1, float dy)
{
	const float left = fminf(x0, x1);
	const float right = fmaxf(x0, x1);
	int x = (int)floorf(left);

	do {
		const float from = fmaxf(left, (float)x);
		const float to = fminf(right, (float)x + 1);
		const float part = right > left ? dy * (to - from) / (right - left) : dy;
		const float middle = 0.5f * (from + to) - (float)x;

		// Rounding can put a point a hair outside of the box.
		if (x < 0) {
			row[0] += part;
		} else if (x < c->width) {
			row[x] += part * (1 - middle);
			if (x + 1 < c->width)
				row[x + 1] += part * middle;
		}
		x++;
	} while ((float)x < right);
}

static void line(const struct canvas *c, struct spot a, struct spot b)
{
	const float sign = a.y < b.y ? 1 : -1;
	const struct spot top = a.y < b.y ? a : b;
	const struct spot bottom = a.y < b.y ? b : a;

	if (top.y == bottom.y)
		return;

	const float slope = (bottom.x - top.x) / (bottom.y - top.y);
	const int last = (int)fminf(ceilf(bottom.y), (float)c->height);

	for (int y = (int)fmaxf(floorf(top.y), 0); y < last; y++) {
		const float from = fmaxf(top.y, (float)y);
		const float to = fminf(bottom.y, (float)y + 1);

		if (to > from)
			row_line(c, c->cover + (size_t)y * (size_t)c->width, top.x + slope * (from - top.y), top.x + slope * (to - top.y),
				sign * (to - from));
	}
}

static struct spot between(struct spot a, struct spot b, float t)
{
	return (struct spot){ a.x + t * (b.x - a.x), a.y + t * (b.y - a.y) };
}

static void curve(const struct canvas *c, struct spot a, struct spot control, struct spot b)
{
	const float dx = a.x - 2 * control.x + b.x;
	const float dy = a.y - 2 * control.y + b.y;
	const float bend = dx * dx + dy * dy;
	const int parts = bend < 0.333f ? 1 : 1 + (int)floorf(sqrtf(sqrtf(3 * bend)));
	struct spot from = a;

	for (int i = 1; i <= parts; i++) {
		const float t = (float)i / (float)parts;
		const struct spot to = i == parts ? b : between(between(a, control, t), between(control, b, t), t);

		line(c, from, to);
		from = to;
	}
}

static float distance(struct spot a, struct spot b)
{
	return hypotf(b.x - a.x, b.y - a.y);
}

// With two control points, halved until the parts are nearly straight.
static void curve2(const struct canvas *c, struct spot a, struct spot p, struct spot q, struct spot b, int depth)
{
	const float along = distance(a, p) + distance(p, q) + distance(q, b);
	const float across = distance(a, b);

	if (depth >= 16 || along * along - across * across <= 0.35f * 0.35f) {
		line(c, a, b);
		return;
	}

	const struct spot ap = between(a, p, 0.5f);
	const struct spot pq = between(p, q, 0.5f);
	const struct spot qb = between(q, b, 0.5f);
	const struct spot left = between(ap, pq, 0.5f);
	const struct spot right = between(pq, qb, 0.5f);
	const struct spot middle = between(left, right, 0.5f);

	curve2(c, a, ap, left, middle, depth + 1);
	curve2(c, middle, right, qb, b, depth + 1);
}

struct font_box font_glyph_box(const struct font *f, int glyph, float scale)
{
	stbtt_vertex *v = NULL;
	const int n = stbtt_GetGlyphShape(&f->info, glyph, &v);
	int x0 = INT16_MAX;
	int y0 = INT16_MAX;
	int x1 = INT16_MIN;
	int y1 = INT16_MIN;

	for (int i = 0; i < n; i++) {
		const int points[3][2] = { { v[i].x, v[i].y }, { v[i].cx, v[i].cy }, { v[i].cx1, v[i].cy1 } };
		const int count = v[i].type == STBTT_vcubic ? 3 : v[i].type == STBTT_vcurve ? 2 : 1;

		for (int j = 0; j < count; j++) {
			x0 = points[j][0] < x0 ? points[j][0] : x0;
			y0 = points[j][1] < y0 ? points[j][1] : y0;
			x1 = points[j][0] > x1 ? points[j][0] : x1;
			y1 = points[j][1] > y1 ? points[j][1] : y1;
		}
	}
	stbtt_FreeShape(&f->info, v);
	if (x0 >= x1 || y0 >= y1)
		return (struct font_box){ 0 };

	const int left = (int)floorf((float)x0 * scale);
	const int top = (int)floorf((float)y1 * -scale);

	return (struct font_box){ left, top, (int)ceilf((float)x1 * scale) - left, (int)ceilf((float)y0 * -scale) - top };
}

// Font files leave out a point that lies half-way between the control points of two curves. stb_truetype puts it back, but
// rounds it down to a whole unit; this gives the half that got lost.
static struct spot lost_half(const stbtt_vertex *v, int i, int n)
{
	struct spot half = { 0, 0 };

	if (i + 1 < n && v[i].type == STBTT_vcurve && v[i + 1].type == STBTT_vcurve) {
		const int x = v[i].cx + v[i + 1].cx;
		const int y = v[i].cy + v[i + 1].cy;

		if (x >> 1 == v[i].x && y >> 1 == v[i].y)
			half = (struct spot){ 0.5f * (float)(x & 1), 0.5f * (float)(y & 1) };
	}
	return half;
}

bool font_draw_glyph(const struct font *f, int glyph, float scale, struct font_box box, float *cover)
{
	const struct canvas c = { cover, box.width, box.height };
	const size_t size = (size_t)box.width * (size_t)box.height;
	stbtt_vertex *v = NULL;
	const int n = stbtt_GetGlyphShape(&f->info, glyph, &v);
	struct spot from = { 0, 0 };

	for (size_t i = 0; i < size; i++)
		cover[i] = 0;
	for (int i = 0; i < n; i++) {
#define SPOT(px, py) ((struct spot){ (float)(px) * scale - (float)box.x, (float)(py) * -scale - (float)box.y })
		const struct spot half = lost_half(v, i, n);
		const struct spot to = SPOT((float)v[i].x + half.x, (float)v[i].y + half.y);

		if (v[i].type == STBTT_vline)
			line(&c, from, to);
		else if (v[i].type == STBTT_vcurve)
			curve(&c, from, SPOT(v[i].cx, v[i].cy), to);
		else if (v[i].type == STBTT_vcubic)
			curve2(&c, from, SPOT(v[i].cx, v[i].cy), SPOT(v[i].cx1, v[i].cy1), to, 0);
		from = to;
#undef SPOT
	}
	stbtt_FreeShape(&f->info, v);
	for (int y = 0; y < box.height; y++) {
		float *row = cover + (size_t)y * (size_t)box.width;
		float sum = 0;

		for (int x = 0; x < box.width; x++) {
			sum += row[x];
			row[x] = fminf(fabsf(sum), 1);
		}
	}
	return n > 0;
}
