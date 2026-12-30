#include "similar.h"

#include <math.h>
#include <string.h>

#include "icons.h"
#include "marks.h"

#define PI 3.14159265358979f
#define TOP 80				// three rows of 26 with lines between them
#define ROW 30
#define NAME 11.5f			// the size of the larger letters
#define SMALL 9.75f
#define STARS 5

struct rect similar_place(struct rect r)
{
	return (struct rect){ r.x0, r.y0 + TOP, r.x1, r.y1 };
}

float similar_row_height(void)
{
	return ROW;
}

//
// The signs
//

// An atom, 12 across.
static void sign_atom(const struct paint *p, struct point at, struct color c)
{
	struct point orbit[41];

	for (int k = 0; k < 3; k++) {
		const float turned = PI / 2 + (float)k * PI / 3;

		for (int i = 0; i < 41; i++) {
			const float a = (float)i / 40 * 2 * PI;
			const float x = 6 * cosf(a), y = 2.2f * sinf(a);

			orbit[i] = (struct point){ at.x + x * cosf(turned) - y * sinf(turned), at.y + x * sinf(turned) + y * cosf(turned) };
		}
		paint_line(p, orbit, 41, 1, c);
	}
	paint_circle(p, at, 1.1f, c);
}

// A note, 14 x 14, whose left top is `o`.
static void sign_note(const struct paint *p, struct point o, struct color c)
{
	paint_ellipse(p, (struct point){ o.x + 5.24f, o.y + 10.45f }, (struct point){ 2.16f, 2.15f }, c);
	paint_rect(p, (struct rect){ o.x + 5.95f, o.y + 1.4f, o.x + 7.39f, o.y + 10.38f }, 0, c);
	paint_polygon(p, (struct point[]){ { o.x + 7.39f, o.y + 1.4f }, { o.x + 10.85f, o.y + 3.67f }, { o.x + 10.09f, o.y + 4.83f }, { o.x + 6.67f, o.y + 2.59f } }, 4, c);
}

// A sheet with three rows, 12 x 13.
static void sign_sheet(const struct paint *p, struct point at, struct color c)
{
	const struct rect r = player_around(at, 12, 13);

	paint_outline_inside(p, r, 2, 1, c);
	for (int i = 0; i < 3; i++)
		paint_rect(p, (struct rect){ r.x0 + 3, r.y0 + 4 + 2 * (float)i, r.x0 + 9, r.y0 + 5 + 2 * (float)i }, 0, c);
}

//
// The top
//

// From x to `right`, in the middle of y.
static void name(const struct player_view *v, float x, float right, float y, struct fx_text s)
{
	const struct panel_text style = { PANEL_FONT, NAME, player_color(v, THEME_WHITE) };

	if (s.length)
		panel_write_in(v->p, &style, (struct rect){ x, y - 13, right, y + 13 }, s.text, s.length);
}

static void list_row(struct player_view *v, const struct similar *s)
{
	const float l = v->r.x0, t = v->r.y0, right = v->r.x1;
	const struct rect tile = { l + 11, t + 4, l + 29, t + 22 };
	const struct point gear = { right - 25.5f, t + 13 };
	const struct panel_use use = player_react(v, SIMILAR_LIST, (struct rect){ tile.x0, tile.y0, right - 62, tile.y1 });
	const struct color white = player_color(v, THEME_WHITE);
	struct paint paint;

	if (v->tips && s->what.length)
		panel_tip(v->p, SIMILAR_LIST, s->what.text, s->what.length);
	if (s->suggestion) {
		player_fill(v, player_around(player_middle(tile), 16, 16), 2, color_mix(player_gray(v, 0x323232), player_gray(v, 0x3e3e3e), use.hover));
		paint = panel_paint(v->p);
		sign_atom(&paint, player_middle(tile), white);
	} else {
		player_fill(v, tile, 2, color_mix(player_color(v, THEME_BTN), player_gray(v, 0x3a3a3a), use.hover));
		paint = panel_paint(v->p);
		icon_draw(&paint, tile, ICON_RELATED, white, player_color(v, THEME_BTN));
		player_react(v, SIMILAR_CRITERIA, player_around(gear, 20, 20));
		player_tip(v, SIMILAR_CRITERIA, "Customize the criteria");
		mark_gear(&paint, gear, 1, s->criteria_open ? player_color(v, THEME_BLUE) : white, player_color(v, THEME_BG2));
	}
	panel_rect(v->p, (struct rect){ right - 60, t, right - 59, t + 26 }, player_color(v, THEME_BG));
	name(v, l + 30.5f, right - 62, t + 13, s->name);
}

static void source_row(struct player_view *v, const struct similar *s)
{
	static const struct source {
		const char *label;
		float x;
		float width;
		const char *what;
	} sources[SIMILAR_SOURCES] = {
		{ "LIST", 10, 60, "\"Related tracks\" of the selected track in the track list is displayed." },
		{ "MASTER", 76, 60, "\"Related tracks\" of the tracks loaded on Master player is displayed." },
		{ "A", 142, 16, "\"Related tracks\" of the tracks loaded on Player A is displayed." },
		{ "B", 164, 16, "\"Related tracks\" of the tracks loaded on Player B is displayed." },
	};
	const float t = v->r.y0, right = v->r.x1;
	const struct panel_text style = { PANEL_FONT, NAME, COLOR_NONE };
	// The source is written near the right, or further to the left if its name needs that.
	const float least = v->r.x0 + (s->two ? 190 : 168);
	const float note = fminf(right - 78.5f, fmaxf(least, right - 21 - panel_width(v->p, &style, s->track.text, s->track.length)));
	const struct paint paint = panel_paint(v->p);

	for (uint32_t i = 0; i < (s->two ? SIMILAR_SOURCES : SIMILAR_FROM_B); i++) {
		const struct source *o = &sources[i];
		const struct rect r = { v->r.x0 + o->x, t + 32, v->r.x0 + o->x + o->width, t + 48 };
		const struct panel_use use = player_react(v, SIMILAR_SOURCE + i, r);

		player_tip(v, SIMILAR_SOURCE + i, o->what);
		paint_outline_inside(&paint, r, 2, 1, i == s->source ? player_color(v, THEME_BLUE)
			: color_mix(player_color(v, THEME_OFF), player_gray(v, 0x8c8c8c), use.hover));
	}
	sign_note(&paint, (struct point){ note, t + 33 }, player_color(v, THEME_WHITE));
	for (uint32_t i = 0; i < (s->two ? SIMILAR_SOURCES : SIMILAR_FROM_B); i++) {
		const struct source *o = &sources[i];
		const bool player = i >= SIMILAR_FROM_A;

		player_write(v, (struct point){ v->r.x0 + o->x + o->width / 2, t + 40.5f }, PANEL_FONT_BOLD, player ? SMALL : 9,
			player_color(v, player ? THEME_BLUE : THEME_WHITE), o->label, strlen(o->label));
	}
	name(v, note + 16.5f, right - 4, t + 40, s->track);
}

static void target_row(struct player_view *v, const struct similar *s)
{
	const float l = v->r.x0, t = v->r.y0;
	const struct rect tile = { l + 11, t + 58, l + 29, t + 76 };
	const struct panel_use target = player_react(v, SIMILAR_TARGET, (struct rect){ tile.x0, tile.y0, l + 160, tile.y1 });
	const struct panel_use shows = player_react(v, SIMILAR_SHOWS, (struct rect){ l + 164, t + 58, l + 250, t + 76 });
	struct paint paint;

	player_tip(v, SIMILAR_TARGET, "Select a search target list for \"Related tracks\"");
	player_fill(v, tile, 2, color_mix(player_color(v, THEME_BTN), player_gray(v, 0x3a3a3a), target.hover));
	for (int i = 0; i < 3; i++) {
		const float y = tile.y0 + 5 + 3.5f * (float)i;

		panel_rect(v->p, (struct rect){ tile.x0 + 4.5f, y - 1, tile.x0 + 13.5f, y + 1 }, player_gray(v, 0xc9c9c9));
	}
	paint = panel_paint(v->p);
	sign_sheet(&paint, (struct point){ l + 174, t + 67 }, color_mix(player_color(v, THEME_DIM), player_color(v, THEME_WHITE), shows.hover));
	name(v, l + 32.5f, l + 160, t + 67, s->target);
	name(v, l + 185, v->r.x1 - 4, t + 67, s->shows);
}

uint32_t similar_show(struct panel *p, struct rect r, const struct similar *s)
{
	struct player_view v = { p, r, s->tips, SIMILAR_NOTHING };

	panel_cut(p, &r);
	panel_rect(p, r, player_color(&v, THEME_BG2));
	panel_rect(p, (struct rect){ r.x0, r.y0 + 26, r.x1, r.y0 + 26 + 1 }, player_color(&v, THEME_BG));
	panel_rect(p, (struct rect){ r.x0, r.y0 + 53, r.x1, r.y0 + 53 + 1 }, player_color(&v, THEME_BG));
	panel_rect(p, similar_place(r), player_color(&v, THEME_BG));
	list_row(&v, s);
	source_row(&v, s);
	target_row(&v, s);
	panel_cut(p, NULL);
	return v.clicked;
}

//
// The rows. First their grounds, then the pictures, then stars and texts, since each change between them is a part of the
// drawing.
//

static struct rect row_place(struct rect r, uint32_t i)
{
	return (struct rect){ r.x0, r.y0 + ROW * (float)i, r.x1, r.y0 + ROW * (float)(i + 1) };
}

static struct rect art_place(struct rect r)
{
	return (struct rect){ r.x0, r.y0, r.x0 + ROW, r.y0 + ROW };
}

static void ground_show(struct panel *p, struct rect r, const struct similar_row *row)
{
	const bool light = p->light && !row->selected;
	const struct point middle = player_middle(art_place(r));
	struct paint paint;
	float selected;

	panel_react(p, row->number, r, REACT_CLICK | REACT_DRAG);
	selected = panel_ease(p, row->number, PANEL_EASE_SELECT, row->selected);
	panel_rect(p, r, color_mix(panel_color(p, row->number % 2 ? THEME_BG1 : THEME_BG2), panel_color(p, THEME_ROW_SEL), selected));
	if (row->picture)
		return;
	panel_rect(p, art_place(r), theme_gray(0x101010, light));
	paint = panel_paint(p);
	paint_circle(&paint, middle, 10, theme_gray(0x1e1e1e, light));
	paint_circle(&paint, middle, 2.6f, theme_gray(0x101010, light));
}

static void stars_show(struct panel *p, struct rect r, const struct similar_row *row)
{
	const bool light = p->light && !row->selected;
	const struct paint paint = panel_paint(p);

	for (uint32_t i = 0; i < STARS; i++)
		mark_star(&paint, (struct point){ r.x1 - 86 + 14 * (float)i, r.y0 + 22.25f }, i < row->stars,
			theme_color(i < row->stars ? THEME_WHITE : THEME_OFF, light));
}

static void line(struct panel *p, float x, float right, float y, float size, struct color c, struct fx_text s)
{
	const struct panel_text style = { PANEL_FONT, size, c };

	if (s.length)
		panel_write_in(p, &style, (struct rect){ x, y - 8, right, y + 8 }, s.text, s.length);
}

static void texts_show(struct panel *p, struct rect r, const struct similar_row *row)
{
	// The blue of a selected one is the same in both appearances, and so are its texts.
	const bool light = p->light && !row->selected;
	const struct color white = theme_color(THEME_WHITE, light);
	const struct panel_text small = { PANEL_FONT, SMALL, white };
	const float right = r.x1 - (row->key.length ? 58 : 8), y = r.y0 + 22.25f;

	line(p, r.x0 + 35.5f, r.x1 - 6, r.y0 + 8.5f, NAME, row->missing ? theme_color(THEME_DIM, light) : white, row->title);
	line(p, r.x0 + 35.5f, r.x1 - 108, r.y0 + 21.5f, SMALL, white, row->artist);
	if (row->value.length && panel_width(p, &small, row->value.text, row->value.length) > right - (r.x1 - 104))
		line(p, r.x1 - 104, right, y, SMALL, white, row->value);
	else if (row->value.length)
		panel_write(p, &small, (struct point){ right, y }, (struct point){ 1, 0.5f }, row->value.text, row->value.length);
	line(p, r.x1 - 47.5f, r.x1 - 2, y, SMALL, white, row->key);
}

void similar_rows_show(struct panel *p, struct rect r, const struct similar_row *rows, uint32_t count)
{
	for (uint32_t i = 0; i < count; i++)
		ground_show(p, row_place(r, i), &rows[i]);
	for (uint32_t i = 0; i < count; i++)
		if (rows[i].picture)
			panel_photo(p, rows[i].picture, art_place(row_place(r, i)), rows[i].tint);
	for (uint32_t i = 0; i < count; i++)
		if (rows[i].rated)
			stars_show(p, row_place(r, i), &rows[i]);
	for (uint32_t i = 0; i < count; i++)
		texts_show(p, row_place(r, i), &rows[i]);
}
