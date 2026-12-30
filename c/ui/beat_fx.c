#include "beat_fx.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

struct view {
	struct player_view v;
	struct beat_fx *f;
	bool tall;
	uint32_t first;			// what is added to the numbers of the controls
	uint32_t turned;
};

static struct color white(const struct view *w)
{
	return player_color(&w->v, THEME_WHITE);
}

static void knob(struct view *w, uint32_t id, struct point at, float *value, const char *what)
{
	if (fx_knob(&w->v, id, at, 7.6f, false, value, what).changed)
		w->turned = id;
}

//
// A unit
//

static void assign(struct view *w, struct fx_lay l, uint32_t assigned)
{
	static const char names[] = "12S34M";

	for (uint32_t i = 0; i < 6; i++) {
		const struct rect r = fx_at(l, 65 + 18 * (float)(i % 3), (w->tall ? 20 : 8) + 18 * (float)(i / 3), 17, 17);
		const bool enabled = (i != 3 && i != 4) || w->f->four_decks;
		const char *what = !enabled ? "Decks 3 and 4 are in the 4Deck layout." : i == 2 ? "Puts the effects on the sampler." :
			i == 5 ? "Puts the effects on the master." : "Puts the effects on this deck.";

		fx_button(&w->v, w->first + BEAT_FX_ASSIGN + i, r, 9, (struct fx_text){ names + i, 1 }, assigned >> i & 1, enabled, what);
	}
}

static void modes(struct view *w, struct fx_lay l, bool single)
{
	const struct rect many = fx_at(l, 134, w->tall ? 15 : 5, 20, 20);
	const struct rect one = fx_at(l, 134, w->tall ? 39 : 25, 20, 20);

	fx_mode(&w->v, w->first + BEAT_FX_MULTI, fx_inside(many, 0.75f, 0.75f), 3, !single,
		"Beat FX multi-mode:\nThis mode allows to use up to three effects simultaneously.");
	fx_mode(&w->v, w->first + BEAT_FX_SINGLE, fx_inside(one, 0.75f, 0.75f), 1, single,
		"Beat FX single-mode:\nThis mode allows to use one effect with five parameters.");
}

static void slot(struct view *w, struct fx_lay unit, uint32_t n, struct beat_fx_slot *s)
{
	static const float OFFSETS[] = { 0, 95, 188, 0 };
	static const float CAPTIONS[] = { 161, 258, 351, 161 };
	const struct fx_lay l = fx_section(unit, 157, 283);
	const uint32_t id = w->first + 5 * n;
	const float dx = OFFSETS[n];
	const float top = w->tall ? 8 : 2;
	const float x = (w->tall ? 191 : 190) + dx;
	const float y = w->tall ? 49 : 29;
	const struct rect list = fx_at(l, 233 + dx, top, w->tall ? 18 : 16, 18);
	struct rect name = fx_at(l, 163 + dx, top, 70, 18);

	name.x1 -= 2;
	fx_button(&w->v, id + BEAT_FX_NAME, name, 8.75f, s->name, s->on, true, "Turns the effect on/off.");
	fx_list(&w->v, id + BEAT_FX_LIST, list, player_middle(list), 0.85f, "Select the effect.");
	knob(w, id + BEAT_FX_LEVEL, player_middle(fx_at(l, 167 + dx, w->tall ? 47 : 25, 20, 20)), &s->level, "LEVEL/DEPTH of the effect.");
	if (w->tall) {
		const struct rect beat = n % 3 == 0 ? fx_at(l, 201, 36, 40, 11) : fx_at(l, x + 2, 36, 56, 11);

		fx_write(&w->v, fx_at(l, CAPTIONS[n], 36, 32, 11), 8, white(w), fx_word("L/D"));
		fx_write(&w->v, beat, 8, white(w), fx_word(s->percent ? "%" : s->beats ? "BEAT" : ""));
	}
	fx_arrow(&w->v, id + BEAT_FX_LESS, fx_at(l, x, y, 15, 16), -1, s->less, "The value before.");
	fx_write(&w->v, fx_at(l, x + 2, y, 56, 16), 9, s->beats || s->percent ? white(w) : player_color(&w->v, THEME_OFF), s->value);
	fx_arrow(&w->v, id + BEAT_FX_MORE, fx_at(l, x + 45, y, 15, 16), 1, s->more, "The next value.");
}

// A knob, what it is for or its value above it, and the button at its right.
static void single(struct view *w, struct fx_lay l, uint32_t n, struct beat_fx_knob *k)
{
	const float dx = 88 * (float)n;
	const struct rect place = w->tall ? fx_at(l, n ? 355 : 266, 49 + (float)n, 16, 16) : fx_at(l, 267 + dx, 29, 16, 16);
	struct rect button = w->tall ? fx_at(l, n ? 381 : 288, 48, 51, 18) : fx_at(l, n ? 380 : 287, 28 - (float)n, 50, 18);

	if (k->name.length) {
		const uint32_t id = w->first + BEAT_FX_KNOB + n;
		const struct fx_turned t = fx_knob(&w->v, id, player_middle(place), 6, k->middle, &k->value, NULL);

		if (t.changed)
			w->turned = id;
		fx_write(&w->v, fx_at(l, 249 + dx, w->tall ? 36 : 14, 56, 11), 8, white(w), t.active ? k->shown : k->name);
	} else {
		fx_knob_none(&w->v, player_middle(place), 6);
	}
	button.x1 -= 2;
	if (k->button.length)
		fx_button(&w->v, w->first + BEAT_FX_BUTTON + n, button, 8, k->button, k->on, true, "Turns this part of the effect on/off.");
}

// A camera: it keeps how the knobs and buttons are.
static void keep(struct view *w, struct fx_lay l, bool kept)
{
	const struct rect r = w->tall ? fx_at(l, 385, 5, 46, 18) : fx_at(l, 415, 2, 20, 18);
	const struct color color = kept ? color_rgb(0x3c8cff) : white(w);
	const struct point at = { player_middle(r).x, player_middle(r).y + 0.5f };
	const struct rect body = player_around(at, 12, 8);
	struct paint paint;

	fx_button(&w->v, w->first + BEAT_FX_KEEP, r, 8, fx_word(""), false, true,
		"Snapshot: saves the positions of the knobs and buttons for this effect.");
	paint = panel_paint(w->v.p);
	paint_outline_inside(&paint, body, 1.5f, 1, color);
	paint_disc(&paint, at, 2, COLOR_NONE, 1, color);
	panel_rect(w->v.p, (struct rect){ body.x0 + 2, body.y0 - 1.5f, body.x0 + 6, body.y0 }, color);
}

//
// Release and tempo
//

static void release(struct view *w, struct fx_lay l, const struct beat_fx_release *s, bool shared)
{
	const float top = w->tall ? 7 : 4;
	const float beat = w->tall ? 31 : 26;
	const struct rect button = fx_inside(fx_at(l, 15, top, 66, 18), 0.5f, 0);
	const struct panel_use a = panel_react(w->v.p, w->first + BEAT_FX_RELEASE, button, REACT_CLICK | REACT_DRAG);
	const bool held = s->held || a.held;
	const float lit = held ? 1 : a.press;
	const uint32_t id = w->first + BEAT_FX_RELEASE_LIST;
	const struct color rest = player_color(&w->v, THEME_BTN);
	struct rect list = fx_inside(fx_at(l, 81, top, 16, 18), 0, 0.5f);
	struct rect value = fx_at(l, 22, beat, 56, 16);
	struct panel_use b;
	struct paint paint;

	player_fill(&w->v, button, 2, player_gray(&w->v, 0x1e1e1e));
	paint = panel_paint(w->v.p);
	paint_outline_inside(&paint, button, 2, 1, color_mix(color_rgb(0x646464), player_color(&w->v, THEME_BLUE), lit));
	fx_write(&w->v, button, 8.75f, color_mix(white(w), color_rgb(0x3c8cff), lit), s->name);
	player_tip(&w->v, w->first + BEAT_FX_RELEASE, shared ? "MASTER RELEASE FX: on while the button is held." : "RELEASE FX: on while the button is held.");

	list.x0 += 1.5f;
	b = panel_react(w->v.p, id, list, held ? 0 : REACT_CLICK);
	player_fill(&w->v, list, 2, color_mix(rest, player_lighter(rest), b.hover));
	paint = panel_paint(w->v.p);
	mark_arrow_down(&paint, player_middle(list), 0.85f, held ? player_color(&w->v, THEME_OFF) : white(w));
	if (b.clicked)
		w->v.clicked = id;
	player_tip(&w->v, id, "Select the RELEASE FX.");

	fx_arrow(&w->v, w->first + BEAT_FX_RELEASE_LESS, fx_at(l, 20, beat, 15, 16), -1, s->less, "Shorter.");
	value.y0 -= 0.5f;
	value.y1 -= 0.5f;
	fx_write(&w->v, value, 8.5f, white(w), s->value);
	fx_arrow(&w->v, w->first + BEAT_FX_RELEASE_MORE, fx_at(l, 65, beat, 15, 16), 1, s->more, "Longer.");
}

static void tempo(struct view *w, struct fx_lay l, const struct beat_fx_release *s)
{
	const float h = w->tall ? 20 : 18;
	struct rect automatic = fx_inside(fx_at(l, 6, w->tall ? 6 : 3.5f, 88, h), 0.5f, 1);
	struct rect tap = fx_inside(fx_at(l, 6, w->tall ? 30 : 25, 88, h), 0.5f, 1);
	char text[32] = "TAP";

	automatic.x1 -= 0.75f;
	tap.x1 -= 0.75f;
	if (!s->automatic)
		snprintf(text, sizeof(text), "TAP  %.1f", (double)s->bpm);
	fx_choice(&w->v, w->first + BEAT_FX_AUTO, automatic, fx_word("AUTO"), s->automatic, "The effects follow the BPM of the deck.");
	if (fx_choice(&w->v, w->first + BEAT_FX_TAP, tap, fx_word(text), !s->automatic, "Tap the tempo for the effects."))
		w->v.clicked = w->first + BEAT_FX_TAP;
	else if (w->v.clicked == w->first + BEAT_FX_TAP)
		w->v.clicked = BEAT_FX_NOTHING;
}

static void unit(struct view *w, struct fx_lay l, uint32_t n)
{
	struct beat_fx_unit *u = &w->f->units[n];
	const struct panel_text title = { PANEL_FONT_BOLD, 12.5f, player_gray(&w->v, 0x8c8c8c) };
	const char name[] = { 'F', 'X', (char)('1' + n) };

	panel_write(w->v.p, &title, (struct point){ l.x + 10.5f, l.y + (w->tall ? 38 : 12) }, (struct point){ 0, 0.5f }, name, 3);
	assign(w, l, u->assigned);
	modes(w, l, u->single);
	if (u->single) {
		const struct fx_lay own = fx_section(l, 157, 283);

		slot(w, l, 3, &u->slots[3]);
		single(w, own, 0, &u->knobs[0]);
		single(w, own, 1, &u->knobs[1]);
		keep(w, own, u->kept);
	} else {
		for (uint32_t i = 0; i < 3; i++)
			slot(w, l, i, &u->slots[i]);
	}
}

struct beat_fx_use beat_fx_show(struct panel *p, struct rect r, struct beat_fx *f)
{
	const struct fx_lay row = fx_row(r);
	const float width = f->shared ? 541 : 639;
	const struct fx_lay units[] = { fx_part(row, 0, 0, width), fx_part(row, f->shared ? 739 : 641, 0, width) };
	struct view w = { { p, r, f->tips, BEAT_FX_NOTHING }, f, r.y1 - r.y0 > 49.5f, 0, BEAT_FX_NOTHING };
	const float y = w.tall ? 11 : 0;
	const float left = fx_at(row, 0, 0, width, 0).x1;
	const struct color back = player_color(&w.v, THEME_BG);

	panel_rect(p, r, player_gray(&w.v, 0x1e1e1e));
	if (f->shared) {
		const float from = row.x + floorf(width * row.k);

		panel_rect(p, (struct rect){ from, r.y0, from + 2, r.y1 }, back);
		panel_rect(p, (struct rect){ units[1].x - 2, r.y0, units[1].x, r.y1 }, back);
	} else {
		panel_rect(p, (struct rect){ left, r.y0, units[1].x, r.y1 }, back);
	}
	for (uint32_t n = 0; n < BEAT_FX_UNITS; n++) {
		w.first = BEAT_FX_NEXT * n;
		unit(&w, units[n], n);
		if (!f->shared)
			release(&w, fx_part(units[n], 441, y, 99), &f->units[n].release, false);
		tempo(&w, fx_part(units[n], f->shared ? 442 : 540, y, 99), &f->units[n].release);
	}
	if (f->shared) {
		w.first = BEAT_FX_NEXT * BEAT_FX_UNITS;
		release(&w, fx_part(row, 542, w.tall ? 12 : 0, 98), &f->release, true);
		tempo(&w, fx_part(row, w.tall ? 639 : 640, w.tall ? 12 : 0, 98), &f->release);
	}
	return (struct beat_fx_use){ w.v.clicked, w.turned };
}
