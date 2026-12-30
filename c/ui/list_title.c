#include "list_title.h"

#include <math.h>

#define HEIGHT 26
#define SIGN 35				// of the search, in front of its field
#define AFTER 20			// between the tiles and the search

//
// The places. The title has 340, then come Traffic Light with the tiles, and the search. With less room these move to the
// left, then the search gets narrower, and then the title.
//

struct places {
	float title;			// the width of its part
	float group;			// where Traffic Light and the tiles begin
	struct rect search;		// empty if there is no room for it
};

static float within(float x, float least, float most)
{
	return fminf(fmaxf(x, least), most);
}

static struct places places(struct rect r, bool sub)
{
	const float lead = sub ? 36 : 49, group = sub ? 55.5f : 253, tail = sub ? 24 : 20, least = sub ? 183 : 98, most = sub ? 216 : 212;
	const float width = r.x1 - r.x0;
	struct places l;
	float search, x;

	l.title = within(width - (lead + group + AFTER + least + tail), 125, 340);
	search = within(width - l.title - lead - group - AFTER - tail, least, most);
	l.group = search >= most ? r.x1 - tail - most - AFTER - group : r.x0 + l.title + lead;
	x = l.group + group + AFTER;
	l.search = (struct rect){ x, r.y0 + 1, fminf(x + search, r.x1), r.y0 + HEIGHT - 1 };
	if (l.search.x1 - l.search.x0 < 40)
		l.search = (struct rect){ r.x1 + 50, r.y0 + 1, r.x1 + 50, r.y0 + HEIGHT - 1 };
	return l;
}

float list_title_height(void)
{
	return HEIGHT;
}

struct rect list_title_field(struct rect r, bool sub)
{
	struct rect s = places(r, sub).search;

	if (s.x1 > s.x0)
		s.x0 += SIGN + 1;
	else
		s.x1 += 60;
	return s;
}

//
// The signs, on a grid of 18 x 18
//

static struct rect box(struct rect r, float x0, float y0, float x1, float y1)
{
	return (struct rect){ r.x0 + x0, r.y0 + y0, r.x0 + x1, r.y0 + y1 };
}

// Rows with a dot in front of each.
static void sign_rows(struct panel *p, struct rect r, int count, float step, float high, float dot, float line, struct color c)
{
	for (int i = 0; i < count; i++) {
		const float y = 4 + step * (float)i;

		panel_rect(p, box(r, 4, y, 4 + dot, y + high), c);
		panel_rect(p, box(r, line, y, 14, y + high), c);
	}
}

static void sign_view(struct panel *p, struct rect r, uint32_t view, struct color c)
{
	switch (view) {
	case LIST_TITLE_ART_PART:
		sign_rows(p, r, 4, 2.79f, 1.63f, 2.03f, 6.88f, c);
		break;
	case LIST_TITLE_ART_ALL:
		sign_rows(p, r, 3, 3.89f, 2.22f, 2, 7, c);
		break;
	case LIST_TITLE_COLUMNS:
		for (int i = 0; i < 3; i++)
			panel_rect(p, box(r, 4 + 3.75f * (float)i, 4, 6.5f + 3.75f * (float)i, 14), c);
		break;
	default:
		panel_rect(p, box(r, 4, 4, 6.5f, 14), c);
		panel_rect(p, box(r, 8.25f, 4, 14, 14), c);
	}
}

// An angle that points up and one that points down, 10 x 16.
static void sign_folders(const struct paint *p, struct rect r, struct color c)
{
	const struct point o = { r.x0, r.y0 };

	paint_polygon(p, (struct point[]){ { o.x + 5.09f, o.y }, { o.x + 10, o.y + 6 }, { o.x + 7.82f, o.y + 6 }, { o.x + 5.09f, o.y + 2.79f } }, 4, c);
	paint_polygon(p, (struct point[]){ { o.x + 5.09f, o.y }, { o.x + 5.09f, o.y + 2.79f }, { o.x + 2.37f, o.y + 6 }, { o.x, o.y + 6 } }, 4, c);
	paint_polygon(p, (struct point[]){ { o.x + 4.91f, o.y + 16 }, { o.x, o.y + 10 }, { o.x + 2.18f, o.y + 10 }, { o.x + 4.91f, o.y + 13.21f } }, 4, c);
	paint_polygon(p, (struct point[]){ { o.x + 4.91f, o.y + 16 }, { o.x + 4.91f, o.y + 13.21f }, { o.x + 7.63f, o.y + 10 }, { o.x + 10, o.y + 10 } }, 4, c);
}

// A lens and an arrow, 25 x 14, whose left top is `o`.
static void sign_search(const struct paint *p, struct point o, struct color c)
{
	paint_disc(p, (struct point){ o.x + 4.98f, o.y + 5.5f }, 4.25f, COLOR_NONE, 1.7f, c);
	paint_straight(p, (struct point){ o.x + 8.3f, o.y + 8.8f }, (struct point){ o.x + 12, o.y + 12.5f }, 2.1f, c);
	paint_polygon(p, (struct point[]){ { o.x + 17.58f, o.y + 4.98f }, { o.x + 24.4f, o.y + 4.98f }, { o.x + 21, o.y + 9.37f } }, 3, c);
}

//
// The parts
//

static void title_show(struct player_view *v, const struct list_title *t, float width)
{
	const float x = v->r.x0, middle = (v->r.y0 + v->r.y1) / 2;
	const struct panel_text style = { PANEL_FONT, 10.5f, player_color(v, THEME_WHITE) };
	const float right = x + width - (t->folders ? 71 : 6);

	panel_rect(v->p, (struct rect){ x + width, v->r.y0, x + width + 1, v->r.y1 }, player_color(v, THEME_BG));
	if (t->folders) {
		const struct rect sign = player_around((struct point){ x + width - 51, middle }, 10, 16);
		const struct panel_use use = player_react(v, LIST_TITLE_FOLDERS, (struct rect){ sign.x0 - 4, sign.y0 - 4, sign.x1 + 4, sign.y1 + 4 });
		const struct paint paint = panel_paint(v->p);

		sign_folders(&paint, sign, color_mix(player_color(v, THEME_OFF), player_color(v, THEME_DIM), use.hover));
	}
	if (t->title.length)
		panel_write_in(v->p, &style, (struct rect){ x + 10, v->r.y0, right, v->r.y1 }, t->title.text, t->title.length);
}

// 80 x 16. The larger part switches it on or off, the other one opens the choice of the deck.
static void traffic_show(struct player_view *v, const struct list_title *t, float x)
{
	const struct rect left = { x, v->r.y0 + 5, x + 63.5f, v->r.y0 + 21 };
	const struct rect right = { x + 64, left.y0, x + 80, left.y1 };
	const struct point arrow = { x + 72, v->r.y0 + 13.5f };
	const struct panel_text style = { PANEL_FONT_BOLD, 9.75f, player_color(v, THEME_WHITE) };
	struct paint paint;

	player_react(v, LIST_TITLE_TRAFFIC, left);
	if (v->tips && t->target_tip.length)
		panel_tip(v->p, LIST_TITLE_TRAFFIC, t->target_tip.text, t->target_tip.length);
	player_react(v, LIST_TITLE_TARGET, right);
	player_tip(v, LIST_TITLE_TARGET, "Select the target deck for Traffic Light feature.");
	fx_half(v, left, true, player_color(v, THEME_BTN));
	fx_half(v, right, false, player_color(v, THEME_BTN));
	paint = panel_paint(v->p);
	if (t->traffic) {
		const struct color blue = player_color(v, THEME_BLUE);

		// Its right corners are not round.
		paint_outline_inside(&paint, left, 2, 1, blue);
		panel_rect(v->p, (struct rect){ left.x1 - 3, left.y0, left.x1, left.y0 + 1 }, blue);
		panel_rect(v->p, (struct rect){ left.x1 - 3, left.y1 - 1, left.x1, left.y1 }, blue);
		panel_rect(v->p, (struct rect){ left.x1 - 1, left.y0, left.x1, left.y1 }, blue);
	}
	paint_line(&paint, (struct point[]){ { arrow.x - 3.6f, arrow.y - 1.8f }, { arrow.x, arrow.y + 1.8f }, { arrow.x + 3.6f, arrow.y - 1.8f } }, 3, 1,
		player_color(v, THEME_WHITE));
	if (t->target.length)
		panel_write(v->p, &style, (struct point){ x + 7, v->r.y0 + 13 }, (struct point){ 0, 0.5f }, t->target.text, t->target.length);
}

static void view_show(struct player_view *v, const struct list_title *t, uint32_t view, struct point at)
{
	static const char *const what[LIST_TITLE_VIEWS] = {
		"Show the upper part of the artwork.", "Show the entire artwork.", "Column browser", "Display sub-browser window.",
	};
	const struct rect r = player_around(at, 18, 18);
	struct color edge, sign = player_color(v, THEME_WHITE);
	struct paint paint;

	if (r.x1 > v->r.x1)
		return;
	if (t->idle) {
		edge = t->lit[view] ? color_rgb(0x1b385b) : player_gray(v, 0x2e2e2e);
		sign = player_gray(v, 0x616161);
	} else {
		const struct panel_use use = player_react(v, LIST_TITLE_VIEW + view, r);

		player_tip(v, LIST_TITLE_VIEW + view, what[view]);
		edge = t->lit[view] ? player_color(v, THEME_TILE_ON) : color_mix(player_color(v, THEME_OFF), player_gray(v, 0x8c8c8c), use.hover);
	}
	paint = panel_paint(v->p);
	paint_outline_inside(&paint, r, 1.5f, 1, edge);
	sign_view(v->p, r, view, sign);
}

static void search_show(struct player_view *v, struct rect r)
{
	struct paint paint;

	if (r.x1 <= r.x0)
		return;
	panel_rect(v->p, r, player_color(v, THEME_BG));
	player_react(v, LIST_TITLE_SCOPE, (struct rect){ r.x0, r.y0, r.x0 + SIGN, r.y1 });
	paint = panel_paint(v->p);
	sign_search(&paint, (struct point){ r.x0 + 9, r.y0 + 5.5f }, player_color(v, THEME_OFF));
}

uint32_t list_title_show(struct panel *p, struct rect r, const struct list_title *t)
{
	static const float at[2][LIST_TITLE_VIEWS] = { { 109, 147, 206, 244 }, { 9, 46.5f } };
	struct player_view v = { p, { r.x0, r.y0, r.x1, r.y0 + HEIGHT }, t->tips, LIST_TITLE_NOTHING };
	const struct places l = places(r, t->sub);

	panel_cut(p, &v.r);
	panel_rect(p, v.r, player_color(&v, THEME_BG2));
	title_show(&v, t, l.title);
	if (!t->idle && !t->sub)
		traffic_show(&v, t, l.group);
	for (uint32_t i = 0; i < (t->sub ? LIST_TITLE_COLUMNS : LIST_TITLE_VIEWS); i++)
		view_show(&v, t, i, (struct point){ l.group + at[t->sub][i], r.y0 + HEIGHT / 2 });
	if (!t->idle)
		search_show(&v, l.search);
	panel_cut(p, NULL);
	return v.clicked;
}

uint32_t list_title_palette_show(struct panel *p, struct rect r, bool open, bool tips)
{
	struct player_view v = { p, r, tips, LIST_TITLE_NOTHING };
	const struct rect tile = player_around((struct point){ r.x1 - 12.5f, r.y0 + 14 }, 18, 18);
	const struct panel_use use = player_react(&v, LIST_TITLE_PALETTE, tile);

	player_tip(&v, LIST_TITLE_PALETTE, "Show/Hide Playlist Palette");
	player_fill(&v, tile, 2, open ? player_color(&v, THEME_BLUE) : color_mix(player_color(&v, THEME_BTN), player_gray(&v, 0x3a3a3a), use.hover));
	sign_view(p, tile, LIST_TITLE_ART_ALL, player_color(&v, THEME_WHITE));
	return v.clicked;
}
