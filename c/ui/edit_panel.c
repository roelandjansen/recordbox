#include "edit_panel.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

#define GROUND 0x191919
#define FRAME 0x323232
#define SIGN 0x969696
#define SIGN_OVER 0xafafaf
#define SIGN_DOWN 0x7d7d7d

static const struct point CENTER = { 0.5f, 0.5f };
static const struct point LEFT = { 0, 0.5f };

// rekordbox gives the height of a line, and this is that of the letters.
static float letters(float line)
{
	return line * 0.895f;
}

static struct rect box(float x, float y, float w, float h)
{
	return (struct rect){ x, y, x + w, y + h };
}

static struct player_view view_of(struct panel *p, struct rect r, bool tips)
{
	return (struct player_view){ .p = p, .r = r, .tips = tips };
}

static void write(const struct player_view *v, enum panel_font font, float size, struct color c, struct point at, struct point align, struct fx_text s)
{
	const struct panel_text style = { font, size, c };

	if (s.length)
		panel_write(v->p, &style, at, align, s.text, s.length);
}

//
// Signs
//

static void draw_trash(const struct paint *paint, struct rect r, struct color c)
{
	const float w = (r.x1 - r.x0) / 14, h = (r.y1 - r.y0) / 17, x = (r.x0 + r.x1) / 2;
	const struct point can[] = { { r.x0 + 1.6f * w, r.y0 + 4 * h }, { r.x0 + 2.4f * w, r.y1 - 0.6f * h }, { r.x1 - 2.4f * w, r.y1 - 0.6f * h }, { r.x1 - 1.6f * w, r.y0 + 4 * h } };
	const struct point grip[] = { { x - 2.5f * w, r.y0 + 3 * h }, { x - 2.5f * w, r.y0 + 0.8f * h }, { x + 2.5f * w, r.y0 + 0.8f * h }, { x + 2.5f * w, r.y0 + 3 * h } };

	paint_line(paint, can, 4, 1.2f, c);
	paint_line(paint, grip, 4, 1.2f, c);
	paint_straight(paint, (struct point){ r.x0, r.y0 + 3.5f * h }, (struct point){ r.x1, r.y0 + 3.5f * h }, 1.2f, c);
	for (int i = -1; i <= 1; i += 2)
		paint_straight(paint, (struct point){ x + (float)i * 1.8f * w, r.y0 + 6.5f * h }, (struct point){ x + (float)i * 1.8f * w, r.y1 - 3 * h }, 1, c);
}

static void draw_sign(const struct player_view *v, struct rect r, enum edit_picture sign, struct color c)
{
	const struct paint paint = panel_paint(v->p);
	const struct point m = player_middle(r);
	const float bar = (r.x1 - r.x0) * 0.36f;

	switch (sign) {
	case EDIT_HEAD:
		paint_rect(&paint, (struct rect){ r.x0, r.y0, r.x0 + 1, r.y1 }, 0, c);
		paint_polygon(&paint, (struct point[]){ { r.x1, r.y0 }, { r.x1, r.y1 }, { r.x0 + 2, m.y } }, 3, c);
		break;
	case EDIT_PLAY:
		paint_polygon(&paint, (struct point[]){ { r.x0, r.y0 }, { r.x1, m.y }, { r.x0, r.y1 } }, 3, c);
		break;
	case EDIT_PAUSE:
		paint_rect(&paint, (struct rect){ r.x0, r.y0, r.x0 + bar, r.y1 }, 0, c);
		paint_rect(&paint, (struct rect){ r.x1 - bar, r.y0, r.x1, r.y1 }, 0, c);
		break;
	case EDIT_STOP:
		paint_rect(&paint, r, 0, c);
		break;
	case EDIT_LOOP:
		paint_outline(&paint, fx_inside(r, 3, 2.5f), 5, 2.5f, c);
		break;
	case EDIT_ZOOM_IN:
	case EDIT_ZOOM_OUT:
		mark_zoom(&paint, m, (r.x1 - r.x0) / 12, sign == EDIT_ZOOM_IN, c);
		break;
	default:
		draw_trash(&paint, r, c);
	}
}

void edit_sign(struct player_view *v, const struct edit_look *look, uint32_t id, struct rect r, enum edit_picture sign, bool enabled, struct color lit,
	const char *what)
{
	const struct rect around = fx_inside(r, -3, -3);
	const bool on = !color_same(lit, COLOR_NONE);
	struct color c = on ? lit : color_rgb(SIGN);

	if (enabled) {
		const struct panel_use a = player_react(v, id, around);
		const struct color over = on ? player_lighter(player_lighter(c)) : color_rgb(SIGN_OVER);
		const struct color down = on ? color_dim(c, 0.8f) : color_rgb(SIGN_DOWN);

		c = color_mix(color_mix(c, over, a.hover), down, a.press);
	} else {
		panel_react(v->p, id, around, 0);
		c = color_dim(c, 0.4f);
	}
	if (look->pictures[sign] != PANEL_COLORS)
		panel_picture(v->p, look->pictures[sign], r, c);
	else
		draw_sign(v, r, sign, c);
	player_tip(v, id, what);
}

// Its right edge leans outwards. `spacing` stands in for the kerning of rekordbox's letters.
static void draw_tab(const struct player_view *v, struct rect r, const char *s, float spacing, bool front, float down)
{
	const struct color c = color_rgb(front ? FRAME : GROUND);
	const float x = r.x1 - 20;
	const struct panel_text style = { PANEL_FONT, 10.5f, color_rgb(0xafafaf) };
	struct paint paint;

	panel_rect(v->p, (struct rect){ r.x0, r.y0, x, r.y1 }, c);
	paint = panel_paint(v->p);
	paint_polygon(&paint, (struct point[]){ { x, r.y0 }, { r.x1, r.y1 }, { x, r.y1 } }, 3, c);
	panel_write_spaced(v->p, &style, spacing, (struct point){ r.x0 + 15, (r.y0 + r.y1) / 2 + down }, LEFT, s, strlen(s));
}

//
// The bar at the top
//

static void bar_list(struct player_view *v, uint32_t id, struct rect r, const char *what)
{
	const struct paint paint = panel_paint(v->p);

	mark_arrow_down(&paint, (struct point){ r.x1 - 4.25f, v->r.y0 + 15 + 0.5f }, 1, player_color(v, THEME_WHITE));
	player_react(v, id, r);
	player_tip(v, id, what);
}

void edit_bar_show(struct panel *p, struct rect r, const struct edit_bar *b)
{
	struct player_view v = view_of(p, r, b->look.tips);
	const struct color white = player_color(&v, THEME_WHITE);
	const struct panel_text style = { PANEL_FONT_BOLD, letters(16), white };
	const float x = (r.x0 + r.x1) / 2, y = r.y0, middle = r.y0 + 15;
	const struct rect list = box(r.x0 + 18, y + 4, 400, 22), unit = box(x + 162, y + 6, 100, 18);

	panel_rect(p, r, color_rgb(GROUND));
	for (int i = 0; i < 2; i++)
		panel_rect(p, box(x + (i ? 111 : 47), y + 10, 1, 10), color_rgb(FRAME));

	panel_write_in(p, &style, (struct rect){ list.x0 + 6.1f, middle - 11.5f, list.x1 - 14, middle + 10.5f }, b->name.text, b->name.length);
	bar_list(&v, EDIT_BAR_PROJECT, list, "Recently used projects:\nOpens a recently used project.");

	edit_sign(&v, &b->look, EDIT_BAR_HEAD, box(x - 27, y + 8, 12, 14), EDIT_HEAD, b->loaded, COLOR_NONE,
		"The play position is moved to the beginning of the timeline.");
	edit_sign(&v, &b->look, EDIT_BAR_PLAY, b->playing ? box(x + 10, y + 8, 14, 14) : box(x + 12, y + 8, 10, 14), b->playing ? EDIT_PAUSE : EDIT_PLAY,
		b->loaded, COLOR_NONE, "Play/Pause\nPlays or pauses.");
	edit_sign(&v, &b->look, EDIT_BAR_LOOP, box(x + 68, y + 7.79f, 23, 15.14f), EDIT_LOOP, true, b->loops ? theme_color(THEME_LOOP, false) : COLOR_NONE,
		"Loop:\nLoops within the selected range if played in the ON state.");

	write(&v, PANEL_FONT, letters(16), color_rgb(0xff0000), (struct point){ x + 141.5f, middle }, CENTER, fx_word("Q"));
	write(&v, PANEL_FONT, letters(16), white, (struct point){ x + 159.5f, middle + 0.5f }, CENTER, fx_word(":"));
	write(&v, PANEL_FONT_BOLD, letters(13), white, (struct point){ unit.x0 + 6, middle }, LEFT, b->quantize);
	bar_list(&v, EDIT_BAR_QUANTIZE, unit, "Quantize:\nSets the unit for selection.\nClick/drag operations of the enlarged waveform can be performed "
		"for every 4 beats when zooming out over a certain amount from the enlarged waveform if set to AUTO.");
}

//
// The track
//

static void draw_disc(const struct player_view *v, struct rect r)
{
	static const float rings[] = { 0.85f, 0.7f, 0.55f };
	const struct point m = player_middle(r);
	const float radius = (r.y1 - r.y0) * 0.42f;
	struct paint paint;

	panel_rect(v->p, r, color_rgb(0x181818));
	paint = panel_paint(v->p);
	paint_circle(&paint, m, radius, player_gray(v, 0x1c1c1c));
	for (int i = 0; i < 3; i++)
		paint_disc(&paint, m, radius * rings[i], COLOR_NONE, 1, player_gray(v, 0x282828));
	paint_circle(&paint, m, radius * 0.18f, player_gray(v, 0x0c0c0c));
}

static void artwork(struct player_view *v, struct rect r, const struct edit_track *t)
{
	const struct point size = t->photo.size;

	if (t->photo.picture != PANEL_COLORS && size.x > 0 && size.y > 0) {
		const float k = fminf((r.x1 - r.x0) / size.x, (r.y1 - r.y0) / size.y);

		if (size.x != size.y)
			panel_rect(v->p, r, color_rgb(0x181818));
		panel_photo(v->p, t->photo.picture, player_around(player_middle(r), size.x * k, size.y * k), t->photo.tint);
	} else if (t->look.pictures[EDIT_NO_ARTWORK] != PANEL_COLORS) {
		panel_photo(v->p, t->look.pictures[EDIT_NO_ARTWORK], r, player_color(v, THEME_WHITE));
	} else {
		draw_disc(v, r);
	}
	if (t->state != EDIT_LOADED)
		return;

	const struct panel_use a = player_react(v, EDIT_TRACK_ARTWORK, r);

	if (a.hover > 0) {
		const struct rect sign = player_around(player_middle(r), 19, 19);
		const struct color c = color_fade(player_color(v, THEME_WHITE), a.hover);
		const float y = (sign.y0 + sign.y1) / 2 + 2;

		panel_rect(v->p, r, color_fade((struct color){ 0, 0, 0, 120 }, a.hover));
		if (t->look.pictures[EDIT_EJECT] != PANEL_COLORS) {
			panel_picture(v->p, t->look.pictures[EDIT_EJECT], sign, c);
		} else {
			const struct paint paint = panel_paint(v->p);

			paint_polygon(&paint, (struct point[]){ { sign.x0, y }, { player_middle(sign).x, sign.y0 }, { sign.x1, y } }, 3, c);
			paint_rect(&paint, (struct rect){ sign.x0, sign.y1 - 4, sign.x1, sign.y1 }, 0, c);
		}
	}
	player_tip(v, EDIT_TRACK_ARTWORK, "Artwork:\nClick it to unload the track.");
}

static void draw_length(const struct player_view *v, float x, float middle, double length)
{
	const struct color white = player_color(v, THEME_WHITE);
	const struct panel_text large = { PANEL_FONT, letters(16), white }, small = { PANEL_FONT, letters(12), white };
	const long long tenths = length > 0 ? (long long)floor(length / 100) : 0;
	char minutes[32], rest[8];
	struct rect at;
	size_t n, m;

	n = (size_t)snprintf(minutes, sizeof(minutes), "%02lld:%02lld", tenths / 600, tenths / 10 % 60);
	m = (size_t)snprintf(rest, sizeof(rest), ".%lld", tenths % 10);
	x += (50 - panel_width(v->p, &large, minutes, n) - panel_width(v->p, &small, rest, m)) / 2 + 1.75f;
	at = panel_write(v->p, &large, (struct point){ x, middle + 0.5f }, LEFT, minutes, n);
	panel_write(v->p, &small, (struct point){ at.x1, at.y1 - 0.6f }, (struct point){ 0, 1 }, rest, m);
}

struct edit_places edit_track_show(struct panel *p, struct rect r, const struct edit_track *t)
{
	struct player_view v = view_of(p, r, t->look.tips);
	const struct color white = player_color(&v, THEME_WHITE);
	const float middle = r.y0 + 15, top = r.y0 + 77;
	const struct rect name = { r.x0 + 80, r.y0, r.x1 - 190, r.y0 + 30 };
	const struct rect wave = { r.x0, top + 6, r.x1, r.y0 + fminf(r.y1 - r.y0, 380) - 8 };
	const struct panel_text style = { PANEL_FONT_BOLD, letters(16), t->state == EDIT_LOADED ? white : color_rgb(t->state == EDIT_LOADS ? SIGN : 0x630000) };

	artwork(&v, box(r.x0 + 10, r.y0 + 10, 58, 58), t);
	for (int i = 0; i < 2; i++)
		panel_rect(p, box(r.x1 - (i ? 72 : 123), r.y0 + 5, 1, 20), color_rgb(FRAME));
	if (t->state == EDIT_LOADED) {
		panel_rect(p, (struct rect){ r.x0, top, r.x1, top + 6 }, color_rgb(GROUND));
		panel_rect(p, (struct rect){ r.x0, wave.y1, r.x1, wave.y1 + 6 }, color_rgb(GROUND));
	}

	if (t->state == EDIT_NOTHING) {
		panel_write_spaced(p, &style, 0.15f, (struct point){ name.x0 + 4.7f, middle - 0.5f }, LEFT, "Not Loaded.", 11);
	} else if (t->state == EDIT_LOADS) {
		panel_write(p, &style, (struct point){ name.x0 + 5.5f, middle - 0.5f }, LEFT, "Loading…", sizeof("Loading…") - 1);
	} else if (name.x1 > name.x0 + 4.7f) {
		panel_write_in(p, &style, (struct rect){ name.x0 + 4.7f, name.y0 - 0.5f, name.x1, name.y1 - 0.5f }, t->title.text, t->title.length);
		panel_react(p, EDIT_TRACK_TITLE, name, 0);
		if (v.tips)
			panel_tip(p, EDIT_TRACK_TITLE, t->about.text, t->about.length);
	}
	draw_length(&v, r.x1 - 182, middle, t->length);
	if (t->state == EDIT_LOADED) {
		write(&v, PANEL_FONT, letters(16), white, (struct point){ r.x1 - 97, middle - 0.5f }, CENTER, t->key);
		write(&v, PANEL_FONT, letters(16), white, (struct point){ r.x1 - 38, middle - 0.5f }, CENTER, t->bpm);
	}
	return (struct edit_places){ { r.x0 + 80, r.y0 + 30, r.x1 - 2, top }, wave };
}

//
// The pads
//

static void pad(struct player_view *v, const struct edit_pads *e, uint32_t n, struct rect r, const char *name, const char *what)
{
	const bool enabled = e->enabled >> n & 1;
	const float dim = enabled ? 1 : 0.4f;
	const struct color white = color_dim(player_color(v, THEME_WHITE), dim);
	struct panel_use a = { 0 };
	struct color over;

	if (enabled)
		a = player_react(v, EDIT_PAD + n, r);
	else
		panel_react(v->p, EDIT_PAD + n, r, 0);
	over = color_mix(color_fade(color_white(26), a.hover), (struct color){ 0, 0, 0, 140 }, a.press);
	if (e->look.pictures[EDIT_PADS + n] != PANEL_COLORS) {
		panel_picture(v->p, e->look.pictures[EDIT_PADS + n], r, white);
	} else {
		panel_rect(v->p, r, color_dim(color_rgb(GROUND), dim));
		panel_rect(v->p, fx_inside(r, 1, 1), color_rgb(FRAME));
		panel_rect(v->p, (struct rect){ r.x0 + 1, r.y0 + 38, r.x1 - 1, r.y1 - 1 }, color_dim(color_rgb(0x3c3c3c), dim));
		write(v, PANEL_FONT, 11, white, (struct point){ (r.x0 + r.x1) / 2, r.y0 + 52.5f }, CENTER, fx_word(name));
	}
	if (over.a)
		panel_rect(v->p, r, over);
	player_tip(v, EDIT_PAD + n, what);
}

static void beats(struct player_view *v, const struct edit_pads *e, struct point at)
{
	for (uint32_t i = 0; i < EDIT_BEATS; i++) {
		const char *more = i ? "s" : "";
		char name[16], what[96];

		snprintf(name, sizeof(name), "%u BEAT", 1u << i);
		snprintf(what, sizeof(what), "%u Beat%s:\nSelects the range by %u beat%s from the selected position.", 1u << i, more, 1u << i, more);
		pad(v, e, i, box(at.x + (float)(i % 4) * 112, at.y + (float)(i / 4) * 77, 102, 67), name, what);
	}
}

static void lengths(struct player_view *v, const struct edit_pads *e, struct point at)
{
	static const char *const pads[EDIT_LENGTHS][2] = {
		{ "HALF", "Half:\nThe selection range length is set to half the length." },
		{ "DOUBLE", "Double:\nThe selection range length is set to twice the length." },
		{ "CANCEL", "Cancel:\nCancels the selected range." },
	};

	for (uint32_t i = 0; i < EDIT_LENGTHS; i++)
		pad(v, e, EDIT_BEATS + i, box(at.x + (float)i * 113, at.y, 103, 67), pads[i][0], pads[i][1]);
}

static void changes(struct player_view *v, const struct edit_pads *e, struct point at)
{
	static const char *const pads[EDIT_CHANGES][2] = {
		{ "CLONE", "Clone:\nClones the selected range from the ending position of the selected range." },
		{ "COPY", "Copy:\nCopies the selected range." },
		{ "PASTE", "Paste:\nPastes from the selected position." },
		{ "INSERT", "Insert:\nInserts to the selected position." },
		{ "DELETE", "Delete:\nDeletes the selected range." },
		{ "CLEAR", "Clear:\nMutes the selected range." },
		{ "UNDO", "Undo:\nUndoes editing." },
		{ "REDO", "Redo:\nRedoes editing." },
	};

	for (uint32_t i = 0; i < EDIT_CHANGES; i++)
		pad(v, e, EDIT_BEATS + EDIT_LENGTHS + i, box(at.x + (float)(i % 4) * 112, at.y + (float)(i / 4) * 77, 102, 67), pads[i][0], pads[i][1]);
}

void edit_pads_show(struct panel *p, struct rect r, const struct edit_pads *e)
{
	static const struct {
		const char *name;
		float spacing;
		const char *what;
	} tabs[] = {
		{ "BEAT SELECT", 0.106f, "Action pad (beat select panel):\nSelects the range by beat units from the selected position." },
		{ "SELECT", 0.08f, "Action pad (select panel):\nAdjusts the selection range." },
		{ "EDIT", 0.08f, "Action pad (edit panel):\nEdits the selected range." },
	};
	struct player_view v = view_of(p, r, e->look.tips);
	const struct rect left = { r.x0 + 1, r.y0 + 30, r.x0 + fminf(741, (r.x1 - r.x0) / 2 - 1), r.y1 };
	const struct rect right = { left.x1 + 1, r.y0 + 30, r.x1 - 1, r.y1 };
	const struct point l = player_middle(left), m = player_middle(right);
	const float w = (left.x1 - left.x0) / 2;

	panel_rect(p, left, color_rgb(FRAME));
	panel_rect(p, right, color_rgb(FRAME));
	// The one in front lies over the other.
	for (uint32_t i = 0; i < 3; i++) {
		const uint32_t n = i == 2 ? 2 : i ^ !e->lengths;
		const struct rect t = box(n == 2 ? right.x0 : left.x0 + (float)n * w, r.y0, w, 30);

		draw_tab(&v, t, tabs[n].name, tabs[n].spacing, i > 0, 0.5f);
		if (n == 2)
			panel_react(p, EDIT_TAB_CHANGES, t, 0);
		else
			player_react(&v, EDIT_TAB_BEATS + n, t);
		player_tip(&v, EDIT_TAB_BEATS + n, tabs[n].what);
	}
	if (e->lengths)
		lengths(&v, e, (struct point){ roundf(l.x - 221), floorf(l.y - 72) });
	else
		beats(&v, e, (struct point){ roundf(l.x - 219), floorf(l.y - 72) });
	changes(&v, e, (struct point){ floorf(m.x - 219), floorf(m.y - 72) });
}

//
// The palette
//

struct rect edit_tools_show(struct panel *p, struct rect r, const struct edit_tools *t)
{
	struct player_view v = view_of(p, r, t->look.tips);
	const struct rect strip = { r.x0, r.y0, r.x0 + 22, r.y1 }, tab = box(r.x0 + 24, r.y0 + 4, 146, 30);
	const struct rect body = { r.x0 + 24, r.y0 + 34, r.x0 + 316, r.y1 };
	const struct color frame = color_rgb(FRAME);
	const struct panel_use a = player_react(&v, EDIT_TOOLS_FOLD, strip);

	panel_rect(p, strip, frame);
	write(&v, PANEL_FONT, letters(13), color_mix(color_rgb(0xc8c8c8), player_color(&v, THEME_WHITE), a.hover),
		(struct point){ r.x0 + 11, t->arrow }, CENTER, fx_word(t->open ? ">" : "<"));
	player_tip(&v, EDIT_TOOLS_FOLD, "Shows/hides the tool area.");
	if (!t->open)
		return body;

	panel_rect(p, (struct rect){ r.x0, r.y0, r.x1, r.y0 + 2 }, frame);
	panel_rect(p, (struct rect){ r.x1 - 2, r.y0, r.x1, r.y1 }, frame);
	panel_rect(p, body, frame);
	draw_tab(&v, tab, "PALETTE", 0.136f, true, 0.5f);
	panel_react(p, EDIT_TOOLS_TAB, tab, 0);
	player_tip(&v, EDIT_TOOLS_TAB, "Palette panel:\nDragging & dropping the selected range to the palette enables you to place waveforms of the selected "
		"range on the palette.\nWaveforms placed on the palette can be inserted in enlarged waveforms by dragging & dropping.");
	edit_sign(&v, &t->look, EDIT_TOOLS_TRASH, box(r.x1 - 34, r.y0 + 9, 14, 17), EDIT_TRASH, t->filled, t->deletes ? player_color(&v, THEME_BLUE) : COLOR_NONE,
		"Show/hide the palette delete button:\nShows/hides the delete button of each waveform.");
	if (t->takes)
		panel_outline(p, body, 1, player_color(&v, THEME_WHITE));
	return body;
}

static struct rect clip_wave(struct rect r)
{
	return box(r.x0 + 2, r.y0 + 2, r.x1 - r.x0 - 4, 48);
}

// Points for a beat.
static double clip_scale(struct rect wave, const struct edit_clip *c)
{
	return (double)(wave.x1 - wave.x0) / fmax(c->length, 1);
}

struct rect edit_clip_back_show(struct panel *p, struct rect r, const struct edit_clip *c)
{
	const struct rect wave = clip_wave(r);
	const double scale = clip_scale(wave, c);
	double step = 1;

	while (step < 256 && step * scale < 4)
		step *= 4;
	panel_rect(p, r, color_rgb(GROUND));
	panel_outline(p, r, 1, color_rgb(FRAME));
	panel_rect(p, wave, color_rgb(FRAME));
	for (double at = 0; at < fmax(c->length, 1); at += step) {
		const float x = wave.x0 + (float)(at * scale);

		panel_rect(p, (struct rect){ x, wave.y0, x + 1, wave.y1 }, color_rgb(0));
	}
	return wave;
}

void edit_clip_show(struct panel *p, struct rect r, const struct edit_clip *c)
{
	struct player_view v = view_of(p, r, c->look.tips);
	const struct rect wave = clip_wave(r);
	const float y = wave.y1;
	const struct rect name = { r.x0 + 50, y + 6, r.x1 - 34, y + 22 };
	const struct point sign = { r.x0 + 21, y + 14 };

	// First, so that the others lie over it.
	player_react(&v, EDIT_CLIP_ROW, r);
	if (c->playing) {
		const float x = wave.x0 + (float)(c->at * clip_scale(wave, c));

		panel_rect(p, (struct rect){ x - 0.5f, wave.y0, x + 0.5f, wave.y1 }, player_color(&v, THEME_WHITE));
	}
	panel_react(p, EDIT_CLIP_WAVE, wave, REACT_CLICK | REACT_DRAG);
	edit_sign(&v, &c->look, EDIT_CLIP_PLAY, c->playing ? player_around(sign, 10, 10) : player_around(sign, 10, 14), c->playing ? EDIT_STOP : EDIT_PLAY, true,
		COLOR_NONE, "Play/Stop:\nPlays/stops the waveform in the palette.");
	if (c->named) {
		panel_react(p, EDIT_CLIP_NAME, name, 0);
	} else {
		const struct panel_text style = { PANEL_FONT, letters(13), color_rgb(0xc8c8c8) };

		panel_write_in(p, &style, (struct rect){ name.x0 + 2, name.y0, name.x1, name.y1 }, c->name.text, c->name.length);
		player_react(&v, EDIT_CLIP_NAME, name);
	}
	if (c->deletes)
		edit_sign(&v, &c->look, EDIT_CLIP_DELETE, box(r.x1 - 26, y + 6, 14, 17), EDIT_TRASH, true, COLOR_NONE,
			"Delete button:\nDeletes the waveform in the palette.");
}

void edit_add_show(struct panel *p, struct rect r, bool enabled, bool tips)
{
	struct player_view v = view_of(p, r, tips);
	const struct rect inside = fx_inside(r, 2, 0);
	const struct point m = player_middle(inside);
	const struct panel_use a = player_react(&v, 1, r);
	const struct color c = enabled ? color_mix(color_mix(color_rgb(SIGN), color_rgb(SIGN_OVER), a.hover), color_rgb(SIGN_DOWN), a.press) :
		color_dim(color_rgb(SIGN), 0.4f);

	panel_rect(p, inside, color_rgb(GROUND));
	panel_rect(p, player_around(m, 7, 1), c);
	panel_rect(p, player_around(m, 1, 7), c);
	player_tip(&v, 1, "Add to palette:\nAdds the selected range to the palette.");
}

//
// The rest
//

void edit_browser_show(struct panel *p, struct rect r, float end, bool open, bool tips)
{
	struct player_view v = view_of(p, r, tips);

	draw_tab(&v, r, "BROWSER", 0.25f, open, 0.25f);
	player_react(&v, 1, (struct rect){ r.x0, r.y0, r.x1, fminf(r.y1, end) });
	player_tip(&v, 1, "Browser tab:\nShows/hides the browser.");
}

void edit_note_show(struct panel *p, struct point at, float right, bool dragged, struct fx_text s)
{
	const struct player_view v = { .p = p };
	const struct panel_text style = { PANEL_FONT, dragged ? 11 : letters(12), player_color(&v, THEME_WHITE) };
	const struct point room = dragged ? (struct point){ 5, 3 } : (struct point){ 3, 1 };
	const struct point size = panel_size(p, &style, s.text, s.length);

	at.x = fminf(at.x, right - size.x - 4);
	player_fill(&v, box(at.x - room.x, at.y - room.y, size.x + 2 * room.x, size.y + 2 * room.y), 2,
		dragged ? color_fade(color_rgb(0x40a0ff), 178 / 255.0f) : (struct color){ 0, 0, 0, 200 });
	panel_write(p, &style, at, (struct point){ 0, 0 }, s.text, s.length);
}
