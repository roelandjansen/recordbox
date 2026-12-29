#include "mixer.h"

#include <math.h>
#include <string.h>

#include "player_parts.h"

// The heights of letters are given with what is over and under them, as rekordbox does.
#define LETTERS(height) ((height) / 1.1172f)

#define ZERO 0.01f				// a knob below it is all the way to the left

// One deck of it.
struct strip {
	struct player_view *v;
	const struct mixer *m;
	const struct mixer_places *y;
	const struct mixer_column *x;
	struct mixer_deck *d;
	uint32_t first;				// its numbers begin after this one
};

//
// Places, measured from rekordbox's
//

struct mixer_places mixer_places(uint32_t layout)
{
	static const struct mixer_places all[] = {
		[MIXER_TWO] = {
			.columns = { { 0, 27, 27, 27, 45 }, { 1, 79, 79, 79, 59 } }, .count = 2,
			.trim = 20, .knobs = { 53, 86, 119 }, .label = 13.25f, .cue = 155, .stem = 234.5f,
			.fader_top = 173, .fader_bottom = 220.5f, .meter_top = 8, .meter_bottom = 137,
		},
		[MIXER_TWO_HIGH] = {
			.columns = { { 0, 82, 44, 44, 16 }, { 1, 167, 205, 205, 231 } }, .count = 2,
			.trim = 20, .knobs = { 20, 55, 90 }, .label = 12.75f, .cue = 55, .stem = 131,
			.fader_top = 74, .fader_bottom = 117, .meter_top = 8, .meter_bottom = 117,
		},
		[MIXER_FOUR] = {
			.columns = { { 2, 31, 31, 31, 11 }, { 0, 75, 75, 75, 55 }, { 1, 119, 119, 119, 99 }, { 3, 163, 163, 163, 143 } }, .count = 4,
			.number = 14, .trim = 42, .knobs = { 82, 122, 162 }, .label = 13.25f, .cue = 198, .stem = 362,
			.fader_top = 226, .fader_bottom = 343.5f, .meter_top = 30, .meter_bottom = 187,
		},
		[MIXER_FOUR_HIGH] = {
			.columns = { { 2, 33, 33, 33, 13 }, { 0, 95, 95, 95, 75 }, { 1, 157, 157, 157, 137 }, { 3, 219, 219, 219, 199 } }, .count = 4,
			.trim = 16, .knobs = { 48, 80, 112 }, .label = 12.75f, .cue = 142, .stem = 215,
			.fader_top = 160, .fader_bottom = 198.5f, .meter_top = 4, .meter_bottom = 144,
		},
	};

	return all[layout <= MIXER_FOUR_HIGH ? layout : MIXER_TWO];
}

static struct point place(const struct strip *s, float x, float y)
{
	return (struct point){ s->v->r.x0 + x, s->v->r.y0 + y };
}

static struct color white(const struct strip *s)
{
	return player_color(s->v, THEME_WHITE);
}

static void label(const struct strip *s, struct point at, float height, struct color c, const char *text)
{
	player_write(s->v, at, PANEL_FONT_BOLD, LETTERS(height), c, text, strlen(text));
}

//
// The knobs
//

static bool trim(const struct strip *s)
{
	const uint32_t name = s->first + MIXER_TRIM_NAME;
	const struct point at = place(s, s->x->trim, s->y->trim);
	const struct point below = { at.x, at.y + s->y->label };
	const struct color orange = color_rgb(0xffa300);
	float gain = s->d->gain;
	bool changed;

	if (s->d->gain_shows) {
		changed = player_knob(s->v, s->first + MIXER_GAIN, at, s->m->gain_rest, COLOR_NONE, orange, &gain) && s->d->loaded;
		if (changed)
			s->d->gain = gain;
		player_write(s->v, below, PANEL_FONT_BOLD, 8, orange, "A-GAIN", 6);
	} else {
		changed = player_knob(s->v, s->first + MIXER_TRIM, at, 0.5f, COLOR_NONE, white(s), &s->d->trim);
		label(s, below, 10, white(s), "TRIM");
	}
	if (panel_react(s->v->p, name, player_around(below, 36, 10), REACT_CLICK).clicked) {
		s->d->gain_shows = !s->d->gain_shows;
		changed = true;
	}
	panel_tip(s->v->p, name, s->d->amount, s->d->amount_length);
	return changed;
}

static bool knobs(const struct strip *s)
{
	static const char *const bands[MIXER_KNOBS] = { "HIGH", "MID", "LOW" };
	const char *const parts[MIXER_KNOBS] = { "VOCAL", s->m->bass_apart ? "INST/BA." : "INST", "DRUMS" };
	static const uint32_t colors[MIXER_KNOBS] = { 0x02da0c, 0xda1b02, 0x4655ff };
	const bool stem = s->d->stem;
	const bool narrow = stem && s->y->count > 2;
	bool changed = false;

	for (uint32_t i = 0; i < MIXER_KNOBS; i++) {
		const uint32_t name = s->first + MIXER_KNOB_NAME + i;
		const struct point at = place(s, s->x->knobs, s->y->knobs[i]);
		const struct point below = { at.x, at.y + s->y->label };
		const bool zero = s->d->knobs[i] < ZERO;

		changed |= player_knob(s->v, s->first + MIXER_KNOB + i, at, 0.5f, COLOR_NONE, stem ? color_rgb(colors[i]) : white(s), &s->d->knobs[i]);
		if (panel_react(s->v->p, name, player_around(below, 40, 10), REACT_CLICK).clicked) {
			s->d->knobs[i] = zero ? 0.5f : 0;
			changed = true;
		}
		label(s, below, narrow ? 8.5f : 10, zero ? color_rgb(0xe61e1e) : white(s), stem ? parts[i] : bands[i]);
		player_tip(s->v, name, "Click to change the value to [0]");
	}
	return changed;
}

//
// The rest
//

// A button that stays on, with this colour.
static bool button(const struct strip *s, uint32_t id, struct rect r, bool *on, struct color lit)
{
	const struct panel_use a = player_react(s->v, id, r);
	const struct color rest = player_color(s->v, THEME_BTN);

	player_fill(s->v, r, 2, *on ? lit : color_mix(rest, player_lighter(rest), a.hover));
	if (a.clicked)
		*on = !*on;
	return a.clicked;
}

static bool cue(const struct strip *s)
{
	const uint32_t id = s->first + MIXER_CUE;
	const struct point at = place(s, s->x->fader, s->y->cue);
	const bool was = s->d->cue;
	const bool changed = button(s, id, player_around(at, 32, 18), &s->d->cue, color_rgb(0xffa500));

	label(s, at, 10, player_color(s->v, was ? THEME_BG : THEME_WHITE), "CUE");
	player_tip(s->v, id, s->m->headphones ? "Headphones CUE" :
		"Headphones CUE.\nNo headphones output is set: choose one in Preferences > Audio > Input/Output (it needs a device with four or more outputs).");
	return changed;
}

static bool stem(const struct strip *s)
{
	const uint32_t id = s->first + MIXER_STEM;
	const struct point at = place(s, s->x->fader, s->y->stem);
	const bool changed = button(s, id, player_around(at, 32, 16), &s->d->stem, player_color(s->v, THEME_BLUE));

	player_write(s->v, at, PANEL_FONT_BOLD, 8.5f, white(s), "STEM", 4);
	player_tip(s->v, id, "STEM ISO Mode:\nSet to STEM ISO mode when set to on, enabling volume adjustment of each Stem. "
		"Set to EQ mode when set to off, enabling frequency band adjustment for HIGH/MID/LOW.");
	return changed;
}

// Marks at the middle and the bottom of its way, the level in blue below the handle.
static bool fader(const struct strip *s)
{
	const uint32_t id = s->first + MIXER_FADER;
	const struct point top = place(s, s->x->fader, s->y->fader_top);
	const float x = top.x;
	const float bottom = s->v->r.y0 + s->y->fader_bottom;
	const struct rect area = { x - 12, top.y - 4, x + 12, bottom + 4 };
	const struct panel_use a = panel_react(s->v->p, id, area, REACT_CLICK | REACT_DRAG);
	const struct color rail = player_gray(s->v, 0x323232);
	const bool jumps = a.double_clicked || (a.pressed && !a.clicked);
	bool changed = panel_slide(s->v->p, id, area, bottom, top.y, false, &s->d->fader);
	float at;

	if (a.double_clicked) {
		s->d->fader = 1;
		changed = true;
	}
	at = bottom - panel_glide(s->v->p, id, s->d->fader, jumps ? 0 : a.dragged ? INFINITY : 0.12f) * (bottom - top.y);
	s->d->fader_at = at;
	panel_rect(s->v->p, player_around((struct point){ x, (top.y + bottom) / 2 }, 20, 1), rail);
	panel_rect(s->v->p, player_around((struct point){ x, bottom }, 20, 1), rail);
	panel_rect(s->v->p, (struct rect){ x - 0.75f, top.y, x + 0.75f, bottom }, rail);
	panel_rect(s->v->p, (struct rect){ x - 0.75f, at, x + 0.75f, bottom }, player_color(s->v, THEME_BLUE));
	panel_rect(s->v->p, player_around((struct point){ x, at - 0.75f }, 24, 1.5f), color_mix(player_gray(s->v, 0x646464), white(s), a.hover));
	return changed;
}

// From -40 dB to 0: green up to -6, then orange, and red at the top.
static void meter(const struct strip *s)
{
	const struct point top = place(s, s->x->meter, s->y->meter_top);
	const float bottom = s->v->r.y0 + s->y->meter_bottom;
	const float level = s->d->level;
	const float full = fminf(fmaxf((level + 40) / 40, 0), 1);

	panel_rect(s->v->p, (struct rect){ top.x, top.y, top.x + 2, bottom }, player_gray(s->v, 0x323232));
	if (full > 0)
		panel_rect(s->v->p, (struct rect){ top.x, bottom - (bottom - top.y) * full, top.x + 2, bottom },
			color_rgb(level >= -0.1f ? 0xf00000 : level > -6 ? 0xff8c19 : 0x2dd728));
}

bool mixer_show(struct panel *p, struct rect r, struct mixer *m)
{
	struct player_view v = { p, r, true, 0 };
	const struct mixer_places places = mixer_places(m->layout);
	bool changed = false;

	panel_rect(p, r, player_color(&v, THEME_BG2));
	for (uint32_t i = 0; i < places.count; i++) {
		const struct mixer_column *x = &places.columns[i];
		const struct strip s = { &v, m, &places, x, &m->decks[x->deck], x->deck * MIXER_CONTROLS };
		const char number = (char)('1' + x->deck);

		if (places.number > 0)
			player_write(&v, place(&s, x->knobs, places.number), PANEL_FONT, LETTERS(14), white(&s), &number, 1);
		changed |= trim(&s);
		changed |= knobs(&s);
		changed |= cue(&s);
		changed |= fader(&s);
		meter(&s);
		if (m->stems)
			changed |= stem(&s);
	}
	return changed;
}
