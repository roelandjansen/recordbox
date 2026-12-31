#include "track_info.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#define VALUES 171.0f			// where they begin
#define ROWS_TOP 134.0f
#define ROW_HEIGHT 24.0f

static const struct point LEFT = { 0, 0.5f }, MIDDLE = { 0.5f, 0.5f }, RIGHT = { 1, 0.5f };

static struct color gray(const struct panel *p, uint32_t rgb)
{
	return theme_gray(rgb, p->light);
}

static struct rect at_size(struct rect r, float x, float y, float w, float h)
{
	return (struct rect){ r.x0 + x, r.y0 + y, r.x0 + x + w, r.y0 + y + h };
}

static struct point middle_of(struct rect r)
{
	return (struct point){ (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2 };
}

static void write(struct panel *p, const struct panel_text *t, struct point at, struct point align, const char *s)
{
	panel_write(p, t, at, align, s, strlen(s));
}

//
// The Information window
//

// Two bent arrows, 12 x 16.
static void reload_draw(const struct paint *p, struct point c, struct color color)
{
	const struct point lower[] = { { c.x + 2.3f, c.y + 2 }, { c.x + 2.3f, c.y + 8 }, { c.x - 2.2f, c.y + 5 } };
	const struct point upper[] = { { c.x - 2.3f, c.y - 2 }, { c.x - 2.3f, c.y - 8 }, { c.x + 2.2f, c.y - 5 } };

	for (int n = 0; n < 2; n++) {
		struct point points[15];

		for (int i = 0; i < 15; i++) {
			const float angle = 3.14159265f * ((float)n - 0.25f + 0.8f * (float)i / 14);

			points[i] = (struct point){ c.x + 4.9f * cosf(angle), c.y + 4.9f * sinf(angle) };
		}
		paint_line(p, points, 15, 1.7f, color);
	}
	paint_polygon(p, lower, 3, color);
	paint_polygon(p, upper, 3, color);
}

enum track_info_done track_info_show(struct panel *p, struct rect r, uint32_t tab, bool tips)
{
	static const char *const NAMES[] = { "Summary", "Info", "Artwork" };
	const float x0 = r.x0 + 13.5f, gap = 3.75f;
	const float w = (r.x1 - 37 - x0 - 2 * gap) / 3;
	const struct point mark = { r.x1 - 17, r.y0 + 19 };
	enum track_info_done done = TRACK_INFO_NOTHING;

	panel_rect(p, r, panel_color(p, THEME_BG2));
	for (uint32_t i = 0; i < 3; i++) {
		const float x = x0 + (float)i * (w + gap);
		const struct rect at = { x, r.y0 + 8.5f, x + w, r.y0 + 29.5f };
		const struct panel_use use = panel_react(p, TRACK_INFO_SUMMARY + i, at, REACT_CLICK);
		const struct panel_text text = { PANEL_FONT, 14.25f, i == tab ? color_rgb(0x00021E) : panel_color(p, THEME_DIM) };

		panel_rect(p, at, i == tab ? panel_color(p, THEME_BLUE) : color_mix(gray(p, 0x323232), gray(p, 0x3A3A3A), use.hover));
		write(p, &text, middle_of(at), MIDDLE, NAMES[i]);
		if (use.clicked)
			done = (enum track_info_done)(TRACK_INFO_SUMMARY + i);
	}

	const struct panel_use use = panel_react(p, TRACK_INFO_RELOAD, (struct rect){ mark.x - 9, mark.y - 10, mark.x + 9, mark.y + 10 }, REACT_CLICK);
	const struct paint paint = panel_paint(p);

	reload_draw(&paint, mark, color_mix(gray(p, 0xDCDCDC), panel_color(p, THEME_WHITE), use.hover));
	if (tips)
		panel_tip(p, TRACK_INFO_RELOAD, "Reload Tags", 11);
	return use.clicked ? TRACK_INFO_RELOAD : done;
}

float track_summary_width(struct panel *p, const struct track_summary *s)
{
	const struct panel_text text = { PANEL_FONT, 14, COLOR_NONE };
	float widest = 0;

	for (uint32_t i = 0; i < TRACK_SUMMARY_ROWS; i++)
		if (s->rows[i].length)
			widest = fmaxf(widest, panel_width(p, &text, s->rows[i].text, s->rows[i].length));
	return VALUES + widest + 8;
}

struct rect track_summary_text(struct rect r, uint32_t which)
{
	const float y = r.y0 + 24 + 39 * (float)which;

	return (struct rect){ r.x0 + VALUES, y, r.x1, y + 18.5f };
}

static void artwork_show(struct panel *p, struct rect r, uint32_t picture)
{
	const struct paint paint = panel_paint(p);

	panel_rect(p, r, gray(p, 0x101010));
	if (picture) {
		panel_picture(p, picture, (struct rect){ r.x0 + 1, r.y0 + 1, r.x1 - 1, r.y1 - 1 }, color_white(255));
	} else {
		paint_circle(&paint, middle_of(r), 48.5f, gray(p, 0x1E1E1E));
		paint_circle(&paint, middle_of(r), 14, gray(p, 0x101010));
	}
	panel_outline(p, r, 1, gray(p, 0x4C4C4C));
}

uint32_t track_summary_show(struct panel *p, struct rect r, const struct track_summary *s)
{
	static const char *const TEXTS[TRACK_SUMMARY_TEXTS] = { "Track Title", "Artist", "Album" };
	static const char *const ROWS[TRACK_SUMMARY_ROWS] = { "Time", "File Type", "Size", "Date Created", "Sample Rate", "Bitrate", "DJ Play Count", "Location" };
	const struct color line = gray(p, 0x313131), label = gray(p, 0x878787), white = panel_color(p, THEME_WHITE);
	const struct panel_text small = { PANEL_FONT, 11.5f, label }, name = { PANEL_FONT, 12.5f, label };
	const struct panel_text large = { PANEL_FONT, 13.5f, white }, value = { PANEL_FONT, 14, white };
	const float left = r.x0 + 6.5f;
	uint32_t clicked = 0;

	artwork_show(p, at_size(r, 6.5f, 8, 111, 111), s->picture);
	for (uint32_t i = 0; i <= TRACK_SUMMARY_ROWS; i++) {
		const float y = r.y0 + ROWS_TOP + ROW_HEIGHT * (float)i;

		panel_rect(p, (struct rect){ left, y, r.x1, y + 1 }, line);
		if (i < TRACK_SUMMARY_ROWS)
			panel_rect(p, (struct rect){ r.x0 + VALUES - 4.5f, y + 3.5f, r.x0 + VALUES - 3.5f, y + 21.5f }, line);
	}
	for (uint32_t i = 0; i < TRACK_SUMMARY_TEXTS; i++) {
		const struct rect at = track_summary_text(r, i);

		if (i + 1 < TRACK_SUMMARY_TEXTS)
			panel_rect(p, (struct rect){ at.x0, at.y0 + 20.5f, at.x1, at.y0 + 21.5f }, line);
		if (s->typing != i + 1 && panel_react(p, i + 1, at, s->tracks ? REACT_CLICK : 0).clicked)
			clicked = i + 1;
	}
	for (uint32_t i = 0; i < TRACK_SUMMARY_TEXTS; i++) {
		const struct rect at = track_summary_text(r, i);

		write(p, &small, (struct point){ at.x0, at.y0 - 8.5f }, LEFT, TEXTS[i]);
		if (s->typing != i + 1 && s->texts[i].length)
			panel_write_in(p, &large, at, s->texts[i].text, s->texts[i].length);
	}

	// (Their texts are 1.5 below the middle.)
	for (uint32_t i = 0; i < TRACK_SUMMARY_ROWS; i++) {
		const float y = r.y0 + ROWS_TOP + ROW_HEIGHT * (float)i + 14;

		write(p, &name, (struct point){ left, y }, LEFT, ROWS[i]);
		if (s->rows[i].length)
			panel_write(p, &value, (struct point){ r.x0 + VALUES, y }, LEFT, s->rows[i].text, s->rows[i].length);
	}
	if (s->tracks > 1) {
		const struct panel_text note = { PANEL_FONT, 11, panel_color(p, THEME_DIM) };
		char text[40];

		snprintf(text, sizeof(text), "%u tracks selected", s->tracks);
		write(p, &note, (struct point){ left, r.y0 + ROWS_TOP + ROW_HEIGHT * TRACK_SUMMARY_ROWS + 14 }, LEFT, text);
	}
	return clicked;
}

//
// The Playlist Palette
//

struct rect palette_place(struct rect r, uint32_t slot)
{
	const float x = r.x0 + 96, w = fmaxf((r.x1 - 6 - x) / PALETTE_SLOTS, 40);

	return (struct rect){ x + w * (float)slot, r.y0 + 3, x + w * (float)(slot + 1) - 4, r.y1 - 3 };
}

static bool slot_show(struct panel *p, uint32_t i, struct rect r, const struct palette *a)
{
	static const char TIP[] = "You can assign a playlist to a palette. You can drag and drop a track to the playlist of the palette. ";
	const struct palette_slot *s = &a->slots[i];
	const struct panel_use use = panel_react(p, i, r, REACT_CLICK);
	const struct panel_text number = { PANEL_FONT_BOLD, 10, panel_color(p, THEME_DIM2) };
	const struct panel_text name = { PANEL_FONT, s->used ? 11.5f : 11, panel_color(p, s->used ? THEME_WHITE : THEME_DIM) };
	const struct panel_text count = { PANEL_FONT, 11, panel_color(p, THEME_WHITE) };
	const struct rect room = { r.x0 + 20, r.y0, r.x1 - 30, r.y1 };
	const float y = (r.y0 + r.y1) / 2;
	const struct paint paint = panel_paint(p);
	char digits[12];

	paint_rect(&paint, r, 2, s->shown ? panel_color(p, THEME_ROW_SEL) : color_mix(panel_color(p, THEME_BTN), gray(p, 0x3A3A3A), use.hover));
	snprintf(digits, sizeof(digits), "%u", i + 1);
	write(p, &number, (struct point){ r.x0 + 7, y }, LEFT, digits);
	if (s->used) {
		panel_write_in(p, &name, room, s->name.text, s->name.length);
		snprintf(digits, sizeof(digits), "%u", s->tracks);
		write(p, &count, (struct point){ r.x1 - 7, y }, RIGHT, digits);
	} else {
		panel_write_in(p, &name, room, "not assigned", 12);
	}
	if (a->takes && panel_mouse_in(p, r))
		paint_outline_inside(&paint, r, 2, 1.5f, panel_color(p, THEME_BLUE));
	if (a->tips)
		panel_tip(p, i, TIP, sizeof(TIP) - 1);
	return use.clicked;
}

uint32_t palette_show(struct panel *p, struct rect r, const struct palette *a)
{
	const struct panel_text title = { PANEL_FONT, 10.5f, panel_color(p, THEME_DIM2) };
	uint32_t clicked = 0;

	panel_rect(p, r, panel_color(p, THEME_BG2));
	write(p, &title, (struct point){ r.x0 + 8, (r.y0 + r.y1) / 2 }, LEFT, "Playlist Palette");
	for (uint32_t i = 0; i < PALETTE_SLOTS; i++)
		if (slot_show(p, i, palette_place(r, i), a))
			clicked = i + 1;
	return clicked;
}
