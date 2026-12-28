#include "icons.h"

#include <math.h>

#define PI 3.14159265358979f
#define COUNT(a) (sizeof(a) / sizeof((a)[0]))

// All below is in steps of the grid.
struct grid {
	const struct paint *p;
	struct point origin;
	float k;			// points per step
	struct color color;
	struct color back;
};

static struct point place(const struct grid *g, float x, float y)
{
	return (struct point){ g->origin.x + x * g->k, g->origin.y + y * g->k };
}

static void box_round(const struct grid *g, float x0, float y0, float x1, float y1, float radius, struct color color)
{
	const struct point a = place(g, x0, y0);
	const struct point b = place(g, x1, y1);

	paint_rect(g->p, (struct rect){ a.x, a.y, b.x, b.y }, radius * g->k, color);
}

static void box(const struct grid *g, float x0, float y0, float x1, float y1, struct color color)
{
	box_round(g, x0, y0, x1, y1, 0, color);
}

static void circle(const struct grid *g, float x, float y, float radius, struct color color)
{
	paint_circle(g->p, place(g, x, y), radius * g->k, color);
}

static size_t places(const struct grid *g, const struct point *points, size_t count, struct point *out)
{
	for (size_t i = 0; i < count; i++)
		out[i] = place(g, points[i].x, points[i].y);
	return count;
}

static void polygon(const struct grid *g, const struct point *points, size_t count, struct color color)
{
	struct point out[PAINT_POINTS];

	paint_polygon(g->p, out, places(g, points, count, out), color);
}

static void line(const struct grid *g, const struct point *points, size_t count, float width, struct color color)
{
	struct point out[PAINT_POINTS];

	paint_line(g->p, out, places(g, points, count, out), width * g->k, color);
}

// A bookmark. The notch is cut out: two triangles would show a seam.
static void collection(const struct grid *g)
{
	static const struct point notch[] = { { 4.75f, 15.2f }, { 9, 12 }, { 13.25f, 15.2f } };

	box(g, 4.75f, 4, 13.25f, 15, g->color);
	polygon(g, notch, COUNT(notch), g->back);
}

// A sheet with three rows.
static void playlists(const struct grid *g)
{
	box(g, 3, 3, 15, 15, g->color);
	for (int i = 0; i < 3; i++) {
		const float y = 5 + 3 * (float)i;

		box(g, 5, y, 7, y + 2, g->back);
		box(g, 8, y, 13, y + 2, g->back);
	}
}

// Two dots joined by a line.
static void related(const struct grid *g)
{
	static const struct point way[] = { { 5, 13 }, { 13, 5 } };

	line(g, way, COUNT(way), 1.5f, g->color);
	circle(g, 12.5f, 5.5f, 2.5f, g->color);
	circle(g, 5.5f, 12.5f, 2.5f, g->color);
}

// A folder with an atom.
static void suggestion(const struct grid *g)
{
	static const struct point tab[] = { { 2, 2.5f }, { 6.5f, 2.5f }, { 8, 4.5f }, { 2, 4.5f } };
	struct point orbit[33];

	box(g, 2, 4.5f, 16, 15.5f, g->color);
	polygon(g, tab, COUNT(tab), g->color);
	for (int k = 0; k < 3; k++) {
		const float turn = PI / 2 + (float)k * PI / 3;

		for (size_t i = 0; i < COUNT(orbit); i++) {
			const float angle = (float)i / 32 * (2 * PI);
			const float x = 4.75f * cosf(angle);
			const float y = 1.75f * sinf(angle);

			orbit[i].x = 8.75f + x * cosf(turn) - y * sinf(turn);
			orbit[i].y = 10.25f + x * sinf(turn) + y * cosf(turn);
		}
		line(g, orbit, COUNT(orbit), 0.95f, g->back);
	}
	circle(g, 8.75f, 10.25f, 0.9f, g->back);
}

static void sampler(const struct grid *g)
{
	for (int i = 0; i < 9; i++) {
		const float x = 2 + 5 * (float)(i % 3);
		const float y = 2 + 5 * (float)(i / 3);

		box(g, x, y, x + 4, y + 4, g->color);
	}
}

// A sheet of rows with a tick.
static void tag_list(const struct grid *g)
{
	static const struct point around[] = { { 6.6f, 11.2f }, { 10.7f, 15 }, { 16.3f, 8.6f } };
	static const struct point tick[] = { { 7.2f, 11.6f }, { 10.7f, 14.8f }, { 15.8f, 8.9f } };

	box(g, 3, 3, 13, 14, g->color);
	for (int i = 0; i < 3; i++) {
		const float y = 5 + 2 * (float)i;

		box(g, 5, y, 6, y + 1, g->back);
		box(g, 7, y, 11, y + 1, g->back);
	}
	line(g, around, COUNT(around), 2.6f, g->back);
	line(g, tick, COUNT(tick), 1.3f, g->color);
}

// Three pads with their rows.
static void hot_cue_bank(const struct grid *g)
{
	for (int i = 0; i < 3; i++) {
		const float y = 4 + 4 * (float)i;

		box(g, 3, y, 6, y + 3, g->color);
		box(g, 8, y + 1, 15, y + 2, g->color);
	}
}

// Two notes with a beam.
static void itunes(const struct grid *g)
{
	static const struct point beam[] = { { 6.9f, 4.6f }, { 14.1f, 3.2f }, { 14.1f, 5.8f }, { 6.9f, 7.2f } };

	circle(g, 6, 12.6f, 2.1f, g->color);
	circle(g, 12, 11.4f, 2.1f, g->color);
	box(g, 6.9f, 5.2f, 8.1f, 12.6f, g->color);
	box(g, 12.9f, 4, 14.1f, 11.4f, g->color);
	polygon(g, beam, COUNT(beam), g->color);
}

// A sheet without a corner, with < and >.
static void xml(const struct grid *g)
{
	static const struct point sheet[] = { { 7, 3 }, { 14, 3 }, { 14, 15 }, { 4, 15 }, { 4, 6 } };
	static const struct point less[] = { { 7.8f, 7 }, { 5.35f, 9.5f }, { 7.8f, 12 } };
	static const struct point more[] = { { 10.2f, 7 }, { 12.65f, 9.5f }, { 10.2f, 12 } };

	polygon(g, sheet, COUNT(sheet), g->color);
	line(g, less, COUNT(less), 1.2f, g->back);
	line(g, more, COUNT(more), 1.2f, g->back);
}

// A laptop.
static void explorer(const struct grid *g)
{
	static const struct point keys[] = { { 2.1f, 12.5f }, { 15.9f, 12.5f }, { 15.3f, 14.5f }, { 2.7f, 14.5f } };

	box_round(g, 3.6f, 3.5f, 14.6f, 11.5f, 0.3f, g->color);
	box_round(g, 4.6f, 4.5f, 13.6f, 10.5f, 0.3f, g->back);
	polygon(g, keys, COUNT(keys), g->color);
}

// A USB plug.
static void devices(const struct grid *g)
{
	box_round(g, 5, 3, 13, 8, 0.4f, g->color);
	box(g, 6.5f, 5, 8, 6.5f, g->back);
	box(g, 10, 5, 11.5f, 6.5f, g->back);
	box(g, 4, 8, 5, 16, g->color);
	box(g, 13, 8, 14, 16, g->color);
}

// A note in an arrow that turns back.
static void histories(const struct grid *g)
{
	static const struct point head[] = { { 2.3f, 8.7f }, { 6.7f, 8.7f }, { 4.55f, 11.45f } };
	static const struct point flag[] = { { 9.9f, 7.1f }, { 11, 7.4f }, { 11.8f, 8.3f } };
	struct point arc[29];

	for (size_t i = 0; i < COUNT(arc); i++) {
		const float angle = PI * (1 + 1.75f * (float)i / 28);

		arc[i] = (struct point){ 9.5f + 5.2f * cosf(angle), 9.2f + 5.2f * sinf(angle) };
	}
	line(g, arc, COUNT(arc), 1.3f, g->color);
	polygon(g, head, COUNT(head), g->color);
	box(g, 9, 6.5f, 10, 10.9f, g->color);
	line(g, flag, COUNT(flag), 1.2f, g->color);
	paint_ellipse(g->p, place(g, 8.5f, 10.8f), (struct point){ 1.5f * g->k, 1.2f * g->k }, g->color);
}

// A dot in a ring.
static void recordings(const struct grid *g)
{
	paint_disc(g->p, place(g, 9, 9), 5.4f * g->k, COLOR_NONE, 1.2f * g->k, g->color);
	circle(g, 9, 9, 3.6f, g->color);
}

// A label with its hole.
static void my_tag(const struct grid *g)
{
	static const struct point label[] = { { 13.6f, 4.45f }, { 14.05f, 9.35f }, { 7.4f, 16 }, { 2.05f, 10.65f }, { 8.7f, 4 } };

	polygon(g, label, COUNT(label), g->color);
	circle(g, 11.05f, 7, 1.5f, g->back);
}

// An i in a disc.
static void information(const struct grid *g)
{
	circle(g, 9, 9, 6, g->color);
	circle(g, 9, 5.75f, 1.25f, g->back);
	box(g, 8, 8, 10, 13, g->back);
}

// A window without its right half.
static void sub_browser(const struct grid *g)
{
	box(g, 3, 4, 15, 14, g->color);
	box(g, 9, 5, 14, 13, g->back);
}

// Two rings through each other.
static void automix(const struct grid *g)
{
	struct point ring[29];

	for (int side = 0; side < 2; side++) {
		const float x = side ? 11.6f : 6.4f;

		for (size_t i = 0; i < COUNT(ring); i++) {
			const float angle = (float)i / 28 * (2 * PI);

			ring[i] = (struct point){ x + cosf(angle) * 3.7f, 9 + sinf(angle) * 3.3f };
		}
		line(g, ring, COUNT(ring), 1.5f, g->color);
	}
}

void icon_draw(const struct paint *p, struct rect r, enum icon icon, struct color color, struct color back)
{
	static void (*const all[ICON_COUNT])(const struct grid *) = {
		[ICON_COLLECTION] = collection,
		[ICON_PLAYLISTS] = playlists,
		[ICON_RELATED] = related,
		[ICON_SUGGESTION] = suggestion,
		[ICON_SAMPLER] = sampler,
		[ICON_TAG_LIST] = tag_list,
		[ICON_HOT_CUE_BANK] = hot_cue_bank,
		[ICON_ITUNES] = itunes,
		[ICON_XML] = xml,
		[ICON_EXPLORER] = explorer,
		[ICON_DEVICES] = devices,
		[ICON_HISTORIES] = histories,
		[ICON_RECORDINGS] = recordings,
		[ICON_MY_TAG] = my_tag,
		[ICON_INFORMATION] = information,
		[ICON_SUB_BROWSER] = sub_browser,
		[ICON_AUTOMIX] = automix,
	};
	const float k = fminf(r.x1 - r.x0, r.y1 - r.y0) / 18;
	const struct grid g = {
		.p = p,
		.origin = { (r.x0 + r.x1) / 2 - 9 * k, (r.y0 + r.y1) / 2 - 9 * k },
		.k = k,
		.color = color,
		.back = back,
	};

	if ((uint32_t)icon < ICON_COUNT)
		all[icon](&g);
}

void icon_sync(const struct paint *p, struct rect r, struct color color)
{
	static const struct point heads[2][3] = {
		{ { 11.9f, 5.75f }, { 16.3f, 5.75f }, { 14.1f, 3.3f } },
		{ { 1.75f, 6.25f }, { 6.15f, 6.25f }, { 3.95f, 8.7f } },
	};
	const struct grid g = { .p = p, .origin = { r.x0, r.y0 }, .k = (r.x1 - r.x0) / 18 };
	struct point arc[15];

	for (int side = 0; side < 2; side++) {
		for (size_t i = 0; i < COUNT(arc); i++) {
			const float angle = ((side ? 5.0f : -175.0f) + 113 * (float)i / 14) * (PI / 180);

			arc[i] = (struct point){ 9.03f + 5.25f * cosf(angle), 6 + 5.25f * sinf(angle) };
		}
		line(&g, arc, COUNT(arc), 1.1f, color);
	}
	for (int side = 0; side < 2; side++)
		polygon(&g, heads[side], 3, color);
}
