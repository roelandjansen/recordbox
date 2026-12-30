#include "table.h"

#include <math.h>
#include <string.h>

#define TOP 5				// above the title
#define TITLE 22
#define GAP 4				// below it
#define NAMES 13.5f

#define COLUMN(name, width, right) { { name, sizeof(name) - 1 }, width, right }

//
// The columns
//

static uint32_t copy(struct table_column *to, const struct table_column *from, size_t bytes)
{
	memcpy(to, from, bytes);
	return (uint32_t)(bytes / sizeof(*from));
}

uint32_t table_columns(enum table_kind kind, float width, struct table_column columns[TABLE_COLUMNS])
{
	float free;

	switch (kind) {
	case TABLE_AUTOMIX:
		free = fmaxf(width - 212, 120);
		return copy(columns, (struct table_column[]){ COLUMN("#", 34, true), COLUMN("", 22, false), COLUMN("Track Title", roundf(free * 0.6f), false),
			COLUMN("Artist", roundf(free * 0.4f), false), COLUMN("BPM", 56, true), COLUMN("Time", 48, true), COLUMN("Key", 40, false) },
			7 * sizeof(*columns));
	case TABLE_SAMPLES:
		free = fmaxf(width - 206, 300);
		return copy(columns, (struct table_column[]){ COLUMN("#", 34, true), COLUMN("", 26, false), COLUMN("Track Title", roundf(free * 0.4f), false),
			COLUMN("BPM", 70, true), COLUMN("Time", 60, true), COLUMN("Location", roundf(free * 0.6f), false) }, 6 * sizeof(*columns));
	case TABLE_SOURCE:
		free = fmaxf(width - 296, 300);
		return copy(columns, (struct table_column[]){ COLUMN("", 30, false), COLUMN("Track Title", free * 0.3f, false),
			COLUMN("Artist", free * 0.22f, false), COLUMN("Album", free * 0.2f, false), COLUMN("Genre", 120, false), COLUMN("BPM", 70, true),
			COLUMN("Time", 60, true), COLUMN("Location", free * 0.28f, false) }, 8 * sizeof(*columns));
	case TABLE_DEVICE:
		free = fmaxf(width - 256, 600);
		return copy(columns, (struct table_column[]){ COLUMN("Track Title", free * 0.22f, false), COLUMN("Artist", free * 0.15f, false),
			COLUMN("Album", free * 0.16f, false), COLUMN("Genre", free * 0.11f, false), COLUMN("BPM", 60, true), COLUMN("Key", 50, false),
			COLUMN("Time", 60, true), COLUMN("Rating", 70, false), COLUMN("File", free * 0.36f, false) }, 9 * sizeof(*columns));
	case TABLE_FILES:
		return copy(columns, (struct table_column[]){ COLUMN("Name", fminf(fmaxf(width - 256, 200), 600), false), COLUMN("Type", 60, false),
			COLUMN("Size", 80, true), COLUMN("In Collection", 100, false) }, 4 * sizeof(*columns));
	}
	return 0;
}

//
// The title and the names
//

float table_names_height(void)
{
	return NAMES;
}

struct rect table_place(struct rect r)
{
	return (struct rect){ r.x0, r.y0 + TOP + TITLE + GAP + NAMES, r.x1, r.y1 };
}

void table_names_show(struct panel *p, struct rect r, const struct table_column *columns, uint32_t count)
{
	const struct panel_text style = { PANEL_FONT, 11, panel_color(p, THEME_WHITE) };
	struct paint paint;
	float x = r.x0;

	panel_rect(p, r, panel_color(p, THEME_BG2));
	paint = panel_paint(p);
	for (uint32_t i = 0; i < count; i++) {
		x += columns[i].width;
		paint_straight(&paint, (struct point){ x - 0.5f, r.y0 + 1 }, (struct point){ x - 0.5f, r.y1 - 1 }, 1, panel_color(p, THEME_BG));
	}
	x = r.x0;
	for (uint32_t i = 0; i < count; i++) {
		const struct table_column *c = &columns[i];

		if (c->name.length && c->right)
			panel_write(p, &style, (struct point){ x + c->width - 6, (r.y0 + r.y1) / 2 }, (struct point){ 1, 0.5f }, c->name.text, c->name.length);
		else if (c->name.length)
			panel_write_in(p, &style, (struct rect){ x + 5, r.y0, x + c->width, r.y1 }, c->name.text, c->name.length);
		x += c->width;
	}
}

void table_head_show(struct panel *p, struct rect r, const struct table_head *t)
{
	const struct rect bar = { r.x0, r.y0 + TOP, r.x1, r.y0 + TOP + TITLE };
	const float top = bar.y1 + GAP;
	const struct panel_text title = { PANEL_FONT, 11.5f, panel_color(p, THEME_WHITE) };
	const struct panel_text empty = { PANEL_FONT, 12, panel_color(p, THEME_DIM) };
	const struct panel_text note = { PANEL_FONT, 11, empty.color };
	float room = t->room;

	panel_cut(p, &r);
	panel_rect(p, bar, panel_color(p, THEME_BG2));
	if (t->note.length) {
		panel_write(p, &note, (struct point){ bar.x1 - 12, (bar.y0 + bar.y1) / 2 }, (struct point){ 1, 0.5f }, t->note.text, t->note.length);
		room += panel_width(p, &note, t->note.text, t->note.length) + 12;
	}
	if (t->title.length)
		panel_write_in(p, &title, (struct rect){ bar.x0 + 10.5f, bar.y0, bar.x1 - room - 6, bar.y1 }, t->title.text, t->title.length);
	if (t->column_count)
		table_names_show(p, (struct rect){ r.x0, top, r.x1, top + NAMES }, t->columns, t->column_count);
	if (t->empty.length)
		panel_write(p, &empty, (struct point){ (r.x0 + r.x1) / 2, (top + r.y1) / 2 }, (struct point){ 0.5f, 0.5f }, t->empty.text, t->empty.length);
	panel_cut(p, NULL);
}

//
// The rows. First all that has no letters and then all texts, since each change between them is a part of the drawing.
//

static bool is_deck(enum table_sign s)
{
	return s >= TABLE_DECK_1 && s <= TABLE_DECK_2_PLAYS;
}

static void sign_show(struct panel *p, struct point at, enum table_sign sign, bool light)
{
	const struct color c = theme_color(THEME_TREE_ICON, light);
	const struct paint paint = panel_paint(p);
	const bool plays = sign == TABLE_DECK_1_PLAYS || sign == TABLE_DECK_2_PLAYS;

	switch (sign) {
	case TABLE_NONE:
		break;
	case TABLE_DECK_1:
	case TABLE_DECK_2:
	case TABLE_DECK_1_PLAYS:
	case TABLE_DECK_2_PLAYS:
		paint_rect(&paint, player_around(at, 13, 11), 1.5f, plays ? theme_color(THEME_BLUE, light) : theme_gray(0x505050, light));
		break;
	case TABLE_ONCE:
		paint_straight(&paint, (struct point){ at.x - 5, at.y }, (struct point){ at.x + 2, at.y }, 1.2f, c);
		paint_polygon(&paint, (struct point[]){ { at.x + 1, at.y - 3.5f }, { at.x + 5.5f, at.y }, { at.x + 1, at.y + 3.5f } }, 3, c);
		break;
	case TABLE_LOOP:
		paint_outline_inside(&paint, player_around(at, 11, 7), 3.5f, 1.2f, c);
		break;
	case TABLE_TICK:
		paint_line(&paint, (struct point[]){ { at.x - 4, at.y }, { at.x - 1, at.y + 3 }, { at.x + 4.5f, at.y - 3.5f } }, 3, 1.6f,
			theme_color(THEME_WHITE, light));
		break;
	}
}

static void cell_show(struct panel *p, struct rect r, bool right, const struct panel_text *style, struct fx_text s)
{
	if (!s.length)
		return;
	// Numbers can use all of their column.
	if (right && panel_width(p, style, s.text, s.length) <= r.x1 - 6 - r.x0)
		panel_write(p, style, (struct point){ r.x1 - 6, (r.y0 + r.y1) / 2 }, (struct point){ 1, 0.5f }, s.text, s.length);
	else
		panel_write_in(p, style, (struct rect){ r.x0 + (right ? 0 : 6), r.y0, r.x1 - 3, r.y1 }, s.text, s.length);
}

static void texts_show(struct panel *p, struct rect r, const struct table_rows *t, uint32_t row)
{
	const struct table_row *at = &t->rows[row];
	// The blue of a selected one is the same in both appearances, and so are its texts.
	const bool light = p->light && !at->selected;
	const struct panel_text style = { t->font, t->size, theme_color(at->missing ? THEME_OFF : THEME_TEXT, light) };
	const struct panel_text small = { PANEL_FONT_BOLD, 8, theme_color(THEME_WHITE, light) };
	float x = r.x0;

	for (uint32_t i = 0; i < t->column_count && x < r.x1; i++) {
		const struct rect cell = { x, r.y0, x + t->columns[i].width, r.y1 };

		if (i == t->sign_column && is_deck(at->sign))
			panel_write(p, &small, player_middle(cell), (struct point){ 0.5f, 0.5f }, at->sign == TABLE_DECK_1 || at->sign == TABLE_DECK_1_PLAYS ? "1" : "2", 1);
		cell_show(p, cell, t->columns[i].right, &style, t->cells[row * t->column_count + i]);
		x = cell.x1;
	}
}

static struct rect row_place(struct rect r, float height, uint32_t i)
{
	const float y = r.y0 + height * (float)i;

	return (struct rect){ r.x0, y, r.x1, y + height };
}

void table_rows_show(struct panel *p, struct rect r, const struct table_rows *t)
{
	float sign = r.x0;

	for (uint32_t i = 0; i < t->sign_column && i < t->column_count; i++)
		sign += t->columns[i].width;
	if (t->sign_column < t->column_count)
		sign += t->columns[t->sign_column].width / 2;
	for (uint32_t i = 0; i < t->count; i++) {
		const struct table_row *row = &t->rows[i];
		const struct rect at = row_place(r, t->height, i);
		float selected;

		panel_react(p, row->number, at, t->drag ? REACT_CLICK | REACT_DRAG : REACT_CLICK);
		selected = panel_ease(p, row->number, PANEL_EASE_SELECT, row->selected);
		panel_rect(p, at, color_mix(panel_color(p, row->number % 2 ? THEME_BG1 : THEME_BG2), panel_color(p, THEME_ROW_SEL), selected));
		sign_show(p, (struct point){ sign, (at.y0 + at.y1) / 2 }, row->sign, p->light && !row->selected);
	}
	for (uint32_t i = 0; i < t->count; i++)
		texts_show(p, row_place(r, t->height, i), t, i);
}
