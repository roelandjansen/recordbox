#include "logo.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "../third_party/stb_truetype.h"

#include "logo_outline.h"

// What shows of the drawing, and where the sign is in it. The sign is drawn on 1024 x 1024.
#define LEFT 19.0f
#define TOP 278.0f
#define WIDTH 616.0f
#define HEIGHT 83.0f
#define SIGN_X 21.0f
#define SIGN_Y 283.8f
#define SIGN (75.0f / 1024.0f)

#define MAX_POINTS 256
// stb_truetype has whole numbers of 16 bits.
#define FINE_WORD 32.0f
#define FINE_SIGN 16.0f

// The two halves of a record, one beside the other, and its label.
static const char *const HALVES[] = {
	"M208 498C208 352.2 326.2 234 472 234C617.8 234 736 352.2 736 498Z",
	"M288 526C288 671.8 406.2 790 552 790C697.8 790 816 671.8 816 526Z",
};
static const char *const LABELS[] = {
	"M384 498C384 449.4 423.4 410 472 410C520.6 410 560 449.4 560 498Z",
	"M464 526C464 574.6 503.4 614 552 614C600.6 614 640 574.6 640 526Z",
};

struct canvas {
	uint8_t *rgba;
	uint8_t *mask;			// one shape
	float *soft;			// a number for each pixel, for what is between two steps
	int width;
	int height;
	float x;			// pixels for each unit of the logo
	float y;
};

struct outline {
	stbtt_vertex points[MAX_POINTS];
	int count;
	bool full;
	float fine;
};

// From units to pixels.
struct place {
	float x;
	float y;
	float scale_x;
	float scale_y;
};

// A colour in a line from one point to another, both in pixels.
struct shade {
	float x0;
	float y0;
	float x1;
	float y1;
	float stop[4];			// from 0 to 1, rising
	float color[4][4];		// red, green, blue and alpha, from 0 to 1, not premultiplied
	int stops;
};

//
// Outlines
//

static void add(struct outline *o, uint8_t type, const float *at, const float *a, const float *b)
{
	const float k = o->fine;

	if (o->count == MAX_POINTS) {
		o->full = true;
		return;
	}
	o->points[o->count++] = (stbtt_vertex){
		.x = (stbtt_vertex_type)lroundf(at[0] * k), .y = (stbtt_vertex_type)lroundf(at[1] * k),
		.cx = (stbtt_vertex_type)lroundf(a[0] * k), .cy = (stbtt_vertex_type)lroundf(a[1] * k),
		.cx1 = (stbtt_vertex_type)lroundf(b[0] * k), .cy1 = (stbtt_vertex_type)lroundf(b[1] * k), .type = type,
	};
}

// Adds the text of an outline in SVG, with the letters that ours have.
static void read_part(struct outline *o, const char *s)
{
	float at[2] = { 0, 0 }, start[2] = { 0, 0 };
	char letter = 0;

	while (*s) {
		float v[6] = { 0 };
		float from[2] = { 0, 0 };
		int need;

		if (*s == ' ') {
			s++;
			continue;
		}
		if ((*s >= 'A' && *s <= 'Z') || (*s >= 'a' && *s <= 'z'))
			letter = *s++;
		if (letter == 'z' || letter == 'Z') {
			memcpy(at, start, sizeof(at));
			continue;
		}
		need = letter == 'C' || letter == 'c' ? 6 : letter == 'M' || letter == 'L' ? 2 : 1;
		for (int i = 0; i < need; i++) {
			char *end;

			v[i] = strtof(s, &end);
			if (end == s)
				return;
			s = end;
		}
		if (letter >= 'a')
			memcpy(from, at, sizeof(from));
		switch (letter) {
		case 'M':
			memcpy(at, v, sizeof(at));
			memcpy(start, v, sizeof(start));
			add(o, STBTT_vmove, at, at, at);
			letter = 'L';
			break;
		case 'L':
			memcpy(at, v, sizeof(at));
			add(o, STBTT_vline, at, at, at);
			break;
		case 'H':
		case 'h':
			at[0] = from[0] + v[0];
			add(o, STBTT_vline, at, at, at);
			break;
		case 'V':
		case 'v':
			at[1] = from[1] + v[0];
			add(o, STBTT_vline, at, at, at);
			break;
		default:
			for (int i = 0; i < 6; i++)
				v[i] += from[i % 2];
			memcpy(at, v + 4, sizeof(at));
			add(o, STBTT_vcubic, at, v, v + 2);
		}
	}
}

#define READ(o, parts, fine) read_outline(o, parts, sizeof(parts) / sizeof(*(parts)), fine)

static void read_outline(struct outline *o, const char *const *parts, size_t count, float fine)
{
	o->count = 0;
	o->full = false;
	o->fine = fine;
	for (size_t i = 0; i < count; i++)
		read_part(o, parts[i]);
}

// How much of each pixel is in it.
static void mask_outline(struct canvas *c, struct outline *o, const struct place *p)
{
	stbtt__bitmap b = { c->width, c->height, c->width, c->mask };

	memset(c->mask, 0, (size_t)c->width * (size_t)c->height);
	stbtt_Rasterize(&b, 0.05f, o->points, o->count, p->scale_x / o->fine, p->scale_y / o->fine, p->x, p->y, 0, 0, 0, NULL);
}

//
// Colours
//

static void shade_at(const struct shade *s, float x, float y, float *out)
{
	const float dx = s->x1 - s->x0, dy = s->y1 - s->y0;
	const float t = fminf(fmaxf(((x - s->x0) * dx + (y - s->y0) * dy) / (dx * dx + dy * dy), 0), 1);
	int i = 0;

	while (i < s->stops - 2 && t > s->stop[i + 1])
		i++;

	const float k = fminf(fmaxf((t - s->stop[i]) / (s->stop[i + 1] - s->stop[i]), 0), 1);

	for (int n = 0; n < 4; n++)
		out[n] = s->color[i][n] + (s->color[i + 1][n] - s->color[i][n]) * k;
}

// `s`: NULL for all in one colour, `plain`.
static void fill(struct canvas *c, const struct shade *s, const float *plain)
{
	for (int y = 0; y < c->height; y++) {
		for (int x = 0; x < c->width; x++) {
			const size_t n = (size_t)y * (size_t)c->width + (size_t)x;
			uint8_t *to = c->rgba + 4 * n;
			float color[4];

			if (!c->mask[n])
				continue;
			if (s)
				shade_at(s, (float)x + 0.5f, (float)y + 0.5f, color);
			else
				memcpy(color, plain, sizeof(color));

			const float alpha = color[3] * (float)c->mask[n] / 255;

			color[3] = 1;
			for (int i = 0; i < 4; i++)
				to[i] = (uint8_t)lroundf(255 * color[i] * alpha + (float)to[i] * (1 - alpha));
		}
	}
}

// Makes the shape soft; `wide`: the standard deviation, in pixels.
static void blur(struct canvas *c, float wide_x, float wide_y)
{
	const int w = c->width, h = c->height;
	float *across = c->soft;	// after the first pass

	for (int pass = 0; pass < 2; pass++) {
		const float wide = fmaxf(pass ? wide_y : wide_x, 0.01f);
		const int reach = (int)ceilf(3 * wide);

		for (int y = 0; y < h; y++) {
			for (int x = 0; x < w; x++) {
				float sum = 0, all = 0;

				for (int i = -reach; i <= reach; i++) {
					const int px = pass ? x : x + i, py = pass ? y + i : y;
					const float k = expf(-(float)(i * i) / (2 * wide * wide));

					all += k;
					if (px >= 0 && px < w && py >= 0 && py < h)
						sum += k * (pass ? across[py * w + px] : (float)c->mask[py * w + px]);
				}
				if (pass)
					c->mask[y * w + x] = (uint8_t)lroundf(sum / all);
				else
					across[y * w + x] = sum / all;
			}
		}
	}
}

//
// The parts
//

static void draw_word(struct canvas *c, struct outline *o, struct color color)
{
	const struct place p = { -LEFT * c->x, -TOP * c->y, c->x, c->y };
	const float plain[4] = { (float)color.r / 255, (float)color.g / 255, (float)color.b / 255, 1 };

	READ(o, WORD, FINE_WORD);
	mask_outline(c, o, &p);
	fill(c, NULL, plain);
}

static struct shade shade_in(const struct place *p, float x0, float y0, float x1, float y1)
{
	return (struct shade){ .x0 = p->x + x0 * p->scale_x, .y0 = p->y + y0 * p->scale_y, .x1 = p->x + x1 * p->scale_x, .y1 = p->y + y1 * p->scale_y, .stops = 2, .stop = { 0, 1 } };
}

static void add_stop(struct shade *s, int n, uint32_t rgb, float alpha)
{
	s->color[n][0] = (float)(rgb >> 16) / 255;
	s->color[n][1] = (float)(rgb >> 8 & 255) / 255;
	s->color[n][2] = (float)(rgb & 255) / 255;
	s->color[n][3] = alpha;
}

// A line along the inside of the tile.
static void draw_rim(struct canvas *c, struct outline *o, const struct place *p)
{
	const size_t pixels = (size_t)c->width * (size_t)c->height;
	const float k = (1024.0f - 14) / 1024;
	const struct place inner = { p->x + 7 * p->scale_x, p->y + 7 * p->scale_y, p->scale_x * k, p->scale_y * k };
	struct shade s = shade_in(p, 0, 0, 0, 1024);

	s.stops = 4;
	memcpy(s.stop, (const float[]){ 0, 0.45f, 0.6f, 1 }, sizeof(s.stop));
	add_stop(&s, 0, 0xffffff, 0.6f);
	add_stop(&s, 1, 0xffffff, 0);
	add_stop(&s, 2, 0x000000, 0);
	add_stop(&s, 3, 0x000000, 0.12f);
	mask_outline(c, o, &inner);
	for (size_t i = 0; i < pixels; i++)
		c->soft[i] = c->mask[i];
	mask_outline(c, o, p);
	for (size_t i = 0; i < pixels; i++)
		c->mask[i] = (uint8_t)fmaxf((float)c->mask[i] - c->soft[i], 0);
	fill(c, &s, NULL);
}

static void draw_sign(struct canvas *c, struct outline *o)
{
	const struct place p = { (SIGN_X - LEFT) * c->x, (SIGN_Y - TOP) * c->y, SIGN * c->x, SIGN * c->y };
	const struct place lower = { p.x, p.y + 14 * p.scale_y, p.scale_x, p.scale_y };
	const float shadow[4] = { 0, 0, 0, 0.3f };
	const float label[4] = { 233.0f / 255, 1, 122.0f / 255, 1 };
	struct shade s = shade_in(&p, 0, 0, 0, 1024);

	add_stop(&s, 0, 0xdeff52, 1);
	add_stop(&s, 1, 0xb2ea1c, 1);
	READ(o, TILE, FINE_SIGN);
	mask_outline(c, o, &p);
	fill(c, &s, NULL);

	READ(o, HALVES, FINE_SIGN);
	mask_outline(c, o, &lower);
	blur(c, 16 * p.scale_x, 16 * p.scale_y);
	fill(c, NULL, shadow);
	s = shade_in(&p, 260, 240, 780, 800);
	add_stop(&s, 0, 0x2b2e34, 1);
	add_stop(&s, 1, 0x0a0b0d, 1);
	mask_outline(c, o, &p);
	fill(c, &s, NULL);

	READ(o, LABELS, FINE_SIGN);
	mask_outline(c, o, &p);
	fill(c, NULL, label);

	READ(o, TILE, FINE_SIGN);
	draw_rim(c, o, &p);
}

bool logo_draw(uint8_t *rgba, int width, int height, struct color word)
{
	const size_t pixels = width > 0 && height > 0 ? (size_t)width * (size_t)height : 0;
	struct canvas c = { .rgba = rgba, .width = width, .height = height, .x = (float)width / WIDTH, .y = (float)height / HEIGHT };
	struct outline *o;
	bool good;

	if (!pixels)
		return false;
	memset(rgba, 0, 4 * pixels);
	c.mask = malloc(pixels);
	c.soft = malloc(pixels * sizeof(*c.soft));
	o = malloc(sizeof(*o));
	good = c.mask && c.soft && o;
	if (good) {
		draw_word(&c, o, word);
		good = !o->full;
		draw_sign(&c, o);
	}
	free(c.mask);
	free(c.soft);
	free(o);
	return good;
}
