#include "groove.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

#define GREEN color_rgb(0x00ff00)
#define PURPLE color_rgb(0x8214eb)
#define RADIAN 0.017453293f

static struct rect at(struct rect r, float x, float y, float w, float h)
{
	return (struct rect){ r.x0 + x, r.y0 + y, r.x0 + x + w, r.y0 + y + h };
}

static struct color white(const struct player_view *v)
{
	return player_color(v, THEME_WHITE);
}

//
// Signs. They fill r.
//

static void sign_play(const struct player_view *v, struct rect r, struct color c)
{
	const struct paint paint = panel_paint(v->p);

	paint_polygon(&paint, (struct point[]){ { r.x0, r.y0 }, { r.x1, (r.y0 + r.y1) / 2 }, { r.x0, r.y1 } }, 3, c);
}

static void sign_eject(const struct player_view *v, struct rect r, struct color c)
{
	const struct paint paint = panel_paint(v->p);
	const float h = r.y1 - r.y0;
	const float y = r.y0 + h * 0.62f;

	paint_polygon(&paint, (struct point[]){ { (r.x0 + r.x1) / 2, r.y0 }, { r.x1, y }, { r.x0, y } }, 3, c);
	panel_rect(v->p, (struct rect){ r.x0, r.y1 - h * 0.19f, r.x1, r.y1 }, c);
}

static void sign_folder(const struct player_view *v, struct rect r, struct color c)
{
	const struct paint paint = panel_paint(v->p);

	paint_outline_inside(&paint, (struct rect){ r.x0, r.y0 + 2, r.x1, r.y1 }, 0, 1.2f, c);
	paint_straight(&paint, (struct point){ r.x0, r.y0 }, (struct point){ r.x0 + (r.x1 - r.x0) * 0.4f, r.y0 }, 1.2f, c);
}

static void sign_disk(const struct player_view *v, struct rect r, struct color c)
{
	const struct paint paint = panel_paint(v->p);

	paint_outline_inside(&paint, r, 0, 1.2f, c);
	paint_outline_inside(&paint, (struct rect){ r.x0 + 3, r.y0, r.x1 - 3, (r.y0 + r.y1) / 2 }, 0, 1.2f, c);
}

static void sign_capture(const struct player_view *v, struct rect r, struct color c)
{
	const struct paint paint = panel_paint(v->p);

	paint_outline_inside(&paint, (struct rect){ r.x0, r.y0, r.x1 - 3, r.y1 - 3 }, 2, 1.2f, c);
	paint_disc(&paint, (struct point){ r.x1 - 2, r.y1 - 2 }, 1.6f, COLOR_NONE, 1.2f, c);
}

//
// Buttons
//

// How much of a button's colours shows.
static float shown(const struct panel_use *a, bool enabled)
{
	return enabled ? 1 - 0.3f * a->press : 0.3f;
}

// Over a button, while the mouse is on it and it is not held.
static void shine(const struct player_view *v, uint32_t id, struct rect r, const struct panel_use *a, bool enabled)
{
	const float hover = panel_ease(v->p, id, PANEL_EASE_HOVER, enabled && a->hovered && !a->held);

	if (hover > 0)
		player_fill(v, r, 2, color_fade(color_white(26), hover));
}

// One of two: only its edge shows which one is chosen.
static void choice(struct player_view *v, uint32_t id, struct rect r, const char *name, bool on, const char *what)
{
	const struct panel_use a = player_react(v, id, r);
	const float k = shown(&a, true);
	const struct paint paint = panel_paint(v->p);

	paint_outline_inside(&paint, r, 2, 1, color_dim(on ? player_color(v, THEME_BLUE) : player_gray(v, 0x969696), k));
	fx_write(v, r, 9, color_dim(white(v), k), fx_word(name));
	shine(v, id, r, &a, true);
	player_tip(v, id, what);
}

// Returns the colour of its sign.
static struct color face(const struct player_view *v, struct rect r, const struct panel_use *a, bool enabled)
{
	const float k = shown(a, enabled);

	player_fill(v, r, 2, color_dim(player_gray(v, 0x323232), k));
	return color_dim(white(v), k);
}

// What the knobs share.
struct turns {
	float *rest;			// of struct groove
	struct groove_use *used;
	bool now;			// one of them is being turned
};

// It goes in steps of 1 from 0 to 100, and a double click puts it in the middle.
static void knob(struct player_view *v, uint32_t id, struct rect r, float *value, bool enabled, struct turns *t)
{
	const struct panel_use a = panel_react(v->p, id, r, enabled ? REACT_CLICK | REACT_DRAG : 0);
	const struct color ring = color_mix(player_gray(v, 0x323232), player_gray(v, 0x464646), a.hover);
	const struct point middle = player_middle(r);
	const float k = enabled ? 1 : 0.3f;
	const float before = *value;
	struct point points[31];
	struct point way;
	struct paint paint;

	if (a.double_clicked) {
		*value = 50;
	} else if (a.dragged) {
		const float moved = a.fine ? a.moved.y * 0.1f : a.moved.y;
		const float now = fminf(fmaxf(before + *t->rest - moved * 100 / 150, 0), 100);

		*value = roundf(now);
		*t->rest = now - *value;
		t->now = true;
	}
	if (*value < before || *value > before)
		t->used->turned = id;
	if (a.let_go || a.double_clicked)
		t->used->settled = id;

	paint = panel_paint(v->p);
	for (int i = 0; i <= 30; i++) {
		const float angle = (-225 + 9 * (float)i) * RADIAN;

		points[i] = (struct point){ middle.x + cosf(angle) * 7, middle.y + sinf(angle) * 7 };
	}
	paint_line(&paint, points, 31, 2, color_dim(ring, k));
	way.x = cosf((-225 + 2.7f * *value) * RADIAN);
	way.y = sinf((-225 + 2.7f * *value) * RADIAN);
	paint_straight(&paint, (struct point){ middle.x + way.x * 3.5f, middle.y + way.y * 3.5f },
		(struct point){ middle.x + way.x * 8, middle.y + way.y * 8 }, 1.6f, color_dim(white(v), k));
}

//
// The slots
//

struct rect groove_slot_place(struct rect r, uint32_t slot)
{
	const int width = ((int)floorf(r.x1 - r.x0 - 2) - 98) / 4;
	const float w = (float)(width < 40 ? 40 : width);

	return at(r, 59 + (float)slot * (w + 10), 5, w, 18);
}

// The loop, how far it has played, and its name.
static void slot_loop(const struct player_view *v, struct rect r, const struct groove_slot *s, bool names)
{
	const float right = r.x1 - 2;
	const float width = right - r.x0;

	if (s->wave && s->wave_length && s->name.text) {
		const struct rect wave = { r.x0, r.y0, right, r.y1 - 3 };
		const float middle = (wave.y0 + wave.y1) / 2;
		const size_t columns = width > 1 ? (size_t)width : 1;
		const struct paint paint = panel_paint(v->p);
		const struct color blue = color_rgb(0x1e8cff);

		for (size_t i = 0; i < columns; i++) {
			const size_t from = i * s->wave_length / columns;
			const float half = fmaxf((float)s->wave[from] / 255 * (wave.y1 - wave.y0), 1) / 2;

			paint_gradient(&paint, (struct rect){ wave.x0 + (float)i, middle - half, wave.x0 + (float)i + 1, middle + half }, blue, blue);
		}
		for (uint32_t i = 0; s->beats <= 32 && i < s->beats; i++) {
			const float x = floorf((float)i / (float)s->beats * (width - 2));

			panel_rect(v->p, (struct rect){ r.x0 + x, r.y1 - 3, r.x0 + x + 2, r.y1 - 1 }, white(v));
		}
		panel_rect(v->p, wave, (struct color){ 0, 0, 0, 77 });
	}
	if (s->playing)
		panel_rect(v->p, (struct rect){ r.x0, r.y1 - 2, r.x0 + width * fminf(fmaxf(s->played, 0), 1), r.y1 }, GREEN);
	if (names && s->name.text) {
		const struct panel_text style = { PANEL_FONT_BOLD, 9, white(v) };

		panel_write_in(v->p, &style, (struct rect){ r.x0 + 4, r.y0, right, r.y0 + 16 }, s->name.text, s->name.length);
	}
}

static void slot_buttons(struct player_view *v, struct rect r, uint32_t n, struct groove_slot *s, struct turns *t)
{
	const float w = r.x1 - r.x0;
	const struct rect play = at(r, 4, 2, 24, 14);
	const struct rect eject = at(r, 30, 2, 16, 14);
	const struct rect gain = at(r, 46 + floorf(fmaxf(w - 100, 0) / 2), 0, 18, 18);
	const struct rect info = { r.x1 - 35, r.y0 + 4, r.x1 - 3, r.y0 + 15 };
	struct panel_use a = panel_react(v->p, GROOVE_PLAY + n, play, s->ready ? REACT_CLICK : 0);
	struct color sign = face(v, play, &a, s->ready);
	const struct paint paint = panel_paint(v->p);
	char text[256];

	paint_outline(&paint, (struct rect){ play.x0 + 0.5f, play.y0 + 0.5f, play.x1 - 0.5f, play.y1 - 0.5f }, 2, 1, color_dim(GREEN, shown(&a, s->ready)));
	if (s->playing || s->waiting)
		player_fill(v, player_around((struct point){ play.x0 + 12, play.y0 + 7 }, 8, 8), 1, sign);
	else
		sign_play(v, player_around((struct point){ play.x0 + 12, play.y0 + 7 }, 7.13f, 8), sign);
	shine(v, GROOVE_PLAY + n, play, &a, s->ready);
	if (a.pressed && s->ready)
		v->clicked = GROOVE_PLAY + n;
	player_tip(v, GROOVE_PLAY + n, "Play button:\nPlay back audio of DRUM SWAP SLOT.\nClick to stop playing during playback.");

	a = panel_react(v->p, GROOVE_EJECT + n, eject, s->ready ? REACT_CLICK : 0);
	sign = face(v, eject, &a, s->ready);
	sign_eject(v, at(eject, 4, 3, 8, 8), sign);
	shine(v, GROOVE_EJECT + n, eject, &a, s->ready);
	if (a.clicked)
		v->clicked = GROOVE_EJECT + n;
	player_tip(v, GROOVE_EJECT + n, "EJECT (Unload) button:\nEject drum loop audio from the DRUM SWAP SLOT.");

	knob(v, GROOVE_SLOT_GAIN + n, gain, &s->gain, s->ready, t);
	if (s->shown.text) {
		snprintf(text, sizeof(text), "%s%.*s dB", v->tips ? "DRUM SWAP SLOT GAIN:\nAdjust volume of drum loop audio.\n" : "", (int)s->shown.length, s->shown.text);
		panel_tip(v->p, GROOVE_SLOT_GAIN + n, text, strlen(text));
	}

	// In a narrow window there is only room for the knob.
	if (!s->ready || !s->name.text || info.x0 < gain.x1)
		return;
	if (s->bpm > 0) {
		const struct paint line = panel_paint(v->p);

		snprintf(text, sizeof(text), "%.0f", (double)s->bpm);
		fx_write(v, at(info, -1, 0, 19, 11), 9, white(v), fx_word(text));
		paint_straight(&line, (struct point){ r.x1 - 15.5f, r.y0 + 5 }, (struct point){ r.x1 - 15.5f, r.y0 + 14 }, 1, white(v));
		snprintf(text, sizeof(text), "%u", s->beats);
		fx_write(v, at(info, 20, 0, 12, 11), 9, white(v), fx_word(text));
	}
	panel_react(v->p, GROOVE_INFO + n, info, 0);
	snprintf(text, sizeof(text), "Track title: %.*s\nBPM: %.0f\nNumber of beats: %u", (int)(s->name.length < 160 ? s->name.length : 160), s->name.text, (double)s->bpm, s->beats);
	panel_tip(v->p, GROOVE_INFO + n, text, strlen(text));
}

static void slot(struct player_view *v, struct rect r, uint32_t n, struct groove *g, struct turns *t)
{
	struct groove_slot *s = &g->slots[n];
	const struct panel_use a = panel_react(v->p, GROOVE_SLOT + n, r, REACT_CLICK);
	const bool near = panel_mouse_in(v->p, r);
	const float caught = panel_ease(v->p, GROOVE_SLOT + n, PANEL_EASE_STATE, g->catching && near);

	panel_rect(v->p, r, player_color(v, THEME_BG));
	if (s->playing && s->level > -60) {
		const float k = fminf(fmaxf((s->level + 40) / 40, 0), 1);

		panel_rect(v->p, (struct rect){ r.x1 - 2, r.y1 - (r.y1 - r.y0) * k, r.x1, r.y1 }, s->level > -1 ? color_rgb(0xe63737) : GREEN);
	}
	if (near && !g->loading && !g->capturing) {
		t->used->open = n + 1;
		slot_buttons(v, r, n, s, t);
	} else {
		slot_loop(v, r, s, g->names);
	}
	if (g->capturing) {
		panel_outline(v->p, r, 1, player_color(v, THEME_BLUE));
		if (a.pressed)
			v->clicked = GROOVE_SLOT + n;
	}
	if (caught > 0)
		panel_outline(v->p, r, 2, color_fade(PURPLE, caught));
}

//
// What the slots share
//

static void menu_button(struct player_view *v, uint32_t id, struct rect r, void (*sign)(const struct player_view *, struct rect, struct color), float width, const char *what)
{
	const struct panel_use a = player_react(v, id, r);
	const struct color c = face(v, r, &a, true);

	sign(v, player_around(player_middle(r), width, 12), c);
	shine(v, id, r, &a, true);
	player_tip(v, id, what);
}

static void step_button(struct player_view *v, uint32_t id, struct rect r, float way, const char *what)
{
	const struct panel_use a = player_react(v, id, r);
	const struct point middle = player_middle(r);
	const float x = 2.77f * way;
	const struct paint paint = panel_paint(v->p);

	paint_line(&paint, (struct point[]){ { middle.x - x, middle.y - 5 }, { middle.x + x, middle.y }, { middle.x - x, middle.y + 5 } }, 3,
		1.2f, color_dim(white(v), shown(&a, true)));
	shine(v, id, r, &a, true);
	player_tip(v, id, what);
}

// Returns whether it is held.
static bool effect(struct player_view *v, struct rect r, const struct groove *g)
{
	const struct rect name = { r.x0, r.y0, r.x0 + 73, r.y1 };
	const struct rect list = { r.x1 - 16, r.y0, r.x1, r.y1 };
	const struct color rest = player_gray(v, 0x323232);
	struct panel_use a = panel_react(v->p, GROOVE_EFFECT, name, REACT_CLICK | REACT_DRAG);
	const bool held = a.held;
	struct paint paint;

	fx_half(v, name, true, held ? rest : color_mix(rest, player_lighter(rest), a.hover));
	if (held) {
		paint = panel_paint(v->p);
		paint_outline_inside(&paint, name, 2, 1, player_color(v, THEME_BLUE));
	}
	fx_write(v, name, 9, white(v), g->effect);
	player_tip(v, GROOVE_EFFECT, "DRUM RELEASE FX On/Off button:\nEffects are applied on DRUMS Stem.");
	a = player_react(v, GROOVE_EFFECT_LIST, list);
	fx_half(v, list, false, color_mix(rest, player_lighter(rest), a.hover));
	paint = panel_paint(v->p);
	mark_arrow_down(&paint, player_middle(list), 0.85f, white(v));
	player_tip(v, GROOVE_EFFECT_LIST, "DRUM RELEASE FX drop-down menu:\nSelect FX to apply.");
	return held;
}

struct groove_use groove_show(struct panel *p, struct rect r, struct groove *g)
{
	static const char bank[] = "DRUM LOOP BANK switching:\nSwitches Banks of DRUM SWAP.";
	struct player_view v = { p, r, g->tips, GROOVE_NOTHING };
	const struct rect inner = { r.x0 + 1, r.y0 + 1, r.x1 - 1, r.y1 };
	const float third = (float)(((int)floorf(inner.x1 - inner.x0) - 377) / 3);
	const struct panel_text label = { PANEL_FONT_BOLD, 9, white(&v) };
	const struct rect less = at(inner, 3 * third + 323, 30, 12, 18);
	const struct rect more = at(inner, 3 * third + 355, 30, 12, 18);
	struct groove_use used = { 0 };
	struct turns t = { &g->rest, &used, false };

	panel_rect(p, r, player_gray(&v, 0x141414));
	panel_rect(p, inner, color_rgb(p->light ? 0xf0f0f0 : 0x1e1e1e));
	choice(&v, GROOVE_BANK, at(inner, 10, 4, 18, 18), "A", !g->second_bank, bank);
	choice(&v, GROOVE_BANK + 1, at(inner, 30, 4, 18, 18), "B", g->second_bank, bank);
	for (uint32_t i = 0; i < GROOVE_SLOTS; i++)
		slot(&v, groove_slot_place(r, i), i, g, &t);

	choice(&v, GROOVE_SINGLE, at(inner, 10, 30, 60, 18), "SINGLE", !g->multi,
		"DRUM SWAP SINGLE MODE:\nPlays one DRUM SWAP SLOT.\nPlaying DRUM SWAP mutes ACTIVE STEM(DRUMS) of DECK.");
	choice(&v, GROOVE_MULTI, at(inner, 72, 30, 60, 18), "MULTI", g->multi, "DRUM SWAP MULTI MODE:\nPlays multiple DRUM SWAP SLOTs.");
	panel_write(p, &label, (struct point){ inner.x0 + third + 132, inner.y0 + 39 }, (struct point){ 0, 0.5f }, "GAIN", 4);
	knob(&v, GROOVE_GAIN, at(inner, third + 165, 30, 18, 18), &g->gain, true, &t);
	player_tip(&v, GROOVE_GAIN, "DRUM SWAP GAIN:\nAdjusts volume of all DRUM SWAP SLOTs of the entire DECK.");
	menu_button(&v, GROOVE_LOAD, at(inner, 2 * third + 183, 30, 18, 18), sign_folder, 14,
		"Load Drum Preset:\nLoads a Drum Preset on the BANK A and B DRUM SWAP SLOT.");
	menu_button(&v, GROOVE_SAVE, at(inner, 2 * third + 206, 30, 18, 18), sign_disk, 12,
		"Save Drum Preset:\nSaves BANK A and B DRUM SWAP SLOT audio as a Drum Preset.");
	used.held = effect(&v, at(inner, 3 * third + 224, 30, 90, 18), g);
	step_button(&v, GROOVE_SHORTER, less, -1, "DRUM RELEASE FX Beat Down button:\nChange the beat value to sync the effect sound with.");
	step_button(&v, GROOVE_LONGER, more, 1, "DRUM RELEASE FX Beat Up button:\nChange the beat value to sync the effect sound with.");
	fx_write(&v, (struct rect){ less.x1 - 2, less.y0, more.x0 + 2, less.y1 }, 10, white(&v), g->length);

	if (!t.now)
		g->rest = 0;
	used.clicked = v.clicked;
	return used;
}

//
// DRUM CAPTURE
//

uint32_t drum_capture_show(struct panel *p, struct rect r, const struct drum_capture *d)
{
	struct player_view v = { p, r, d->tips, GROOVE_NOTHING };
	const int height = (int)floorf(r.y1 - r.y0);
	const int lane = height / (d->decks ? (int)d->decks : 1);
	const struct rect length = at(r, 4, (float)((height - 14) / 2), 14, 14);
	const struct point corner = { length.x0 + 11.5f, length.y0 + 12 };
	struct panel_use a;
	struct color c;
	struct paint paint;
	char text[16];
	float k;

	// In the middle of the lane of its deck.
	for (uint32_t i = 0; i < d->decks; i++) {
		const uint32_t id = DRUM_CAPTURE_DECK + i;
		const struct rect b = at(r, 4, (float)((lane - 14) / 2 + (int)i * lane), 14, 14);

		a = player_react(&v, id, b);
		c = d->on == i + 1 ? player_color(&v, THEME_BLUE) : white(&v);
		sign_capture(&v, player_around((struct point){ b.x0 + 7, b.y0 + 6.5f }, 13.99f, 13), color_dim(c, shown(&a, true)));
		shine(&v, id, b, &a, true);
		player_tip(&v, id, "DRUM CAPTURE:\nYou can extract DRUMS Stem.\nClicking DRUM SWAP SLOT while DRUM CAPTURE is ON loads the extracted DRUMS Stem.");
	}

	a = player_react(&v, DRUM_CAPTURE_LENGTH, length);
	k = shown(&a, true);
	c = color_dim(white(&v), k);
	paint = panel_paint(p);
	paint_outline_inside(&paint, length, 2, 1, color_dim(player_gray(&v, 0x646464), k));
	snprintf(text, sizeof(text), "%u", d->beats);
	player_write(&v, (struct point){ length.x0 + 6.5f, length.y0 + 6.5f }, PANEL_FONT, 8, c, text, strlen(text));
	paint = panel_paint(p);
	paint_polygon(&paint, (struct point[]){ { corner.x - 1.5f, corner.y - 1 }, { corner.x + 1.5f, corner.y - 1 }, { corner.x, corner.y + 1 } }, 3, c);
	shine(&v, DRUM_CAPTURE_LENGTH, length, &a, true);
	player_tip(&v, DRUM_CAPTURE_LENGTH, "Change the DRUM CAPTURE length to 4, 8, 16, or 32 beats.");
	return v.clicked;
}
