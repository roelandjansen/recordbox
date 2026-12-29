#include "grid_icons.h"

#include <math.h>

#define PI 3.14159265358979f

// What the icons are drawn with.
struct pen {
	struct panel *p;
	struct paint paint;
	struct point at;		// the middle
	float k;
	struct color color;		// of the parts that show whether it does something
	struct color gray;
	bool enabled;
};

// Of the grid; its middle is 15, 15.
static struct point on(const struct pen *n, float x, float y)
{
	return (struct point){ n->at.x + (x - 15) * n->k, n->at.y + (y - 15) * n->k };
}

static void box(const struct pen *n, float x0, float y0, float x1, float y1, float radius, struct color c)
{
	const struct point from = on(n, x0, y0);
	const struct point to = on(n, x1, y1);

	paint_rect(&n->paint, (struct rect){ from.x, from.y, to.x, to.y }, radius, c);
}

// An arrow head without a shaft, with its tip at x, y: `way` -1 to the left, 1 to the right.
static void arrow(const struct pen *n, float x, float y, float way)
{
	const struct point points[] = { on(n, x, y), on(n, x - 5 * way, y - 3), on(n, x - 5 * way, y + 3) };

	paint_polygon(&n->paint, points, 3, n->color);
}

// With one more behind it if `fast`.
static void arrows(const struct pen *n, float x, float way, bool fast)
{
	arrow(n, x, 15, way);
	if (fast)
		arrow(n, x + 5 * way, 15, way);
}

// Three beats.
static void beats(const struct pen *n, float x, float y0, float y1, struct color c)
{
	for (int i = 0; i < 3; i++) {
		const float at = x + 3 * (float)i + 0.5f;

		paint_straight(&n->paint, on(n, at, y0), on(n, at, y1), 1, c);
	}
}

static void digit(struct pen *n, float x, float y, float size, const char *s)
{
	const struct panel_text style = { PANEL_FONT_BOLD, size * n->k, n->color };

	panel_write(n->p, &style, on(n, x, y), (struct point){ 0.5f, 0.5f }, s, 1);
	n->paint = panel_paint(n->p);
}

// Beats times 2, or 1/2.
static void factor(struct pen *n, bool half)
{
	const float x = half ? -1 : 0;

	beats(n, 4 + x, 9, 21, n->gray);
	paint_straight(&n->paint, on(n, 13.9f + x, 12.4f), on(n, 18.1f + x, 17.6f), 1.6f * n->k, n->color);
	paint_straight(&n->paint, on(n, 18.1f + x, 12.4f), on(n, 13.9f + x, 17.6f), 1.6f * n->k, n->color);
	if (half) {
		digit(n, 23, 8.3f, 9.8f, "1");
		box(n, 20, 14, 27, 15, 0, n->color);
		digit(n, 23.3f, 20.8f, 11.2f, "2");
	} else {
		digit(n, 24.1f, 14, 12, "2");
	}
}

// The beats before this one, and those from here on.
static void range(const struct pen *n, bool whole)
{
	const struct point above[] = { on(n, 15, 9), on(n, 13, 6), on(n, 17, 6) };
	const struct point below[] = { on(n, 15, 21), on(n, 17, 24), on(n, 13, 24) };

	beats(n, 5, 10, 20, whole ? n->color : theme_gray(0x4b4b4b, n->p->light));
	beats(n, 18, 10, 20, n->color);
	paint_polygon(&n->paint, above, 3, n->gray);
	paint_polygon(&n->paint, below, 3, n->gray);
}

// Half a turn with an arrow head at its upper end. `way`: 1 to the left, -1 to the right.
static void turn(const struct pen *n, float way)
{
	const struct color c = n->enabled ? theme_gray(0x969696, n->p->light) : n->color;
	const struct point head[] = { on(n, 15 - 6 * way, 10.8f), on(n, 15 - 1.4f * way, 7.9f), on(n, 15 - 1.4f * way, 13.7f) };
	struct point points[17];

	for (int i = 0; i <= 16; i++) {
		const float angle = PI * ((float)i / 16 - 0.5f);

		points[i] = on(n, 15 + way * (cosf(angle) * 4.6f - 1.4f), 15 + sinf(angle) * 4.2f);
	}
	paint_line(&n->paint, points, 17, 1.7f * n->k / 0.8f, c);
	paint_polygon(&n->paint, head, 3, c);
}

static float curve(const float v[4], float t)
{
	const float u = 1 - t;

	return u * u * u * v[0] + 3 * u * u * t * v[1] + 3 * u * t * t * v[2] + t * t * t * v[3];
}

static void metronome(const struct pen *n, bool ticks)
{
	static const struct point parts[][4] = {
		{ { 8.989f, 18.257f }, { 20, 18.257f }, { 20, 22 }, { 8.989f, 22 } },
		{ { 8.989f, 12.341f }, { 11.75f, 16.386f }, { 11.75f, 18.257f }, { 8.989f, 18.257f } },
		{ { 9, 7.965f }, { 10.833f, 7.029f }, { 16.333f, 18.257f }, { 14.5f, 18.257f } },
		{ { 12.667f, 7.029f }, { 17.099f, 7.01f }, { 17.25f, 8.901f }, { 13.583f, 8.901f } },
		{ { 18.167f, 14.515f }, { 20, 14.515f }, { 20, 18.257f }, { 18.167f, 18.257f } },
	};
	// The bend at the right top, between two curves.
	static const float outer[2][4] = { { 17.099f, 17.927f, 20, 20 }, { 7.01f, 7.01f, 7.172f, 14.515f } };
	static const float inner[2][4] = { { 17.25f, 17.481f, 18.166f, 18.167f }, { 8.901f, 8.901f, 8.388f, 14.515f } };
	const struct color c = n->enabled && ticks ? color_rgb(0x0096ff) : n->color;
	struct mesh *m = n->paint.mesh;
	uint32_t last[2] = { 0, 0 };

	for (size_t i = 0; i < sizeof(parts) / sizeof(parts[0]); i++) {
		struct point points[4];

		for (int j = 0; j < 4; j++)
			points[j] = on(n, parts[i][j].x, parts[i][j].y);
		paint_polygon(&n->paint, points, 4, c);
	}
	for (int i = 0; i <= 10; i++) {
		const float t = (float)i / 10;
		const struct point a = on(n, curve(outer[0], t), curve(outer[1], t));
		const struct point b = on(n, curve(inner[0], t), curve(inner[1], t));
		const uint32_t now[2] = { mesh_vertex(m, a.x, a.y, c), mesh_vertex(m, b.x, b.y, c) };

		if (i > 0) {
			mesh_triangle(m, last[0], last[1], now[0]);
			mesh_triangle(m, last[1], now[1], now[0]);
		}
		last[0] = now[0];
		last[1] = now[1];
	}
}

static void volume(const struct pen *n, uint32_t lit)
{
	static const float bars[3][3] = { { 9, 12, 17 }, { 13, 10, 19 }, { 17, 8, 22 } };

	for (uint32_t i = 0; i < 3; i++)
		box(n, bars[i][0], bars[i][1], bars[i][0] + 2, bars[i][2], 0, n->enabled && i < lit ? color_rgb(0x0096ff) : n->color);
}

static void lock(const struct pen *n, bool closed)
{
	const struct color c = n->enabled && closed ? color_rgb(0x007de1) : n->color;
	const float top = closed ? 11 : 8.5f;
	struct point points[15];
	size_t count = 0;

	box(n, 9, 14, 21, 23, 1, c);
	points[count++] = on(n, 11, 14);
	for (int i = 0; i <= 12; i++) {
		const float angle = PI + (float)i * PI / 12;

		points[count++] = on(n, 15 + cosf(angle) * 4, top + sinf(angle) * 4.5f);
	}
	if (closed)
		points[count++] = on(n, 19, 14);
	paint_line(&n->paint, points, count, 1.8f * n->k / 0.8f, c);
	paint_circle(&n->paint, on(n, 15, 18), 1.4f * n->k / 0.8f, color_rgb(0));
}

void grid_icon_draw(struct panel *p, struct point at, float k, enum grid_icon icon, uint32_t state, bool enabled)
{
	struct pen n = { p, panel_paint(p), at, k, panel_color(p, enabled ? THEME_WHITE : THEME_OFF), theme_gray(0x646464, p->light), enabled };

	switch (icon) {
	case GRID_ICON_LEFT:
		arrows(&n, 5, -1, state);
		beats(&n, 15, 9, 21, n.gray);
		break;
	case GRID_ICON_RIGHT:
		arrows(&n, 25, 1, state);
		beats(&n, 8, 9, 21, n.gray);
		break;
	case GRID_ICON_EXPAND:
		arrows(&n, 4, -1, state);
		arrows(&n, 27, 1, state);
		beats(&n, 12, 9, 21, n.gray);
		break;
	case GRID_ICON_SHRINK:
		arrow(&n, 9, 15, 1);
		if (state)
			arrow(&n, 4, 15, 1);
		arrow(&n, 22, 15, -1);
		if (state)
			arrow(&n, 27, 15, -1);
		beats(&n, 12, 9, 21, n.gray);
		break;
	case GRID_ICON_DOUBLE:
	case GRID_ICON_HALVE:
		factor(&n, icon == GRID_ICON_HALVE);
		break;
	case GRID_ICON_FIRST_BEAT:
		box(&n, 14, 7, 16, 15, 0, n.color);
		box(&n, 14, 15, 16, 23, 0, color_rgb(0xfa0000));
		break;
	case GRID_ICON_CENTER:
		arrow(&n, 12, 15, 1);
		arrow(&n, 18, 15, -1);
		box(&n, 14.4f, 7, 15.6f, 23, 0, n.color);
		break;
	case GRID_ICON_WHOLE:
	case GRID_ICON_PARTIAL:
		range(&n, icon == GRID_ICON_WHOLE);
		break;
	case GRID_ICON_UNDO:
	case GRID_ICON_REDO:
		turn(&n, icon == GRID_ICON_UNDO ? 1 : -1);
		break;
	case GRID_ICON_METRONOME:
		metronome(&n, state);
		break;
	case GRID_ICON_VOLUME:
		volume(&n, state);
		break;
	case GRID_ICON_LOCK:
		lock(&n, state);
		break;
	}
}
