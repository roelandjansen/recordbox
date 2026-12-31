#include "midi.h"

#include <math.h>
#include <string.h>

#define HEAD_HEIGHT 28.0f
#define LEAST_WIDTH 50.0f
#define MOST_WIDTH 400.0f
#define EDGES 100u			// the controls of the edges of the columns
#define ROW_PARTS (MIDI_COLUMNS + 1)

static const struct point LEFT = { 0, 0.5f }, MIDDLE = { 0.5f, 0.5f };

static struct color gray(const struct panel *p, uint32_t rgb)
{
	return theme_gray(rgb, p->light);
}

// Its heights are those of JUCE, whose fonts are larger than their letters.
static struct panel_text letters(float height, struct color color)
{
	return (struct panel_text){ PANEL_FONT, height * 0.895f, color };
}

static struct rect at_size(struct rect r, float x, float y, float w, float h)
{
	return (struct rect){ r.x0 + x, r.y0 + y, r.x0 + x + w, r.y0 + y + h };
}

static struct point left_of(struct rect r, float in)
{
	return (struct point){ r.x0 + in, (r.y0 + r.y1) / 2 };
}

static struct point middle_of(struct rect r)
{
	return left_of(r, (r.x1 - r.x0) / 2);
}

//
// The window
//

// A dark one goes to white, a light one to black.
static struct color contrast(struct color c, float amount)
{
	const float to = c.r + c.g + c.b >= 384 ? 0 : 255;

	c.r = (uint8_t)roundf(c.r + (to - c.r) * amount);
	c.g = (uint8_t)roundf(c.g + (to - c.g) * amount);
	c.b = (uint8_t)roundf(c.b + (to - c.b) * amount);
	return c;
}

struct button {
	uint32_t id;
	struct rect r;
	uint32_t square;		// see paint_joined
	bool on;
	bool enabled;
	const char *name;
	const char *tip;
};

static bool button_show(struct panel *p, const struct button *b, bool tips)
{
	const struct panel_use use = panel_react(p, b->id, b->r, b->enabled ? REACT_CLICK : 0);
	const float dim = b->enabled ? 1 : 0.5f;
	const struct color ground = contrast(gray(p, b->on ? 0x808080 : 0x0A0A0A), 0.05f * use.hover + (0.2f - 0.05f * use.hover) * use.press);
	const struct panel_text text = letters(fminf((b->r.y1 - b->r.y0) * 0.6f, 16), color_dim(gray(p, 0xEDEDED), dim));
	const struct rect in = { b->r.x0 + 0.5f, b->r.y0 + 0.5f, b->r.x1 - 0.5f, b->r.y1 - 0.5f };
	const struct paint paint = panel_paint(p);

	paint_joined(&paint, in, 6, b->square, color_dim(ground, dim), 1, color_rgb(0));
	panel_write(p, &text, middle_of(b->r), MIDDLE, b->name, strlen(b->name));
	if (tips)
		panel_tip(p, b->id, b->tip, strlen(b->tip));
	return use.clicked;
}

// The field of a list, without its text.
static void list_box(struct panel *p, struct rect r, bool enabled)
{
	const float x = r.x1 - 30, y = (r.y0 + r.y1) / 2;
	const struct point arrow[] = { { x + 3, y - 2 }, { x + 10, y + 3 }, { x + 17, y - 2 } };
	const struct paint paint = panel_paint(p);

	paint_rect(&paint, r, 3, gray(p, 0x202020));
	paint_outline(&paint, (struct rect){ r.x0 + 0.5f, r.y0 + 0.5f, r.x1 - 0.5f, r.y1 - 0.5f }, 3, 1, color_rgb(0));
	paint_line(&paint, arrow, 3, 2, color_dim(panel_color(p, THEME_WHITE), enabled ? 0.9f : 0.2f));
}

static void list_text(struct panel *p, struct rect r, const struct fx_text *s, bool dim)
{
	const struct panel_text text = letters(fminf((r.y1 - r.y0) * 0.85f, 15), color_dim(gray(p, 0xEDEDED), dim ? 0.5f : 1));

	panel_write_in(p, &text, (struct rect){ r.x0 + 6, r.y0, r.x1 - 30, r.y1 }, s->text, s->length);
}

static uint32_t device_show(struct panel *p, struct rect r, const struct midi_window *w)
{
	static const char TITLE[] = "Connected device";
	static const char TIP[] = "Display devices connected to the computer that can set MIDI setting.\n"
				  "When multiple rekordbox dj supporting devices are connected, only one device will be displayed. \n"
				  "You can edit MIDI setting of the selected device.";
	const struct panel_text title = letters(15, panel_color(p, THEME_WHITE)), note = letters(13, color_rgb(0xE04848));
	const struct rect list = at_size(r, 16, 40, 208, 24);
	const struct panel_use use = panel_react(p, MIDI_DEVICE, list, w->live ? REACT_CLICK : 0);

	panel_write(p, &title, (struct point){ r.x0 + 37, r.y0 + 24 }, LEFT, TITLE, strlen(TITLE));
	list_box(p, list, w->live);
	list_text(p, list, &w->device, w->none || !w->live);
	if (w->tips)
		panel_tip(p, MIDI_DEVICE, TIP, strlen(TIP));
	if (w->note.length)
		panel_write_lines(p, &note, at_size(r, 240, 36, 566, 32), w->note.text, w->note.length);
	return use.clicked ? MIDI_DEVICE : MIDI_NOTHING;
}

static uint32_t tabs_show(struct panel *p, struct rect r, const struct midi_window *w)
{
	uint32_t clicked = MIDI_NOTHING;
	float x = 8;

	for (uint32_t i = 0; i < w->tab_count; i++) {
		const struct fx_text *name = &w->tabs[i];
		const struct panel_text wide = letters(18, panel_color(p, THEME_WHITE));
		const float width = roundf(fminf(fmaxf(panel_width(p, &wide, name->text, name->length) - 2, 60), 240));
		const struct rect tab = at_size(r, x, 72, width, 30);
		const struct panel_use use = panel_react(p, MIDI_TAB + i, tab, REACT_CLICK);
		const struct panel_text text = letters(15, color_dim(panel_color(p, THEME_WHITE), 0.8f + 0.2f * use.hover));
		const struct paint paint = panel_paint(p);

		if (i == w->tab)
			panel_rect(p, tab, gray(p, 0x555555));
		else
			paint_gradient(&paint, tab, gray(p, 0x4D4D4D), gray(p, 0x717171));
		panel_write(p, &text, middle_of(tab), MIDDLE, name->text, name->length);
		if (use.clicked)
			clicked = MIDI_TAB + i;
		x += width + 1;
	}
	return clicked;
}

uint32_t midi_window_show(struct panel *p, struct rect r, const struct midi_window *w)
{
	const bool on = w->live && w->has_device;
	const float y = MIDI_HEIGHT - 33;
	const struct button buttons[] = {
		{ MIDI_DEFAULT, at_size(r, MIDI_WIDTH - 184, 40, 150, 24), 0, false, on, "DEFAULT",
			"Reset MIDI setting of the selected equipment back to default." },
		{ MIDI_LEARN, at_size(r, 16, y, 150, 24), 0, w->learns, on, "LEARN",
			"Click to enter the MIDI LEARN standby mode. \nUsing a MIDI controller, you can operate selected feature." },
		{ MIDI_ADD, at_size(r, 176, y, 150, 24), PAINT_RIGHT, false, on, "ADD", "Add functions that can be selected for MIDI LEARN" },
		{ MIDI_DUPLICATE, at_size(r, 328, y, 150, 24), PAINT_LEFT | PAINT_RIGHT, false, on && w->has_row, "DUPLICATE", "Duplicate the selected item" },
		{ MIDI_DELETE, at_size(r, 480, y, 150, 24), PAINT_LEFT, false, on && w->has_row, "DELETE", "Delete the selected item" },
		{ MIDI_IMPORT, at_size(r, MIDI_WIDTH - 336, y, 150, 24), PAINT_RIGHT, false, on, "IMPORT", "Import MIDI setting file" },
		{ MIDI_EXPORT, at_size(r, MIDI_WIDTH - 184, y, 150, 24), PAINT_LEFT, false, on, "EXPORT", "Export MIDI setting file" },
	};
	const struct rect frame = at_size(r, 8, 102, MIDI_WIDTH - 18, MIDI_HEIGHT - 147);
	uint32_t clicked, tab;

	panel_rect(p, r, gray(p, 0));
	clicked = device_show(p, r, w);
	tab = tabs_show(p, r, w);
	panel_rect(p, frame, color_rgb(0x8E989B));
	panel_rect(p, (struct rect){ frame.x0 + 1, frame.y0 + 1, frame.x1 - 1, frame.y1 - 1 }, gray(p, 0x1B1B1E));
	for (size_t i = 0; i < sizeof(buttons) / sizeof(buttons[0]); i++)
		if (button_show(p, &buttons[i], w->tips))
			clicked = buttons[i].id;
	return tab ? tab : clicked;
}

struct rect midi_heads_place(struct rect r)
{
	return at_size(r, 9, 103, MIDI_WIDTH - 20, HEAD_HEIGHT);
}

struct rect midi_rows_place(struct rect r)
{
	return at_size(r, 9, 103 + HEAD_HEIGHT, MIDI_WIDTH - 20, MIDI_HEIGHT - 149 - HEAD_HEIGHT);
}

//
// The table
//

struct midi_heads_done midi_heads_show(struct panel *p, struct rect r, const struct midi_heads *h)
{
	static const char *const NAMES[MIDI_COLUMNS] = { "Function", "Deck", "MIDI IN", "Type", "MIDI OUT", "Comment" };
	const struct panel_text text = letters(13, gray(p, 0xC0C0C0));
	struct midi_heads_done done = { 0 };
	float x = r.x0;

	panel_rect(p, r, gray(p, 0x242428));
	for (uint32_t i = 0; i < MIDI_COLUMNS; i++) {
		const struct rect head = { x, r.y0, x + h->widths[i], r.y1 };
		const struct panel_use use = panel_react(p, i, head, h->live ? REACT_CLICK : 0);
		const bool sorted = h->sorted == i + 1;

		panel_rect(p, (struct rect){ head.x1 - 1, head.y1 - 18, head.x1, head.y1 }, gray(p, 0x404042));
		panel_write_in(p, &text, (struct rect){ x + 4, r.y0, head.x1 - (sorted ? 18 : 2), r.y1 }, NAMES[i], strlen(NAMES[i]));
		if (sorted) {
			const struct point c = { head.x1 - 12, (r.y0 + r.y1) / 2 };
			const float up = h->up ? -2.5f : 2.5f;
			const struct point points[] = { { c.x - 4, c.y - up }, { c.x + 4, c.y - up }, { c.x, c.y + up } };
			const struct paint paint = panel_paint(p);

			paint_polygon(&paint, points, 3, text.color);
		}
		if (use.clicked)
			done = (struct midi_heads_done){ MIDI_HEADS_SORT, i, 0 };
		x = head.x1;
	}

	// The edge at the right of each can be pulled. (They are over the next one.)
	x = r.x0;
	for (uint32_t i = 0; i < MIDI_COLUMNS; i++) {
		x += h->widths[i];

		const struct panel_use use = panel_react(p, EDGES + i, (struct rect){ x - 3.5f, r.y0, x + 2.5f, r.y1 }, h->live ? REACT_DRAG : 0);

		if (use.dragged && use.moved.x != 0)
			done = (struct midi_heads_done){ MIDI_HEADS_WIDTH, i, fminf(fmaxf(h->widths[i] + use.moved.x, LEAST_WIDTH), MOST_WIDTH) };
	}
	return done;
}

uint32_t midi_cell_control(uint32_t number, uint32_t column)
{
	return number * ROW_PARTS + column;
}

struct rect midi_cell(struct rect r, const float widths[MIDI_COLUMNS], uint32_t column)
{
	float x = r.x0;

	for (uint32_t i = 0; i < column; i++)
		x += widths[i];
	return (struct rect){ x, r.y0, x + widths[column], r.y0 + MIDI_ROW_HEIGHT };
}

static bool can_type(uint32_t column)
{
	return column == MIDI_IN || column == MIDI_OUT || column == MIDI_COMMENT;
}

static bool is_list(uint32_t column)
{
	return column == MIDI_DECK || column == MIDI_TYPE;
}

static struct rect row_at(struct rect r, uint32_t i)
{
	return at_size(r, 0, MIDI_ROW_HEIGHT * (float)i, r.x1 - r.x0, MIDI_ROW_HEIGHT);
}

// The field of a list in a cell.
static struct rect inner(struct rect cell)
{
	return (struct rect){ cell.x0 + 1, cell.y0 + 1, cell.x1 - 1, cell.y1 - 1 };
}

struct midi_rows_done midi_rows_show(struct panel *p, struct rect r, const struct midi_rows *t)
{
	const struct panel_text text = letters(18, panel_color(p, THEME_WHITE));
	struct midi_rows_done done = { 0 };

	for (uint32_t i = 0; i < t->count; i++) {
		const struct midi_row *m = &t->rows[i];
		const struct rect row = row_at(r, i);

		panel_rect(p, row, m->chosen ? color_rgb(0x352A79) : gray(p, m->number % 2 ? 0x131314 : 0x0A0A0B));
		if (panel_react(p, midi_cell_control(m->number, MIDI_COLUMNS), row, t->live ? REACT_CLICK : 0).clicked)
			done = (struct midi_rows_done){ i + 1, MIDI_COLUMNS, false };
		for (uint32_t n = 0; n < MIDI_COLUMNS; n++) {
			const struct rect cell = midi_cell(row, t->widths, n);
			const bool list = is_list(n), on = t->live && (list ? m->lists[n] : can_type(n));

			panel_rect(p, (struct rect){ cell.x1 - 1, cell.y0, cell.x1, cell.y1 }, color_dim(panel_color(p, THEME_WHITE), 0.2f));
			if (list)
				list_box(p, inner(cell), on);
			if (m->typing == n + 1 || !(list || on))
				continue;

			const struct panel_use use = panel_react(p, midi_cell_control(m->number, n), list ? inner(cell) : cell, on ? REACT_CLICK : 0);

			if (use.clicked || use.double_clicked)
				done = (struct midi_rows_done){ i + 1, n, use.double_clicked };
		}
	}

	// (The texts last, as a part of the panel is either colours or letters.)
	for (uint32_t i = 0; i < t->count; i++)
		for (uint32_t n = 0; n < MIDI_COLUMNS; n++) {
			const struct midi_row *m = &t->rows[i];
			const struct fx_text *s = &m->cells[n];
			const struct rect cell = midi_cell(row_at(r, i), t->widths, n);

			if (is_list(n))
				list_text(p, inner(cell), s, !(t->live && m->lists[n]));
			else if (s->length && m->typing != n + 1)
				panel_write_in(p, &text, (struct rect){ cell.x0 + 2, cell.y0, cell.x1 - 1, cell.y1 }, s->text, s->length);
		}
	return done;
}

//
// Its lists
//

uint32_t midi_items_show(struct panel *p, struct rect r, const struct midi_item *items, uint32_t count)
{
	uint32_t clicked = 0;

	for (uint32_t i = 0; i < count; i++) {
		const struct rect row = row_at(r, i);
		const struct panel_use use = panel_react(p, i, row, items[i].off ? 0 : REACT_CLICK);
		const struct point c = { row.x1 - 10, (row.y0 + row.y1) / 2 };
		const struct point points[] = { { c.x - 3, c.y - 4 }, { c.x + 3, c.y }, { c.x - 3, c.y + 4 } };
		const struct paint paint = panel_paint(p);

		if (use.hover > 0 && !items[i].off)
			panel_rect(p, row, color_fade(gray(p, 0x555555), use.hover));
		if (items[i].opens)
			paint_polygon(&paint, points, 3, gray(p, 0xEDEDED));
		if (use.clicked)
			clicked = i + 1;
	}
	for (uint32_t i = 0; i < count; i++) {
		const struct panel_text text = letters(15, color_dim(gray(p, 0xEDEDED), items[i].off ? 0.5f : 1));

		panel_write(p, &text, left_of(row_at(r, i), items[i].inside ? 24 : 10), LEFT, items[i].name.text, items[i].name.length);
	}
	return clicked;
}
