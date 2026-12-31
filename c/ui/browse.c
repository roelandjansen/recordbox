#include "browse.h"

#include <stdio.h>
#include <string.h>

#define HEIGHT 150
#define NAME 14
#define ROW 16
#define LEFT 6				// of all texts
#define GAP 4				// at the right of them

static const char *const NAMES[BROWSE_LISTS] = { "Genre", "Artist", "Album" };

static struct rect list_place(struct rect r, uint32_t list)
{
	const float w = (r.x1 - r.x0) / BROWSE_LISTS;

	return (struct rect){ r.x0 + w * (float)list, r.y0, r.x0 + w * (float)list + w, r.y1 };
}

float browse_height(void)
{
	return HEIGHT;
}

float browse_row_height(void)
{
	return ROW;
}

struct rect browse_place(struct rect r, uint32_t list)
{
	const struct rect l = list_place(r, list);

	return (struct rect){ l.x0 + 1, l.y0 + NAME, l.x1 - 1, l.y1 };
}

void browse_show(struct panel *p, struct rect r)
{
	const struct panel_text style = { PANEL_FONT, 11, panel_color(p, THEME_WHITE) };
	struct paint paint;

	panel_rect(p, r, panel_color(p, THEME_BG1));
	paint = panel_paint(p);
	for (uint32_t i = 0; i < BROWSE_LISTS; i++) {
		const struct rect l = list_place(r, i);

		if (i)
			paint_straight(&paint, (struct point){ l.x0, l.y0 }, (struct point){ l.x0, l.y1 }, 1, panel_color(p, THEME_BG));
		panel_rect(p, (struct rect){ l.x0, l.y0, l.x1, l.y0 + NAME }, panel_color(p, THEME_BG2));
	}
	for (uint32_t i = 0; i < BROWSE_LISTS; i++) {
		const struct rect l = list_place(r, i);

		panel_write_in(p, &style, (struct rect){ l.x0 + LEFT, l.y0, l.x1 - GAP, l.y0 + NAME }, NAMES[i], strlen(NAMES[i]));
	}
}

// The number shows in full, also after a name that has no room for all of it.
static void row_write(struct panel *p, struct rect r, const struct browse_row *row, const struct panel_text *style)
{
	char number[16];
	const size_t length = (size_t)snprintf(number, sizeof(number), " (%u)", (unsigned)row->tracks);
	const struct fx_text s = row->name;
	const float middle = (r.y0 + r.y1) / 2, wide = panel_width(p, style, number, length);
	const float room = r.x1 - GAP - wide - (r.x0 + LEFT);
	float x = r.x0 + LEFT;

	if (s.length && room > 0) {
		const float name = panel_width(p, style, s.text, s.length);

		panel_write_in(p, style, (struct rect){ x, r.y0, x + room, r.y1 }, s.text, s.length);
		x += name < room ? name : room;
	}
	panel_write(p, style, (struct point){ x, middle }, (struct point){ 0, 0.5f }, number, length);
}

uint32_t browse_rows_show(struct panel *p, struct rect r, const struct browse_row *rows, uint32_t count, uint32_t first)
{
	uint32_t clicked = UINT32_MAX;

	for (uint32_t i = 0; i < count; i++) {
		const struct rect at = { r.x0, r.y0 + ROW * (float)i, r.x1, r.y0 + ROW * (float)(i + 1) };
		const struct panel_use u = panel_react(p, first + i + 1, at, REACT_CLICK);

		if (u.clicked)
			clicked = first + i;
		if (rows[i].chosen)
			panel_rect(p, at, panel_color(p, THEME_BLUE));
		else if (u.hover > 0)
			panel_rect(p, at, color_fade(panel_color(p, THEME_BG2), u.hover));
	}
	for (uint32_t i = 0; i < count; i++) {
		const struct rect at = { r.x0, r.y0 + ROW * (float)i, r.x1, r.y0 + ROW * (float)(i + 1) };
		// The blue of a chosen one is the same in both appearances, and so is its text.
		const struct panel_text style = { PANEL_FONT, 11, rows[i].chosen ? theme_color(THEME_WHITE, false) : panel_color(p, THEME_TEXT) };

		row_write(p, at, &rows[i], &style);
	}
	return clicked;
}
