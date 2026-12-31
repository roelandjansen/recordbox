#include "columns.h"

#include <math.h>

#define HEIGHT 14
#define SIGN 30				// the part of the first column that has the sign of the filter
#define ARROW 14			// from the right of its column to the middle of the arrow
#define LEAST 24
#define MOST 800

float columns_height(void)
{
	return HEIGHT;
}

uint32_t columns_control(uint32_t id)
{
	return 1 + 2 * id;
}

uint32_t columns_edge(uint32_t id)
{
	return 2 + 2 * id;
}

//
// The signs
//

// 10 x 10
static void sign_funnel(const struct paint *p, struct point at, struct color c)
{
	const struct point o = { at.x - 5, at.y - 5 };

	paint_polygon(p, (struct point[]){ { o.x, o.y }, { o.x + 10, o.y }, { o.x + 6, o.y + 4.8f }, { o.x + 4, o.y + 4.8f } }, 4, c);
	paint_polygon(p, (struct point[]){ { o.x + 4, o.y + 4.6f }, { o.x + 6, o.y + 4.6f }, { o.x + 6, o.y + 10 }, { o.x + 4, o.y + 8 } }, 4, c);
}

static void sign_arrow(const struct paint *p, struct point at, bool up, struct color c)
{
	const float s = up ? 1 : -1;

	paint_straight(p, (struct point){ at.x, at.y - 5 * s }, (struct point){ at.x, at.y + 5.4f * s }, 1.2f, c);
	paint_line(p, (struct point[]){ { at.x - 3.6f, at.y - 1.2f * s }, { at.x, at.y - 4.8f * s }, { at.x + 3.6f, at.y - 1.2f * s } }, 3, 1.2f, c);
}

//
// What the user does
//

// Where the column goes that is held at this place: in front of the returned one.
static uint32_t goes_before(const struct columns *c, struct rect r, uint32_t held, struct point at, float *mark)
{
	float x = r.x0 + c->items[0].width;

	if (at.y < r.y0 || at.y > r.y1)
		return COLUMNS_NONE;
	for (uint32_t i = 1; i < c->count; i++) {
		const float right = x + c->items[i].width;

		if (i != held && at.x >= x && at.x <= right) {
			const bool after = at.x > (x + right) / 2;

			*mark = after ? right : x;
			return after ? i + 1 : i;
		}
		x = right;
	}
	return COLUMNS_NONE;
}

static void name_react(struct panel *p, struct rect r, const struct columns *c, uint32_t i, struct rect cell, struct columns_use *use)
{
	const struct panel_use u = panel_react(p, columns_control(c->items[i].id), cell, i ? REACT_CLICK | REACT_DRAG : REACT_CLICK);
	uint32_t before;

	if (!i) {
		if (u.clicked && c->attributes && (!u.has_at || u.at.x <= cell.x0 + SIGN))
			use->filter = true;
		return;
	}
	if (u.clicked)
		use->clicked = i;
	if (!(u.dragged || u.let_go) || !u.has_at)
		return;
	before = goes_before(c, r, i, u.at, &use->mark);
	if (before == COLUMNS_NONE)
		return;
	if (u.let_go) {
		// Beside itself it stays where it is.
		if (before == i || before == i + 1)
			return;
		use->moved = i;
		use->before = before;
	} else {
		use->marked = before;
	}
}

static void edge_react(struct panel *p, const struct columns_item *t, uint32_t i, float x, struct rect r, struct columns_use *use)
{
	const struct panel_use u = panel_react(p, columns_edge(t->id), (struct rect){ x - 3, r.y0, x + 3, r.y1 }, REACT_DRAG);

	if (u.dragged) {
		use->resized = i;
		use->width = fminf(fmaxf(t->width + u.moved.x, LEAST), MOST);
	}
	if (u.let_go)
		use->resize_done = i;
	use->over_edge |= u.hovered || u.dragged;
	if (u.hover > use->edge_shows) {
		use->edge = x;
		use->edge_shows = u.hover;
	}
}

//
// The drawing. First all lines and signs and then all names, since each change between them is a part of it.
//

struct columns_use columns_show(struct panel *p, struct rect r, const struct columns *c)
{
	struct columns_use use = {
		.clicked = COLUMNS_NONE, .moved = COLUMNS_NONE, .before = COLUMNS_NONE, .marked = COLUMNS_NONE,
		.resized = COLUMNS_NONE, .resize_done = COLUMNS_NONE,
	};
	const struct color line = panel_color(p, THEME_BG), blue = panel_color(p, THEME_TILE_ON);
	const float middle = (r.y0 + r.y1) / 2;
	struct paint paint;
	float x = r.x0;

	panel_cut(p, &r);
	panel_rect(p, r, panel_color(p, THEME_BG2));
	paint = panel_paint(p);
	for (uint32_t i = 0; i < c->count; i++) {
		const struct rect cell = { x, r.y0, x + c->items[i].width, r.y1 };

		name_react(p, r, c, i, cell, &use);
		if (!i) {
			panel_rect(p, (struct rect){ x + SIGN - 1, r.y0, x + SIGN, r.y1 }, line);
			if (c->attributes)
				sign_funnel(&paint, (struct point){ x + SIGN / 2, middle - 1 }, c->filtered ? blue : panel_color(p, THEME_DIM));
		}
		panel_rect(p, (struct rect){ cell.x1 - 1, r.y0, cell.x1, r.y1 }, line);
		if (i == c->sorted && cell.x1 - ARROW - 4 > x)
			sign_arrow(&paint, (struct point){ cell.x1 - ARROW, middle }, c->rising, blue);
		x = cell.x1;
	}
	// After all names, so that the edge can be taken from both sides.
	x = r.x0 + (c->count ? c->items[0].width : 0);
	for (uint32_t i = 1; i < c->count; i++) {
		x += c->items[i].width;
		edge_react(p, &c->items[i], i, x, r, &use);
	}
	x = r.x0;
	for (uint32_t i = 0; i < c->count; i++) {
		const struct columns_item *t = &c->items[i];
		const bool sorted = i == c->sorted;
		const struct panel_text style = { PANEL_FONT, 10.5f, sorted ? blue : panel_color(p, THEME_WHITE) };
		const float right = x + t->width - (sorted ? ARROW + 5 : 2);

		if (t->name.length && right > x + 7)
			panel_write_in(p, &style, (struct rect){ x + 7, r.y0, right, r.y1 }, t->name.text, t->name.length);
		x += t->width;
	}
	panel_cut(p, NULL);
	return use;
}
