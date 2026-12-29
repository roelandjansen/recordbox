#include "sampler.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

#define SLOT_HEIGHT 44
#define ARIAL (9.5f / 1.1172f)

static const struct point LEFT = { 0, 0.5f };

static struct rect at(float x, float y, float w, float h)
{
	return (struct rect){ x, y, x + w, y + h };
}

static struct color white(const struct player_view *v)
{
	return player_color(v, THEME_WHITE);
}

// A button for a word or a sign; blue while it is on.
static bool box(struct player_view *v, uint32_t id, struct rect r, const char *label, bool on, const char *what)
{
	const struct panel_use a = player_react(v, id, r);
	const struct color rest = player_color(v, THEME_BTN);

	player_fill(v, r, 2, on ? player_color(v, THEME_BLUE) : color_mix(rest, player_lighter(rest), a.hover));
	if (label)
		player_write(v, player_middle(r), PANEL_FONT_BOLD, 8, white(v), label, strlen(label));
	player_tip(v, id, what);
	return a.clicked;
}

static float slot_width(struct rect r)
{
	return floorf((r.x1 - r.x0 - 80) / 8);
}

struct rect sampler_slot_place(struct rect r, uint32_t n)
{
	const float column = (float)(n % 4);
	const float width = slot_width(r);
	const float x = n < 8 ? r.x0 + column * width + 4 : r.x1 + (column - 4) * width - 4;

	return at(x, r.y0 + SLOT_HEIGHT * (float)(n % 8 / 4) + 4, width, SLOT_HEIGHT);
}

//
// A slot
//

static void waveform(struct player_view *v, const struct sampler_slot *s, struct rect r)
{
	const size_t n = r.x1 - r.x0 > 1 ? (size_t)(r.x1 - r.x0 + 0.01f) : 1;
	const struct color played = player_gray(v, 0x5a5a5a);
	const struct color rest = player_gray(v, 0xc8c8c8);
	const struct paint paint = panel_paint(v->p);
	const float middle = (r.y0 + r.y1) / 2;

	for (size_t i = 0; i < n; i++) {
		const float half = fmaxf((float)s->wave[i * s->wave_length / n] / 255 * (r.y1 - r.y0) / 2, 0.5f);
		const float x = r.x0 + (float)i;
		const struct color c = s->playing && (float)i / (float)n < s->position ? played : rest;

		paint_gradient(&paint, (struct rect){ x, middle - half, x + 1, middle + half }, c, c);
	}
	if (s->playing) {
		const float x = r.x0 + (r.x1 - r.x0) * fminf(fmaxf(s->position, 0), 1);

		panel_rect(v->p, (struct rect){ x - 0.5f, r.y0 - 1, x + 0.5f, r.y1 + 1 }, color_rgb(0xe61e1e));
	}
}

// Its sample is dragged by the waveform, but not while it plays or the sequencer records.
static void sample(struct player_view *v, uint32_t n, const struct sampler_slot *s, struct rect r, bool recording)
{
	const struct panel_text style = { PANEL_FONT, 9.5f, player_color(v, THEME_DIM) };

	if (s->wave && s->wave_length) {
		waveform(v, s, r);
		if (s->name && !s->playing && !recording)
			panel_react(v->p, SAMPLER_WAVE + n, r, REACT_DRAG);
	} else if (s->loading) {
		panel_write(v->p, &style, (struct point){ r.x0, (r.y0 + r.y1) / 2 }, LEFT, "Loading…", strlen("Loading…"));
	}
}

// It has the colour of the sample.
static void play(struct player_view *v, uint32_t n, const struct sampler_slot *s, struct rect r)
{
	const struct panel_use a = panel_react(v->p, SAMPLER_PLAY + n, r, REACT_CLICK | REACT_DRAG);
	const float hover = panel_ease(v->p, SAMPLER_PLAY + n, PANEL_EASE_HOVER, a.hovered);
	const struct point c = player_middle(r);
	const struct point sign[] = { { c.x - 3, c.y - 4 }, { c.x + 4, c.y }, { c.x - 3, c.y + 4 } };
	struct paint paint;

	if (!s->name || !s->wave) {
		player_fill(v, r, 2, player_gray(v, 0x323232));
		return;
	}
	player_fill(v, r, 2, s->playing ? s->color : color_mix(s->color, player_lighter(s->color), hover));
	paint = panel_paint(v->p);
	paint_polygon(&paint, sign, 3, white(v));
	player_tip(v, SAMPLER_PLAY + n, "Play the sample. Shift + click stops it.");
	if (a.pressed)
		v->clicked = SAMPLER_PLAY + n;
}

static void eject(struct player_view *v, uint32_t id, struct rect r)
{
	const struct point c = player_middle(r);
	const struct point sign[] = { { c.x - 4, c.y + 0.5f }, { c.x, c.y - 4 }, { c.x + 4, c.y + 0.5f } };
	struct paint paint;

	box(v, id, r, NULL, false, "Eject");
	paint = panel_paint(v->p);
	paint_polygon(&paint, sign, 3, white(v));
	panel_rect(v->p, player_around((struct point){ c.x, c.y + 3 }, 8, 1.5f), white(v));
}

static void erase(struct player_view *v, uint32_t id, struct rect r)
{
	const struct panel_use a = player_react(v, id, r);
	struct paint paint;

	player_fill(v, r, 2, color_mix(player_gray(v, 0x323232), color_rgb(0x007de1), a.press));
	paint = panel_paint(v->p);
	mark_cross(&paint, player_middle(r), 3.5f, 1.4f, color_mix(player_color(v, THEME_DIM), white(v), a.press));
	player_tip(v, id, "Erase button:\nErase Sampler sequence per Sampler Slot.");
}

// The name of the sample, and its buttons, most of which are there only while the mouse is on the slot.
static void about(struct player_view *v, uint32_t n, const struct sampler_slot *s, struct rect r, uint32_t mode)
{
	const struct panel_text style = { PANEL_FONT, 10.5f, white(v) };
	const bool all = s->editing || panel_mouse_in(v->p, r);
	const struct rect right = at(r.x1 - 47, r.y0 + 23, 30, 14);
	const float x = r.x0 + (all ? 74 : mode == SAMPLER_MUTES ? 54 : 38);

	player_long(v, SAMPLER_NAME + n, &style, (struct point){ x, r.y0 + 31 }, r.x1 - (all || mode == SAMPLER_ERASES ? 49 : 15), s->name, s->name_length);
	if (all || mode == SAMPLER_MUTES)
		box(v, SAMPLER_MUTE + n, at(r.x0 + 34, r.y0 + 23, 16, 14), "M", s->muted, "Mute");
	if (mode == SAMPLER_ERASES)
		erase(v, SAMPLER_ERASE + n, right);
	if (all) {
		eject(v, SAMPLER_EJECT + n, at(r.x0 + 54, r.y0 + 23, 16, 14));
		if (mode != SAMPLER_ERASES)
			box(v, SAMPLER_EDIT + n, right, "EDIT", s->editing, "EDIT");
	}
}

static void slot(struct player_view *v, uint32_t n, const struct sampler_slots *all)
{
	const struct sampler_slot *s = &all->slots[n];
	const struct rect r = sampler_slot_place(v->r, n);
	const struct rect face = { r.x0 + 4, r.y0 + 4, r.x1 - 4, r.y1 - 4 };
	const struct rect meter = at(r.x1 - 11, r.y0 + 6, 4, 32);

	if (n >= all->count) {
		panel_rect(v->p, face, player_gray(v, 0x141414));
		return;
	}
	panel_rect(v->p, face, player_color(v, THEME_SLOT));
	if (!s->name)
		panel_react(v->p, SAMPLER_EMPTY + n, face, REACT_CLICK);
	panel_rect(v->p, meter, player_gray(v, 0x323232));
	if (s->level > 0)
		panel_rect(v->p, (struct rect){ meter.x0, meter.y1 - 32 * fminf(s->level, 1), meter.x1, meter.y1 }, color_rgb(0x1ec81e));
	sample(v, n, s, at(r.x0 + 6, r.y0 + 6, r.x1 - r.x0 - 29, 16), all->recording);
	play(v, n, s, at(r.x0 + 6, r.y0 + 23, 26, 14));
	if (s->name)
		about(v, n, s, r, all->mode);
}

uint32_t sampler_slots_show(struct panel *p, struct rect r, const struct sampler_slots *s)
{
	struct player_view v = { p, r, s->tips, SAMPLER_NOTHING };

	panel_rect(p, r, color_rgb(p->light ? 0xf0f0f0 : 0x1e1e1e));
	panel_rect(p, (struct rect){ r.x0, r.y0, r.x1, r.y0 + 1 }, player_color(&v, THEME_BG));
	for (uint32_t n = 0; n < SAMPLER_PADS; n++)
		slot(&v, n, s);
	return v.clicked;
}

//
// The controls of the sampler
//

// `corner`: the left of the 80 points between the slots, and the top.
static bool gain(struct player_view *v, struct point corner, struct sampler *s)
{
	const struct point knob = { corner.x + 22, corner.y + 21 };
	const bool changed = player_knob(v, SAMPLER_GAIN, knob, 0.5f, player_color(v, THEME_BLUE), white(v), &s->gain);

	player_write(v, (struct point){ knob.x, corner.y + 36 }, PANEL_FONT, ARIAL, player_gray(v, 0x969696), "GAIN", 4);
	return changed;
}

static void cue(struct player_view *v, struct point corner, const struct sampler *s)
{
	const struct rect r = at(corner.x + 7, corner.y + 47.5f, 30, 14);
	const struct panel_use a = player_react(v, SAMPLER_CUE, r);
	const struct color rest = player_gray(v, 0x323232);

	player_fill(v, r, 2, s->cue ? color_rgb(0xffa500) : color_mix(rest, player_lighter(rest), a.hover));
	player_write(v, (struct point){ corner.x + 22, corner.y + 53.5f }, PANEL_FONT, ARIAL,
		s->cue ? player_color(v, THEME_BG) : player_gray(v, 0x969696), "CUE", 3);
	player_tip(v, SAMPLER_CUE, s->headphones ? "Headphones CUE of the sampler" :
		"Headphones CUE of the sampler.\nNo headphones output is set: choose one in Preferences > Audio > Input/Output.");
}

static bool volume(struct player_view *v, struct point corner, struct sampler *s)
{
	const struct rect r = at(corner.x + 46, corner.y + 14.5f, 26, 47);
	const struct panel_use a = panel_react(v->p, SAMPLER_VOLUME, r, REACT_CLICK | REACT_DRAG);
	const float top = r.y0 + 3.5f;
	const float bottom = r.y1 - 2;
	const float x = (r.x0 + r.x1) / 2;
	const bool changed = panel_slide(v->p, SAMPLER_VOLUME, r, bottom, top, false, &s->volume);
	const float y = bottom - s->volume * (bottom - top);
	const struct color rail = player_gray(v, 0x323232);

	for (int i = 19; i < 40; i += 20)
		panel_rect(v->p, (struct rect){ r.x0, top + (float)i, r.x1, top + (float)i + 1 }, rail);
	panel_rect(v->p, (struct rect){ x - 1, top, x + 1, bottom }, rail);
	panel_rect(v->p, (struct rect){ x - 1, y, x + 1, bottom }, player_color(v, THEME_BLUE));
	panel_rect(v->p, player_around((struct point){ x, y }, 26, 2), color_mix(player_gray(v, 0x646464), white(v), a.hover));
	player_tip(v, SAMPLER_VOLUME, "Sampler volume");
	return changed;
}

// The hundredths are smaller.
static void bpm(struct player_view *v, const struct sampler *s)
{
	const struct rect r = at(v->r.x0 + (v->r.x1 - v->r.x0) / 2 - 28, v->r.y0 + 64.5f, 52, 20);
	const struct panel_text big = { PANEL_FONT_BOLD, 16.5f, white(v) };
	const struct panel_text small = { PANEL_FONT_BOLD, 12.5f, white(v) };
	const struct point c = player_middle(r);
	const char *dot;
	struct rect area;
	size_t whole;
	char text[32];
	float x;

	panel_react(v->p, SAMPLER_BPM, r, s->typing ? 0 : REACT_CLICK | REACT_DRAG);
	player_tip(v, SAMPLER_BPM, "Sampler BPM");
	if (s->typing)
		return;
	snprintf(text, sizeof(text), "%.2f", (double)s->bpm);
	dot = strchr(text, '.');
	if (!dot)
		dot = text + strlen(text);
	whole = (size_t)(dot - text);
	x = c.x - (panel_width(v->p, &big, text, whole) + panel_width(v->p, &small, dot, strlen(dot))) / 2;
	area = panel_write(v->p, &big, (struct point){ x, c.y }, LEFT, text, whole);
	panel_write(v->p, &small, (struct point){ area.x1, area.y1 - 1 }, (struct point){ 0, 1 }, dot, strlen(dot));
}

static void step(struct player_view *v, const struct sampler *s, bool faster)
{
	const float middle = v->r.x0 + (v->r.x1 - v->r.x0) / 2;
	const struct rect r = at(middle + (faster ? -22 : 2), v->r.y1 - 28, 20, 20);
	const uint32_t id = faster ? SAMPLER_FASTER : SAMPLER_SLOWER;
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK | REACT_DRAG);
	const float hover = panel_ease(v->p, id, PANEL_EASE_HOVER, a.hovered && !s->follows);
	const struct color rest = player_gray(v, 0x282828);
	const struct color sign = s->follows ? player_gray(v, 0x424242) : white(v);

	player_fill(v, r, 1, color_mix(rest, player_lighter(rest), hover));
	panel_rect(v->p, player_around(player_middle(r), 10, 1.5f), sign);
	if (faster)
		panel_rect(v->p, player_around(player_middle(r), 1.5f, 10), sign);
	player_tip(v, id, s->follows ? "The BPM is that of the master deck (BPM SYNC)" : faster ? "Raise the BPM; hold for more" : "Lower the BPM; hold for more");
	if (a.pressed && !s->follows)
		v->clicked = id;
}

static void banks(struct player_view *v, const struct sampler *s)
{
	const struct panel_text style = { PANEL_FONT_BOLD, 9.5f, player_gray(v, 0xc8c8c8) };
	const struct color rest = player_gray(v, 0x282828);

	panel_write(v->p, &style, (struct point){ v->r.x0 + 6, v->r.y1 - 13 }, LEFT, "BANK", 4);
	for (uint32_t i = 0; i < 4; i++) {
		const struct rect r = at(v->r.x0 + 43 + 28 * (float)i, v->r.y1 - 19, 22, 10);
		const struct panel_use a = panel_react(v->p, SAMPLER_BANK + i, r, REACT_CLICK);
		const char what[] = { 'B', 'A', 'N', 'K', ' ', (char)('1' + i), 0 };

		player_fill(v, r, 1, i == s->bank ? player_color(v, THEME_BLUE) : color_mix(rest, player_lighter(rest), a.hover));
		player_tip(v, SAMPLER_BANK + i, what);
		if (a.pressed && i != s->bank)
			v->clicked = SAMPLER_BANK + i;
	}
}

static void word(struct player_view *v, uint32_t id, struct rect r, const char *label, bool on, const char *what)
{
	const struct panel_use a = player_react(v, id, r);

	player_write(v, player_middle(r), PANEL_FONT_BOLD, 9.5f,
		on ? player_color(v, THEME_BLUE) : color_mix(player_gray(v, 0x8c8c8c), white(v), a.hover), label, strlen(label));
	player_tip(v, id, what);
}

struct sampler_use sampler_show(struct panel *p, struct rect r, struct sampler *s)
{
	struct player_view v = { p, r, s->tips, SAMPLER_NOTHING };
	const struct point corner = { r.x0 + floorf((r.x1 - r.x0 - 80) / 2), r.y0 };
	const float right = r.x0 + 4 * slot_width(r);
	bool changed;

	changed = gain(&v, corner, s);
	cue(&v, corner, s);
	changed |= volume(&v, corner, s);
	bpm(&v, s);
	step(&v, s, true);
	step(&v, s, false);
	banks(&v, s);
	word(&v, SAMPLER_QUANTIZE, at(right - 213, r.y1 - 22, 15, 16), "Q", s->quantize, "QUANTIZE: samples start on the sampler's next beat");
	word(&v, SAMPLER_SYNC, at(right - 180, r.y1 - 20, 68, 10), "BPM SYNC", s->sync, "BPM SYNC: the sampler follows the master deck's BPM");
	word(&v, SAMPLER_MASTER, at(right - 92, r.y1 - 20, 51, 10), "MASTER", s->master,
		"MASTER: the sampler deck becomes the sync master; decks with BEAT SYNC follow its BPM and beats");
	if (s->headphones)
		box(&v, SAMPLER_OUTPUT, at(right - 306, r.y1 - 22, 74, 14), s->to_headphones ? "HEADPHONES" : "MASTER OUT", false,
			"Select audio output of the sampler deck.");
	return (struct sampler_use){ v.clicked, changed };
}

//
// The panel for a sample
//

static void once(const struct player_view *v, struct point c)
{
	const struct paint paint = panel_paint(v->p);
	const struct point head[] = { { c.x + 0.5f, c.y - 3 }, { c.x + 4, c.y }, { c.x + 0.5f, c.y + 3 } };

	paint_straight(&paint, (struct point){ c.x - 5, c.y }, (struct point){ c.x + 3, c.y }, 1.2f, white(v));
	paint_straight(&paint, (struct point){ c.x + 5, c.y - 4 }, (struct point){ c.x + 5, c.y + 4 }, 1.2f, white(v));
	paint_polygon(&paint, head, 3, white(v));
}

static void loop(const struct player_view *v, struct point c)
{
	const struct paint paint = panel_paint(v->p);
	struct point ring[11];
	struct point end;

	for (int i = 0; i < 11; i++) {
		const float angle = (40 + 28 * (float)i) * 0.017453292f;

		ring[i] = (struct point){ c.x + cosf(angle) * 5.5f, c.y + sinf(angle) * 3.5f };
	}
	end = ring[10];
	paint_line(&paint, ring, 11, 1.2f, white(v));
	paint_polygon(&paint, (struct point[]){ { end.x - 3, end.y - 1 }, { end.x + 1.5f, end.y - 2.5f }, { end.x + 0.5f, end.y + 2.5f } }, 3, white(v));
}

static void gate(const struct player_view *v, struct point c)
{
	const struct paint paint = panel_paint(v->p);
	const struct point line[] = { { c.x - 6, c.y + 3 }, { c.x - 3, c.y + 3 }, { c.x - 3, c.y - 3 }, { c.x + 3, c.y - 3 }, { c.x + 3, c.y + 3 }, { c.x + 6, c.y + 3 } };

	paint_line(&paint, line, 6, 1.2f, white(v));
}

// Only for a sample that is looped.
static void looped(struct player_view *v, uint32_t id, struct rect r, const char *label, bool on, bool enabled, const char *what)
{
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK);
	const float hover = panel_ease(v->p, id, PANEL_EASE_HOVER, a.hovered && enabled);
	const struct color rest = player_color(v, THEME_BTN);

	player_fill(v, r, 2, on && enabled ? player_color(v, THEME_BLUE) : color_mix(rest, player_lighter(rest), hover));
	player_write(v, player_middle(r), PANEL_FONT_BOLD, 8, enabled ? white(v) : player_gray(v, 0x424242), label, strlen(label));
	player_tip(v, id, what);
	if (a.clicked && enabled)
		v->clicked = id;
}

uint32_t sampler_edit_show(struct panel *p, struct rect r, struct sampler_edit *s)
{
	struct player_view v = { p, r, s->tips, SAMPLER_NOTHING };
	const float x = r.x0 + 2 + floorf(fmaxf((r.x1 - r.x0 - 146) / 2, 0));
	const float y = r.y0;
	const struct rect earlier = at(x + 4, y + 64, 30, 14);
	const struct rect later = at(x + 38, y + 64, 30, 14);
	struct paint paint = panel_paint(p);
	char text[32] = "---.--";

	// The slots below it get no clicks.
	panel_react(p, SAMPLER_EDIT_BACK, r, REACT_CLICK);
	paint_rect(&paint, r, 2, player_gray(&v, 0x141414));
	paint_outline_inside(&paint, r, 2, 1, player_gray(&v, 0x3c3c3c));

	box(&v, SAMPLER_EDIT_ONCE, at(x + 4, y + 8, 20, 14), NULL, !s->looped, "One-shot: the sample plays once");
	once(&v, (struct point){ x + 14, y + 15 });
	box(&v, SAMPLER_EDIT_LOOP, at(x + 25, y + 8, 21, 14), NULL, s->looped, "Loop: the sample repeats; only loop samples follow the sampler's BPM");
	loop(&v, (struct point){ x + 35.5f, y + 15 });
	box(&v, SAMPLER_EDIT_GATE, at(x + 50, y + 8, 18, 14), NULL, s->gate, "Gate: the sample sounds only while its PLAY button is held");
	gate(&v, (struct point){ x + 59, y + 15 });
	looped(&v, SAMPLER_EDIT_TEMPO, at(x + 74, y + 8, 30, 14), "MT", s->tempo, s->looped, "MASTER TEMPO: the sample keeps its pitch when its tempo changes");
	looped(&v, SAMPLER_EDIT_SYNC, at(x + 108, y + 8, 30, 14), "SYNC", s->sync, s->looped, "SYNC: the loop sample follows the sampler's BPM");

	if (player_knob(&v, SAMPLER_EDIT_GAIN, (struct point){ x + 37, y + 41 }, 0.5f, COLOR_NONE, white(&v), &s->gain))
		v.clicked = SAMPLER_EDIT_GAIN;
	player_write(&v, (struct point){ x + 38, y + 55.5f }, PANEL_FONT_BOLD, 8, player_gray(&v, 0x8c8c8c), "GAIN", 4);
	if (s->bpm > 0)
		snprintf(text, sizeof(text), "%.2f", (double)s->bpm);
	player_write(&v, (struct point){ x + 107, y + 44 }, PANEL_FONT_BOLD, 13, s->bpm > 0 ? white(&v) : player_gray(&v, 0x646464), text, strlen(text));

	box(&v, SAMPLER_EDIT_EARLIER, earlier, NULL, false, "Move the start point 1 ms earlier");
	paint = panel_paint(p);
	mark_chevron(&paint, player_middle(earlier), 0.9f, -1, white(&v));
	box(&v, SAMPLER_EDIT_LATER, later, NULL, false, "Move the start point 1 ms later");
	paint = panel_paint(p);
	mark_chevron(&paint, player_middle(later), 0.9f, 1, white(&v));
	box(&v, SAMPLER_EDIT_HALF, at(x + 74, y + 64, 30, 14), "/2", false, "Halve the sample's BPM");
	box(&v, SAMPLER_EDIT_DOUBLE, at(x + 108, y + 64, 30, 14), "x2", false, "Double the sample's BPM");
	return v.clicked;
}
