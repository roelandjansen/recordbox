#include "managers.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#define COLUMN 120.0f			// each of the missing files but the last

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

// The face of a button: at rest, under the mouse, and pressed.
static struct color face(const struct panel *p, const struct panel_use *use, uint32_t rest, uint32_t over, uint32_t down)
{
	return color_mix(color_mix(gray(p, rest), gray(p, over), use->hover), gray(p, down), use->press);
}

static struct color button_text(const struct panel *p, bool enabled)
{
	return gray(p, enabled ? 0xC8C8C8 : 0x787878);
}

//
// Duplicated files
//

static bool wide_button(struct panel *p, uint32_t id, struct rect r, const char *name, bool enabled)
{
	const struct panel_use use = panel_react(p, id, r, enabled ? REACT_CLICK : 0);
	const struct panel_text text = { PANEL_FONT, 13, button_text(p, enabled) };
	const struct paint paint = panel_paint(p);

	paint_rect(&paint, r, 2, gray(p, 0x141414));
	paint_rect(&paint, (struct rect){ r.x0 + 1, r.y0 + 1, r.x1 - 1, r.y1 - 1 }, 1.5f, face(p, &use, 0x3C3C3C, 0x4A4A4A, 0x2E2E2E));
	write(p, &text, middle_of(r), MIDDLE, name);
	return use.clicked;
}

struct rect duplicates_list(struct rect r, bool merge)
{
	return (struct rect){ r.x0 + 20, r.y0 + (merge ? 80 : 20), r.x1 - 20, r.y1 - 80 };
}

enum duplicates_done duplicates_show(struct panel *p, struct rect r, const struct duplicates *d)
{
	const struct panel_text text = { PANEL_FONT, 16, panel_color(p, THEME_WHITE) };
	const float y = r.y1 - r.y0 - 42;
	enum duplicates_done done = DUPLICATES_NOTHING;
	char tracks[32];

	snprintf(tracks, sizeof(tracks), "%u Track%s", d->tracks, d->tracks == 1 ? "" : "s");
	panel_rect(p, r, gray(p, 0x191919));
	panel_rect(p, duplicates_list(r, false), panel_color(p, THEME_BG));
	write(p, &text, (struct point){ r.x0 + 20, r.y1 - 61 }, LEFT, tracks);
	if (wide_button(p, DUPLICATES_DELETE, at_size(r, 20, y, 80, 32), "Delete", d->chosen > 0 && !d->waits))
		done = DUPLICATES_DELETE;
	if (wide_button(p, DUPLICATES_MERGE, at_size(r, 120, y, 200, 32), "Merge Duplicate Files", d->chosen > 1 && !d->waits))
		done = DUPLICATES_MERGE;
	if (wide_button(p, DUPLICATES_OK, at_size(r, r.x1 - r.x0 - 100, y, 80, 32), "OK", !d->waits))
		done = DUPLICATES_OK;
	return done;
}

enum duplicates_done duplicates_merge_show(struct panel *p, struct rect r, bool chosen)
{
	const struct panel_text text = { PANEL_FONT, 16, panel_color(p, THEME_WHITE) };
	const float x = (r.x1 - r.x0) / 2, y = r.y1 - r.y0 - 70;
	enum duplicates_done done = DUPLICATES_NOTHING;

	panel_rect(p, r, gray(p, 0x191919));
	panel_rect(p, duplicates_list(r, true), panel_color(p, THEME_BG));
	write(p, &text, (struct point){ r.x0 + x, r.y0 + 30 }, MIDDLE, "Selected files will be merged.");
	write(p, &text, (struct point){ r.x0 + x, r.y0 + 50 }, MIDDLE, "Please select a representative file as the merge destination.");
	if (wide_button(p, DUPLICATES_CANCEL, at_size(r, x - 90, y, 80, 32), "Cancel", true))
		done = DUPLICATES_CANCEL;
	if (wide_button(p, DUPLICATES_MERGE, at_size(r, x + 10, y, 80, 32), "Merge", chosen))
		done = DUPLICATES_MERGE;
	return done;
}

void duplicates_heads_show(struct panel *p, struct rect r, const struct fx_text *names, const float *widths, uint32_t count)
{
	const struct panel_text text = { PANEL_FONT, 11.5f, panel_color(p, THEME_DIM) };
	float x = r.x0;

	panel_rect(p, r, gray(p, 0x1A1A1A));
	for (uint32_t i = 0; i < count; i++) {
		x += widths[i];
		panel_rect(p, (struct rect){ x - 1, r.y0, x, r.y1 }, panel_color(p, THEME_BG));
	}
	x = r.x0;
	for (uint32_t i = 0; i < count; i++) {
		if (names[i].length)
			panel_write_in(p, &text, (struct rect){ x + 6, r.y0, x + widths[i] - 1, r.y1 }, names[i].text, names[i].length);
		x += widths[i];
	}
}

void duplicates_path(const struct paint *p, struct point at, bool light)
{
	const float x = at.x - 5, y = at.y - 8;
	const struct point up[] = { { x + 5.092f, y }, { x + 10, y + 5.998f }, { x + 7.817f, y + 5.998f }, { x + 5.089f, y + 2.79f },
		{ x + 2.367f, y + 5.998f }, { x, y + 5.998f } };
	const struct point down[] = { { x + 4.908f, y + 16 }, { x, y + 10.001f }, { x + 2.183f, y + 10.001f }, { x + 4.911f, y + 13.21f },
		{ x + 7.633f, y + 10.001f }, { x + 10, y + 10.001f } };

	// (They bend inwards, but all of each can be seen from its first point, which is enough here.)
	paint_polygon(p, up, 6, theme_gray(0x646464, light));
	paint_polygon(p, down, 6, theme_gray(0x646464, light));
}

//
// Missing files
//

static const float MISSING_FONT = 14;

static bool missing_button(struct panel *p, uint32_t id, struct rect r, const char *name, bool enabled)
{
	const struct panel_use use = panel_react(p, id, r, enabled ? REACT_CLICK : 0);
	const struct panel_text text = { PANEL_FONT, MISSING_FONT, button_text(p, enabled) };
	const struct paint paint = panel_paint(p);

	paint_rect(&paint, r, 2, gray(p, 0));
	paint_gradient(&paint, (struct rect){ r.x0 + 0.5f, r.y0 + 0.5f, r.x1 - 0.5f, r.y1 - 0.5f }, face(p, &use, 0x474747, 0x525252, 0x2E2E2E),
		face(p, &use, 0x3D3D3D, 0x484848, 0x2E2E2E));
	write(p, &text, middle_of(r), MIDDLE, name);
	return use.clicked;
}

struct rect missing_list(struct rect r)
{
	return (struct rect){ r.x0 + 4, r.y0 + 4.5f, r.x1 - 4, r.y0 + 453.5f };
}

enum missing_done missing_show(struct panel *p, struct rect r, const struct missing *m)
{
	const struct {
		const char *name;
		float x;
		bool enabled;
	} buttons[] = {
		{ "Auto Relocate", 14, m->tracks > 0 && !m->searches },
		{ "Relocate", 138, m->can_relocate },
		{ "Delete", 262, m->can_delete },
		{ "OK", 474, true },
	};
	const struct panel_text count = { PANEL_FONT, MISSING_FONT, gray(p, 0xC8C8C8) }, note = { PANEL_FONT, MISSING_FONT, panel_color(p, THEME_DIM) };
	enum missing_done done = MISSING_NOTHING;
	char tracks[32];

	snprintf(tracks, sizeof(tracks), "%u Track%s", m->tracks, m->tracks == 1 ? "" : "s");
	panel_rect(p, r, gray(p, 0x191919));
	panel_rect(p, missing_list(r), panel_color(p, THEME_BG));
	write(p, &count, (struct point){ r.x1 - 15.5f, r.y0 + 473 }, RIGHT, tracks);
	if (m->searches)
		write(p, &note, (struct point){ r.x0 + 15, r.y0 + 473 }, LEFT, "Searching…");
	for (uint32_t i = 0; i < 4; i++)
		if (missing_button(p, MISSING_AUTO + i, at_size(r, buttons[i].x, 488, 110, 30), buttons[i].name, buttons[i].enabled))
			done = (enum missing_done)(MISSING_AUTO + i);
	return done;
}

float missing_width(struct panel *p, const struct missing_track *tracks, uint32_t count)
{
	const struct panel_text text = { PANEL_FONT, MISSING_FONT, COLOR_NONE };
	float widest = 0;

	for (uint32_t i = 0; i < count; i++)
		widest = fmaxf(widest, panel_width(p, &text, tracks[i].place.text, tracks[i].place.length));
	return 3 * COLUMN + widest + 16;
}

void missing_heads_show(struct panel *p, struct rect r)
{
	static const char *const NAMES[] = { "Track Title", "artist", "album", "location" };
	const struct panel_text text = { PANEL_FONT, MISSING_FONT, panel_color(p, THEME_DIM) };

	panel_rect(p, r, gray(p, 0x191919));
	for (uint32_t i = 0; i < 4; i++) {
		const float x = r.x0 + COLUMN * (float)i;

		if (i > 0)
			panel_rect(p, (struct rect){ x - 1, r.y0, x, r.y1 }, panel_color(p, THEME_BG));
		write(p, &text, (struct point){ x + 7, (r.y0 + r.y1) / 2 }, LEFT, NAMES[i]);
	}
}

uint32_t missing_rows_show(struct panel *p, struct rect r, const struct missing_track *tracks, uint32_t count)
{
	uint32_t clicked = 0;

	for (uint32_t i = 0; i < count; i++) {
		const struct rect row = at_size(r, 0, MISSING_ROW_HEIGHT * (float)i, r.x1 - r.x0, MISSING_ROW_HEIGHT);
		const struct panel_use use = panel_react(p, tracks[i].id, row, REACT_CLICK);

		// (A chosen one is as in Dark, also in Light.)
		if (tracks[i].chosen) {
			panel_rect(p, (struct rect){ row.x0, row.y0 + 0.5f, row.x1, row.y1 }, theme_color(THEME_ROW_SEL, false));
			for (uint32_t n = 1; n < 4; n++)
				panel_rect(p, (struct rect){ row.x0 + COLUMN * (float)n - 1, row.y0, row.x0 + COLUMN * (float)n, row.y1 }, color_rgb(0x1F3A52));
		} else if (use.hover > 0) {
			panel_rect(p, row, color_fade(panel_color(p, THEME_BG1), use.hover));
		}
		if (use.clicked)
			clicked = i + 1;
	}
	for (uint32_t i = 0; i < count; i++) {
		const struct missing_track *t = &tracks[i];
		const struct fx_text *const cells[] = { &t->title, &t->artist, &t->album, &t->place };
		const struct panel_text text = { PANEL_FONT, MISSING_FONT, theme_color(THEME_WHITE, p->light && !t->chosen) };
		const float y = r.y0 + MISSING_ROW_HEIGHT * (float)i;

		for (uint32_t n = 0; n < 4; n++) {
			const float x = r.x0 + COLUMN * (float)n;

			if (cells[n]->length)
				panel_write_in(p, &text, (struct rect){ x + 5, y, n < 3 ? x + COLUMN - 2 : r.x1, y + MISSING_ROW_HEIGHT }, cells[n]->text,
					cells[n]->length);
		}
	}
	return clicked;
}
