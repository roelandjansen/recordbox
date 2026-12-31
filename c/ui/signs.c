#include "signs.h"

#include <math.h>

#include "theme.h"

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))

// Where something of a sign is that was drawn on a grid.
struct grid {
	const struct paint *p;
	struct point origin;
	struct point k;		// the size of one of its units
};

static struct point at(const struct grid *g, float x, float y)
{
	return (struct point){ g->origin.x + x * g->k.x, g->origin.y + y * g->k.y };
}

static void box(const struct grid *g, float x0, float y0, float x1, float y1, struct color c)
{
	const struct point a = at(g, x0, y0), b = at(g, x1, y1);

	paint_rect(g->p, (struct rect){ a.x, a.y, b.x, b.y }, 0, c);
}

static void polygon(const struct grid *g, const struct point *points, size_t count, struct color c)
{
	struct point moved[4];

	for (size_t i = 0; i < count; i++)
		moved[i] = at(g, points[i].x, points[i].y);
	paint_polygon(g->p, moved, count, c);
}

static struct grid grid_in(const struct paint *p, struct rect r, float wide, float high)
{
	return (struct grid){ p, { r.x0, r.y0 }, { (r.x1 - r.x0) / wide, (r.y1 - r.y0) / high } };
}

// One whose origin is in its middle.
static struct grid grid_around(const struct paint *p, struct point center, float k)
{
	return (struct grid){ p, center, { k, k } };
}

void sign_fold(const struct paint *p, struct rect r, struct color color)
{
	static const struct point UPPER[] = { { 0, 0 }, { 6, 5.09f }, { 3.2f, 5.09f }, { 0, 2.37f } };
	static const struct point LOWER[] = { { 3.2f, 5.09f }, { 6, 5.09f }, { 0, 10 }, { 0, 7.82f } };
	const struct grid g = grid_in(p, r, 6, 10);

	polygon(&g, UPPER, COUNT(UPPER), color);
	polygon(&g, LOWER, COUNT(LOWER), color);
}

// Not as light, but as the numbers are.
static struct color between(struct color a, struct color b, float t)
{
#define PART(m) .m = (uint8_t)(a.m + ((float)b.m - a.m) * t + 0.5f)
	return (struct color){ PART(r), PART(g), PART(b), PART(a) };
#undef PART
}

void sign_two_windows(const struct paint *p, struct rect r, struct color color, struct color back)
{
	const struct grid g = grid_in(p, r, 16, 16);

	box(&g, 2, 3.17f, 14, 12.83f, color);
	box(&g, 3.17f, 7, 12.83f, 11.67f, between(back, color, 0.245f));
}

void sign_search_list(const struct paint *p, struct rect r, struct color color, struct color back)
{
	static const float LINES[] = { 6, 9, 12.5f };
	const struct grid g = grid_in(p, r, 23, 23);
	const struct point glass = at(&g, 12.44f, 13.44f);

	box(&g, 5, 4, 15, 16, color);
	for (size_t i = 0; i < COUNT(LINES); i++)
		box(&g, 6, LINES[i], 14, LINES[i] + 1.5f, back);
	paint_circle(p, glass, 5.5f, back);
	paint_disc(p, glass, 3.9f, COLOR_NONE, 1.1f, color);
	paint_straight(p, at(&g, 15.4f, 16.4f), at(&g, 17.6f, 18.6f), 1.2f, color);
}

static void plus(const struct paint *p, struct point c, float radius, float half, float thick, struct color color, struct color back)
{
	const struct grid g = grid_around(p, c, 1);

	paint_circle(p, c, radius, color);
	box(&g, -half, -thick, half, thick, back);
	box(&g, -thick, -half, thick, half, back);
}

void sign_plus(const struct paint *p, struct point center, struct color color, struct color back)
{
	plus(p, center, 6, 4, 1, color, back);
}

void sign_plus_small(const struct paint *p, struct point center, struct color color, struct color back)
{
	plus(p, center, 5.5f, 3.5f, 0.5f, color, back);
}

void sign_again(const struct paint *p, struct rect r, struct color color)
{
	const struct point m = { (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2 };
	const float radius = fminf(r.x1 - r.x0, r.y1 - r.y0) * 0.3f;

	for (int side = 0; side < 2; side++) {
		const float start = side ? 3.44f : 0.3f, way = side ? -1 : 1;
		struct point arc[11];

		for (size_t i = 0; i < COUNT(arc); i++) {
			const float a = start + (float)i * 0.26f;

			arc[i] = (struct point){ m.x + cosf(a) * radius, m.y + sinf(a) * radius };
		}
		paint_line(p, arc, COUNT(arc), 1.4f, color);

		const struct point end = arc[COUNT(arc) - 1];
		const struct point head[] = { { end.x - 3 * way, end.y }, end, { end.x, end.y - 3 * way } };

		paint_line(p, head, COUNT(head), 1.3f, color);
	}
}

void sign_cross(const struct paint *p, struct rect r, float width, struct color color)
{
	const struct point m = { (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2 };
	const float h = fminf(r.x1 - r.x0, r.y1 - r.y0) * 0.26f;

	paint_straight(p, (struct point){ m.x - h, m.y - h }, (struct point){ m.x + h, m.y + h }, width, color);
	paint_straight(p, (struct point){ m.x - h, m.y + h }, (struct point){ m.x + h, m.y - h }, width, color);
}

void sign_eject(const struct paint *p, struct point center, struct color color)
{
	static const struct point ARROW[] = { { 0, -5 }, { 5, 0.5f }, { -5, 0.5f } };
	const struct grid g = grid_around(p, center, 1);

	polygon(&g, ARROW, COUNT(ARROW), color);
	box(&g, -5, 2.5f, 5, 4.5f, color);
}

void sign_tag_list(const struct paint *p, struct point center, struct color color, struct color lines)
{
	const struct grid g = grid_around(p, center, 1);
	const struct point tick[] = { at(&g, -1.5f, 2), at(&g, 1.2f, 5), at(&g, 6.5f, -1) };

	box(&g, -6, -6, 3, 4, color);
	for (int i = 0; i < 3; i++) {
		const float y = -3.5f + 2.2f * (float)i;

		paint_straight(p, at(&g, -4.2f, y), at(&g, 1.2f, y), 1, lines);
	}
	paint_line(p, tick, COUNT(tick), 1.8f, color);
}

//
// Marks in lists
//

void sign_tag_box(const struct paint *p, struct point place, enum sign_tagged tagged, bool light)
{
	static const struct point SHORT[] = { { 2, 4.72f }, { 4.04f, 6.5f }, { 4.04f, 8 }, { 2, 6.05f } };
	static const struct point LONG[] = { { 4.04f, 6.5f }, { 8, 2 }, { 8, 3.57f }, { 4.04f, 8 } };
	const struct rect r = { place.x, place.y - 6, place.x + 12, place.y + 6 };
	const struct grid g = grid_in(p, r, 10, 10);
	const struct point m = { place.x + 6, place.y };

	paint_rect(p, r, 0, theme_gray(0x282828, light));
	paint_outline_inside(p, r, 0, 0.5f, theme_gray(0x181818, light));
	if (tagged == SIGN_TAG_ALL) {
		polygon(&g, SHORT, COUNT(SHORT), theme_color(THEME_WHITE, light));
		polygon(&g, LONG, COUNT(LONG), theme_color(THEME_WHITE, light));
	} else if (tagged == SIGN_TAG_SOME) {
		paint_rect(p, (struct rect){ m.x - 3, m.y - 0.75f, m.x + 3, m.y + 0.75f }, 0, theme_color(THEME_DIM2, light));
	}
}

void sign_color(const struct paint *p, struct rect r, struct color color, struct color none)
{
	if (color.a)
		paint_rect(p, r, 1, color);
	else
		paint_outline_inside(p, r, 1, 1, none);
}

void sign_played(const struct paint *p, struct rect r, float x, struct color line)
{
	paint_rect(p, (struct rect){ r.x0, r.y0 + 1, x, r.y1 - 1 }, 0, (struct color){ 0, 0, 0, 110 });
	paint_straight(p, (struct point){ x, r.y0 }, (struct point){ x, r.y1 }, 1.5f, line);
}
