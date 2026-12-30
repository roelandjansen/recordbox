#include "automix.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

#define BAR 26				// the row with the buttons
#define GAP 4				// below it
#define NAMES 13.5f			// of the columns

enum column {
	NUMBER,
	DECK,
	TITLE,
	ARTIST,
	BPM,
	TIME,
	KEY,
	COLUMNS
};

struct columns {
	float x[COLUMNS + 1];
};

static struct columns columns_of(struct rect r)
{
	const float free = fmaxf(r.x1 - r.x0 - 212, 120);
	const float widths[COLUMNS] = { 34, 22, roundf(free * 0.6f), roundf(free * 0.4f), 56, 48, 40 };
	struct columns c = { { r.x0 } };

	for (int i = 0; i < COLUMNS; i++)
		c.x[i + 1] = c.x[i] + widths[i];
	return c;
}

static bool at_right(enum column c)
{
	return c == NUMBER || c == BPM || c == TIME;
}

struct rect automix_place(struct rect r)
{
	return (struct rect){ r.x0, r.y0 + BAR + GAP + NAMES, r.x1, r.y1 };
}

//
// The signs of the buttons
//

static struct point off(struct point o, float x, float y)
{
	return (struct point){ o.x + x, o.y + y };
}

static struct rect box(struct point o, float x0, float y0, float x1, float y1)
{
	return (struct rect){ o.x + x0, o.y + y0, o.x + x1, o.y + y1 };
}

// Two loops and the head of an arrow in a ring, 22 across.
static void sign_start(const struct paint *p, struct point o, struct color ring, struct color c)
{
	paint_disc(p, off(o, 11, 11), 10.5f, COLOR_NONE, 1, ring);
	paint_disc(p, off(o, 7.25f, 11), 2.3f, COLOR_NONE, 1.8f, c);
	paint_disc(p, off(o, 11.9f, 11), 2.3f, COLOR_NONE, 1.8f, c);
	paint_polygon(p, (struct point[]){ off(o, 12.56f, 5.01f), off(o, 18.99f, 11), off(o, 12.56f, 16.99f) }, 3, c);
}

// A list with a cross at its corner, 17 x 16.
static void sign_clear(const struct paint *p, struct point o, struct color c, struct color back)
{
	paint_rect(p, box(o, 0, 4, 13, 16), 0, c);
	for (float y = 6; y <= 12; y += 3) {
		paint_rect(p, box(o, 2, y, 4, y + 2), 0, back);
		paint_rect(p, box(o, 5, y, 11, y + 2), 0, back);
	}
	paint_circle(p, off(o, 12, 5), 5.6f, back);
	paint_circle(p, off(o, 12, 5), 5, c);
	paint_straight(p, off(o, 9.5f, 2.5f), off(o, 14.5f, 7.5f), 1.4f, back);
	paint_straight(p, off(o, 14.5f, 2.5f), off(o, 9.5f, 7.5f), 1.4f, back);
}

// A disk, 13 x 13.
static void sign_save(const struct paint *p, struct point o, struct color c, struct color back)
{
	paint_polygon(p, (struct point[]){ o, off(o, 11, 0), off(o, 13, 2.7f), off(o, 13, 13), off(o, 0, 13) }, 5, c);
	paint_rect(p, box(o, 2, 0, 11, 5), 0, back);
	paint_rect(p, box(o, 6, 0, 9, 3), 0, c);
	paint_rect(p, box(o, 2, 7, 11, 11), 0, back);
}

//
// Its top
//

static void button(struct player_view *v, enum automix_control id, struct point o)
{
	static const char *const tips[] = {
		[AUTOMIX_CLEAR] = "Clear Automix playlist",
		[AUTOMIX_SAVE] = "Save Automix playlist",
		[AUTOMIX_SETTINGS] = "Change Automix settings",
	};
	const struct color back = player_color(v, THEME_BG2);
	const struct panel_use a = player_react(v, id, box(o, 0, 0, 20, 20));
	const struct color c = color_mix(player_gray(v, 0x969696), player_color(v, THEME_WHITE), a.hover);
	const struct paint paint = panel_paint(v->p);

	if (id == AUTOMIX_CLEAR)
		sign_clear(&paint, off(o, 1.5f, 2), c, back);
	else if (id == AUTOMIX_SAVE)
		sign_save(&paint, off(o, 3.5f, 3.5f), c, back);
	else
		mark_gear(&paint, off(o, 10, 10), 1, c, back);
	player_tip(v, id, tips[id]);
}

static void bar(struct player_view *v, struct rect r, const struct automix *m)
{
	const struct panel_text style = { PANEL_FONT, 11.5f, player_color(v, THEME_WHITE) };
	const float wide = r.x1 - r.x0;
	struct color ring = player_gray(v, 0x4b4b4b);
	struct color sign = player_gray(v, 0x969696);
	struct paint paint;
	char title[64];
	float room;
	float x;

	panel_rect(v->p, r, player_color(v, THEME_BG2));
	snprintf(title, sizeof(title), "Automix (%u %s) ", (unsigned)m->count, m->count == 1 ? "Track" : "Tracks");
	room = fminf(panel_width(v->p, &style, title, strlen(title)), fmaxf(wide - 200, 40));
	x = r.x0 + fmaxf(wide - 168, room + 17);
	panel_rect(v->p, (struct rect){ x - 20, r.y0, x - 19, r.y1 }, player_color(v, THEME_BG));
	panel_rect(v->p, (struct rect){ x + 40, r.y0, x + 41, r.y1 }, player_color(v, THEME_BG));

	player_react(v, AUTOMIX_START, box((struct point){ x, r.y0 + 2 }, 0, 0, 22, 22));
	player_tip(v, AUTOMIX_START, "Start or stop Automix");
	if (m->running)
		ring = sign = player_color(v, THEME_BEAT_BLUE);
	paint = panel_paint(v->p);
	sign_start(&paint, (struct point){ x, r.y0 + 2 }, ring, sign);
	button(v, AUTOMIX_CLEAR, (struct point){ x + 60, r.y0 + 3 });
	button(v, AUTOMIX_SAVE, (struct point){ x + 100, r.y0 + 3 });
	button(v, AUTOMIX_SETTINGS, (struct point){ x + 140, r.y0 + 3 });
	panel_write_in(v->p, &style, (struct rect){ r.x0 + 10, r.y0, r.x0 + 10.1f + room, r.y1 }, title, strlen(title));
}

static void names(const struct player_view *v, struct rect r)
{
	static const char *const texts[COLUMNS] = { "#", "", "Track Title", "Artist", "BPM", "Time", "Key" };
	const struct panel_text style = { PANEL_FONT, 11, player_color(v, THEME_WHITE) };
	const struct columns c = columns_of(r);
	const float y = (r.y0 + r.y1) / 2;
	struct paint paint;

	panel_rect(v->p, r, player_color(v, THEME_BG2));
	paint = panel_paint(v->p);
	for (int i = 0; i < COLUMNS; i++)
		paint_straight(&paint, (struct point){ c.x[i + 1] - 0.5f, r.y0 + 1 }, (struct point){ c.x[i + 1] - 0.5f, r.y1 - 1 }, 1, player_color(v, THEME_BG));
	for (int i = 0; i < COLUMNS; i++) {
		const bool right = at_right((enum column)i);

		if (texts[i][0])
			panel_write(v->p, &style, (struct point){ right ? c.x[i + 1] - 6 : c.x[i] + 5, y }, (struct point){ right ? 1 : 0, 0.5f }, texts[i], strlen(texts[i]));
	}
}

uint32_t automix_show(struct panel *p, struct rect r, const struct automix *m)
{
	static const char empty[] = "Drag and drop the playlist from Tree View";
	struct player_view v = { p, r, m->tips, AUTOMIX_NOTHING };
	const float top = r.y0 + BAR + GAP;

	panel_cut(p, &r);
	panel_rect(p, r, player_color(&v, THEME_BG));
	bar(&v, (struct rect){ r.x0, r.y0, r.x1, r.y0 + BAR }, m);
	names(&v, (struct rect){ r.x0, top, r.x1, top + NAMES });
	if (!m->count)
		player_write(&v, (struct point){ (r.x0 + r.x1) / 2, (top + r.y1) / 2 }, PANEL_FONT, 12, player_color(&v, THEME_DIM), empty, sizeof(empty) - 1);
	panel_cut(p, NULL);
	return v.clicked;
}

//
// Its rows. First all grounds and then all texts, since each change between them is a part of the drawing.
//

static struct rect badge(const struct columns *c, struct rect r)
{
	return player_around((struct point){ (c->x[DECK] + c->x[DECK + 1]) / 2, (r.y0 + r.y1) / 2 }, 13, 11);
}

static void cell(struct panel *p, const struct columns *c, enum column i, struct rect r, const struct panel_text *style, struct fx_text s)
{
	const float left = c->x[i];
	const float right = c->x[i + 1];

	if (!s.length)
		return;
	// Numbers can use all of their column.
	if (at_right(i) && panel_width(p, style, s.text, s.length) <= right - 6 - left)
		panel_write(p, style, (struct point){ right - 6, (r.y0 + r.y1) / 2 }, (struct point){ 1, 0.5f }, s.text, s.length);
	else
		panel_write_in(p, style, (struct rect){ left + (at_right(i) ? 0 : 6), r.y0, right - 3, r.y1 }, s.text, s.length);
}

static void row_texts(struct panel *p, const struct columns *c, struct rect r, const struct automix_rows *m, const struct automix_row *row)
{
	// The blue of a selected one is the same in both appearances, and so are its texts.
	const bool light = p->light && !row->selected;
	const struct panel_text style = { m->font, m->size, theme_color(row->missing ? THEME_OFF : THEME_TEXT, light) };
	const struct panel_text small = { PANEL_FONT_BOLD, 8, theme_color(THEME_WHITE, light) };
	char number[12];

	snprintf(number, sizeof(number), "%u", (unsigned)row->number);
	cell(p, c, NUMBER, r, &style, fx_word(number));
	cell(p, c, TITLE, r, &style, row->title);
	cell(p, c, ARTIST, r, &style, row->artist);
	cell(p, c, BPM, r, &style, row->bpm);
	cell(p, c, TIME, r, &style, row->time);
	cell(p, c, KEY, r, &style, row->key);
	if (row->deck) {
		snprintf(number, sizeof(number), "%u", (unsigned)row->deck);
		panel_write(p, &small, player_middle(badge(c, r)), (struct point){ 0.5f, 0.5f }, number, strlen(number));
	}
}

static struct rect row_place(struct rect r, float height, uint32_t i)
{
	const float y = r.y0 + height * (float)i;

	return (struct rect){ r.x0, y, r.x1, y + height };
}

void automix_rows_show(struct panel *p, struct rect r, const struct automix_rows *m)
{
	const struct columns c = columns_of(r);

	for (uint32_t i = 0; i < m->count; i++) {
		const struct automix_row *row = &m->rows[i];
		const struct rect at = row_place(r, m->height, i);

		panel_react(p, row->number, at, REACT_CLICK);
		panel_rect(p, at, panel_color(p, row->selected ? THEME_ROW_SEL : row->number % 2 ? THEME_BG1 : THEME_BG2));
		if (row->deck) {
			const struct paint paint = panel_paint(p);
			const bool light = p->light && !row->selected;

			paint_rect(&paint, badge(&c, at), 1.5f, row->plays ? theme_color(THEME_BLUE, light) : theme_gray(0x505050, light));
		}
	}
	for (uint32_t i = 0; i < m->count; i++)
		row_texts(p, &c, row_place(r, m->height, i), m, &m->rows[i]);
}
