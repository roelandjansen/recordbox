#include "header.h"

#include <string.h>

#include "marks.h"

// All sizes and places are measured from rekordbox's, or its own numbers. Letters of 14 points there are this large here.
#define LETTERS(height) ((height) / 1.1172f)

static const struct point CENTER = { 0.5f, 0.5f };
static const struct point LEFT = { 0, 0.5f };

static struct rect box(float x, float y, float w, float h)
{
	return (struct rect){ x, y, x + w, y + h };
}

static struct rect around(float x, float y, float w, float h)
{
	return box(x - w / 2, y - h / 2, w, h);
}

static struct rect wider(struct rect r, float x, float y)
{
	return (struct rect){ r.x0 - x, r.y0 - y, r.x1 + x, r.y1 + y };
}

static struct color gray(const struct panel *p, uint32_t rgb)
{
	return theme_gray(rgb, p->light);
}

static void rounded(struct panel *p, struct rect r, float radius, struct color fill)
{
	const struct paint paint = panel_paint(p);

	paint_rect(&paint, r, radius, fill);
}

static void write(struct panel *p, float size, struct color color, float x, float y, struct point align, const char *s)
{
	const struct panel_text style = { PANEL_FONT_BOLD, size, color };

	panel_write(p, &style, (struct point){ x, y }, align, s, strlen(s));
}

static void tip(struct panel *p, const struct header *h, uint32_t id, const char *s)
{
	if (h->tips)
		panel_tip(p, id, s, strlen(s));
}

// A control that can be clicked. Which one was is kept in `use`.
static struct panel_use button(struct panel *p, uint32_t id, struct rect r, struct header_use *use)
{
	const struct panel_use a = panel_react(p, id, r, REACT_CLICK);

	if (a.clicked)
		use->clicked = id;
	return a;
}

//
// At the left
//

static void mode(struct panel *p, struct rect r, const struct header *h, struct header_use *use)
{
	static const char *const names[] = { "EXPORT", "PERFORMANCE", "EDIT" };
	const struct color white = panel_color(p, THEME_WHITE);
	struct paint paint;

	write(p, 10.3f, white, r.x0 + 16, r.y0 + 14, LEFT, names[h->mode]);
	paint = panel_paint(p);
	mark_arrow_down(&paint, (struct point){ r.x0 + 115.75f, r.y0 + 14.5f }, 1, white);
	button(p, HEADER_MODE, (struct rect){ r.x0 + 8, r.y0, r.x0 + 124, r.y1 }, use);
}

static void layout(struct panel *p, struct rect r, const struct header *h, struct header_use *use)
{
	const struct rect b = { r.x0 + 130, r.y0 + 3, r.x0 + 180, r.y1 - 3 };
	const struct point at = { r.x0 + 145, r.y0 + 14 };
	const struct color white = panel_color(p, THEME_WHITE);
	const struct panel_use a = button(p, HEADER_LAYOUT, b, use);
	struct paint paint;

	if (a.hover > 0)
		rounded(p, b, 2, color_fade(gray(p, 0x1e1e1e), a.hover));
	panel_picture(p, h->layout_picture, around(at.x, at.y, 18, 18), white);
	paint = panel_paint(p);
	if (h->mode == HEADER_EXPORT)
		mark_layout(&paint, at, (enum mark_layout)h->layout, white);
	else if (h->layout_picture == PANEL_COLORS)
		mark_decks(&paint, at, (enum mark_decks)h->layout, white);
	mark_arrow_down(&paint, (struct point){ r.x0 + 170.75f, r.y0 + 14.5f }, 1, white);
	if (h->mode == HEADER_PERFORMANCE)
		tip(p, h, HEADER_LAYOUT, "Change Layout");
}

static void recorder(struct panel *p, struct rect r, const struct header *h, struct header_use *use)
{
	const struct rect b = box(r.x0 + 310, r.y0 + 4, 20, 20);
	const struct panel_use a = button(p, HEADER_RECORDER, b, use);
	struct paint paint;

	rounded(p, b, 2, h->recorder ? panel_color(p, THEME_BLUE) : color_mix(panel_color(p, THEME_BTN), gray(p, 0x323232), a.hover));
	paint = panel_paint(p);
	mark_record(&paint, (struct point){ r.x0 + 320, r.y0 + 14 }, panel_color(p, THEME_WHITE));
	tip(p, h, HEADER_RECORDER, "Show/Hide Rec panel");
}

static void project(struct panel *p, struct rect r, const struct header *h, struct header_use *use)
{
	static const struct {
		float x;
		float w;
		float h;
		const char *tip;
	} buttons[] = {
		{ 0, 15, 17, "Create new project:\nSaves the current project and starts a new project." },
		{ 35, 13, 14, "Save project:\nSaves edited content to the project." },
		{ 68, 19, 14, "Render audio files:\nRenders edit results as an audio file.\n"
			"Rendered audio files are automatically imported to Collection." },
	};

	for (uint32_t i = 0; i < 3; i++) {
		const struct rect b = box(r.x0 + 165 + buttons[i].x, r.y0 + 7, buttons[i].w, buttons[i].h);
		struct color color = color_rgb(0x969696);

		if (h->project) {
			const struct panel_use a = button(p, HEADER_NEW + i, wider(b, 3, 3), use);

			color = color_mix(color_mix(color, color_rgb(0xafafaf), a.hover), color_rgb(0x7d7d7d), a.press);
		} else {
			panel_react(p, HEADER_NEW + i, wider(b, 3, 3), 0);
			color = color_dim(color, 0.4f);
		}
		if (h->edit_pictures[i] != PANEL_COLORS) {
			panel_picture(p, h->edit_pictures[i], b, color);
		} else {
			const struct paint paint = panel_paint(p);

			paint_outline_inside(&paint, b, 1, 1.2f, color);
		}
		tip(p, h, HEADER_NEW + i, buttons[i].tip);
	}
}

// What a tile shows without its picture.
static void tile_sign(struct panel *p, struct rect b, uint32_t kind, struct color c)
{
	const struct point middle = { (b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2 };
	const struct paint paint = panel_paint(p);

	switch (kind) {
	case HEADER_FX:
		write(p, LETTERS(10), c, middle.x, middle.y, CENTER, "FX");
		break;
	case HEADER_MIX_POINT:
		mark_link(&paint, middle, 1, c);
		break;
	case HEADER_SAMPLER:
		for (int i = 0; i < 9; i++)
			paint_rect(&paint, box(b.x0 + 4 + 4.5f * (float)(i % 3), b.y0 + 4 + 4.5f * (float)(i / 3), 3, 3), 0, c);
		break;
	case HEADER_MIXER:
		for (int i = 0; i < 3; i++) {
			const float x = b.x0 + 5 + 5 * (float)i;

			paint_straight(&paint, (struct point){ x, b.y0 + 4 }, (struct point){ x, b.y1 - 4 }, 1, c);
			paint_rect(&paint, box(x - 2, b.y0 + (i == 1 ? 11 : 6), 4, 3), 0, c);
		}
		break;
	case HEADER_REC:
		mark_record(&paint, middle, c);
		break;
	default:
		paint_straight(&paint, (struct point){ b.x0 + 4, b.y0 + 6 }, (struct point){ b.x1 - 5, b.y1 - 6 }, 2, c);
		paint_straight(&paint, (struct point){ b.x0 + 4, b.y1 - 6 }, (struct point){ b.x1 - 5, b.y0 + 6 }, 2, c);
	}
}

static void tile(struct panel *p, struct rect b, const struct header *h, const struct header_tile *t, struct header_use *use)
{
	static const char *const tips[] = {
		"Show/Hide FX panel", "Show/Hide Mix Point Link panel", "Show/Hide Sampler panel",
		"Show/Hide Mixer panel", "Show/Hide Rec panel", "Show/Hide GROOVE CIRCUIT panel",
	};
	const uint32_t id = HEADER_PANEL + t->kind;
	const struct color header = panel_color(p, THEME_HEADER);
	const struct color face = panel_color(p, t->lit ? THEME_BLUE : THEME_BTN);

	button(p, id, b, use);
	rounded(p, b, 2, face);
	if (t->picture != PANEL_COLORS) {
		panel_rect(p, wider(b, 0.5f, 0.5f), header);
		panel_picture(p, t->picture, b, t->there && !t->dim ? panel_color(p, THEME_ON_ACCENT) : color_white(90));
	} else {
		if (!t->there)
			rounded(p, b, 2, color_dim(header, 0.7f));
		tile_sign(p, b, t->kind, panel_color(p, !t->there || t->dim ? THEME_OFF : t->lit ? THEME_ON_ACCENT : THEME_WHITE));
	}
	tip(p, h, id, tips[t->kind]);
}

// The tiles of the panels, 37 from one to the next, and LINK.
static void panels(struct panel *p, struct rect r, const struct header *h, struct header_use *use)
{
	struct rect b = box(r.x0 + 195, r.y0 + 4, 20, 20);
	float right = r.x0 + 195;

	for (uint32_t i = 0; i < h->tile_count && i < HEADER_PANELS; i++) {
		b = box(r.x0 + 195 + 37 * (float)i, r.y0 + 4, 20, 20);
		right = b.x1;
		tile(p, b, h, &h->tiles[i], use);
	}
	b = box(right + 35, r.y0 + 4, 40, 19);
	panel_react(p, HEADER_LINK, b, 0);
	write(p, LETTERS(14), panel_color(p, THEME_WHITE), b.x0 + 20.25f, r.y0 + 11, CENTER, "LINK");
	panel_rect(p, box(b.x0, r.y0 + 20, 40, 2), gray(p, 0x292929));
	tip(p, h, HEADER_LINK, "Ableton Link: not built in recordbox yet.");
}

//
// At the right
//

// PAD and MIDI open windows.
static void windows(struct panel *p, struct rect r, const struct header *h, struct header_use *use)
{
	const struct color white = panel_color(p, THEME_WHITE);
	const struct rect pad = around(r.x1 - 482, r.y0 + 16, 30, 16);
	const struct rect midi = wider(box(r.x1 - 457, r.y0 + 8, 30, 16), 2, 4);
	struct panel_use a = button(p, HEADER_PAD, pad, use);
	struct color color = h->pad_editor ? white : color_mix(gray(p, 0x343434), gray(p, 0x8c8c8c), a.hover);

	write(p, LETTERS(12), color, r.x1 - 482, r.y0 + 15.75f, CENTER, "PAD");
	tip(p, h, HEADER_PAD, "Open/Close the PAD EDITOR window.");

	if (h->midi) {
		a = button(p, HEADER_MIDI, midi, use);
		color = h->midi_window ? panel_color(p, THEME_BLUE) : color_mix(gray(p, 0xe6e6e6), white, a.hover);
	} else {
		panel_react(p, HEADER_MIDI, midi, 0);
		color = gray(p, 0x363636);
	}
	write(p, 10.7f, color, r.x1 - 442, r.y0 + 16.5f, CENTER, "MIDI");
#define MIDI "MIDI LEARN :\nThe buttons, knobs, and faders on MIDI controllers can be mapped to perform different functions."
	tip(p, h, HEADER_MIDI, h->midi ? MIDI : MIDI "\nThis can be used after a MIDI controller is connected.");
#undef MIDI
}

static void about(struct panel *p, struct rect r, const struct header *h, struct header_use *use)
{
	const struct rect b = box(r.x1 - 404, r.y0 + 9, 12, 14);
	const struct color white = panel_color(p, THEME_WHITE);

	button(p, HEADER_ABOUT, wider(b, 5, 5), use);
	panel_picture(p, h->about_picture, b, white);
	if (h->about_picture == PANEL_COLORS) {
		const struct paint paint = panel_paint(p);

		paint_circle(&paint, (struct point){ r.x1 - 398, r.y0 + 16 }, 7, white);
		write(p, 10, panel_color(p, THEME_HEADER), r.x1 - 398, r.y0 + 16, CENTER, "i");
	}
	tip(p, h, HEADER_ABOUT, "Display information window.");
}

static void preferences(struct panel *p, struct rect r, const struct header *h, struct header_use *use)
{
	const struct point at = { r.x1 - 261, r.y0 + 13 };
	const struct paint paint = panel_paint(p);

	button(p, HEADER_PREFERENCES, around(at.x, at.y, 22, 22), use);
	mark_gear(&paint, at, 1, panel_color(p, THEME_WHITE), panel_color(p, THEME_HEADER));
	tip(p, h, HEADER_PREFERENCES, "Preferences");
}

static float limited(float v)
{
	return v > 0 ? v < 1 ? v : 1 : 0;
}

// Dragged up or down; a double click for full; a click sets it by where on the ring it is.
static void volume(struct panel *p, struct rect r, const struct header *h, struct header_use *use)
{
	const struct point at = { r.x1 - 223.25f, r.y0 + 13.75f };
	const struct rect b = around(at.x, at.y, 22, 22);
	const struct panel_use a = panel_react(p, HEADER_VOLUME, b, REACT_CLICK | REACT_DRAG);
	const struct paint paint = panel_paint(p);

	if (a.double_clicked)
		use->volume = 1;
	else if (a.dragged && (a.moved.y > 0 || a.moved.y < 0))
		use->volume = limited(h->volume - a.moved.y / 100);
	else if (a.clicked && a.has_at)
		use->volume = limited((a.at.x - b.x0) / (b.x1 - b.x0));
	mark_knob(&paint, at, &(struct knob){ .radius = 8.25f, .thick = 2.5f, .value = use->volume, .ring = gray(p, 0x323232),
		.fill = panel_color(p, THEME_BLUE), .pointer = panel_color(p, THEME_WHITE) });
	tip(p, h, HEADER_VOLUME, "Master Volume");
}

// Left over right, from -40 dB: green up to -6, then orange, and red at the top.
static void levels(struct panel *p, struct rect r, const struct header *h)
{
	const float loud = 34 / 40.0f;

	for (int i = 0; i < 2; i++) {
		const struct rect b = box(r.x1 - 204, r.y0 + 9 + 6 * (float)i, 80, 3);
		const float full = limited((h->levels[i] + 40) / 40);
		const float green = 80 * (full < loud ? full : loud);

		panel_rect(p, b, gray(p, 0x323232));
		if (full > 0)
			panel_rect(p, box(b.x0, b.y0, green, 3), panel_color(p, THEME_PLAY_GREEN));
		if (full > loud)
			panel_rect(p, (struct rect){ b.x0 + green, b.y0, b.x0 + 80 * full, b.y1 }, color_rgb(h->levels[i] >= -0.1f ? 0xf00000 : 0xff8c19));
	}
}

static void dropouts(struct panel *p, struct rect r, const struct header *h)
{
	const struct rect b = box(r.x1 - 105, r.y0 + 13, 35, 3);
	const float width = 35 * h->dropouts;

	panel_rect(p, b, gray(p, 0x323232));
	if (h->dropouts > 0)
		panel_rect(p, box(b.x0, b.y0, width > 1 ? width : 1, 3), h->dropouts > 0.8f ? color_rgb(0xf00000) : panel_color(p, THEME_BLUE));
	panel_react(p, HEADER_DROPOUTS, box(r.x1 - 121, r.y0 + 7, 52, 14), 0);
	tip(p, h, HEADER_DROPOUTS, "Audio Dropout Meter:\nAudio dropout is likely to happen as the bar approaches to maximum.");
}

struct header_use header_show(struct panel *p, struct rect r, const struct header *h)
{
	struct header_use use = { HEADER_NOTHING, h->volume };
	const struct panel_text clock = { PANEL_FONT_BOLD, LETTERS(12.5f), panel_color(p, THEME_WHITE) };

	panel_rect(p, r, panel_color(p, THEME_HEADER));
	mode(p, r, h, &use);
	if (h->mode != HEADER_EDIT)
		layout(p, r, h, &use);
	if (h->mode == HEADER_EXPORT)
		recorder(p, r, h, &use);
	if (h->mode == HEADER_EDIT)
		project(p, r, h, &use);
	if (h->mode == HEADER_PERFORMANCE) {
		panels(p, r, h, &use);
		windows(p, r, h, &use);
	}
	about(p, r, h, &use);
	preferences(p, r, h, &use);
	volume(p, r, h, &use);
	levels(p, r, h);
	dropouts(p, r, h);
	panel_write(p, &clock, (struct point){ r.x1 - 36.25f, r.y0 + 14 }, CENTER, h->clock, h->clock_length);
	return use;
}
