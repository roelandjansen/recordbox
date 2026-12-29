#include "player_parts.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

static const struct point CENTER = { 0.5f, 0.5f };

struct rect player_around(struct point at, float w, float h)
{
	return (struct rect){ at.x - w / 2, at.y - h / 2, at.x + w / 2, at.y + h / 2 };
}

struct point player_middle(struct rect r)
{
	return (struct point){ (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2 };
}

struct color player_gray(const struct player_view *v, uint32_t rgb)
{
	return theme_gray(rgb, v->p->light);
}

struct color player_color(const struct player_view *v, enum theme_color c)
{
	return panel_color(v->p, c);
}

static uint8_t add(uint8_t v)
{
	return v > 235 ? 255 : (uint8_t)(v + 20);
}

struct color player_lighter(struct color c)
{
	return (struct color){ add(c.r), add(c.g), add(c.b), 255 };
}

void player_fill(const struct player_view *v, struct rect r, float radius, struct color c)
{
	const struct paint paint = panel_paint(v->p);

	paint_rect(&paint, r, radius, c);
}

void player_write(const struct player_view *v, struct point at, enum panel_font font, float size, struct color c, const char *s, size_t length)
{
	const struct panel_text style = { font, size, c };

	panel_write(v->p, &style, at, CENTER, s, length);
}

void player_caption(const struct player_view *v, struct point at, float align, struct color c, const char *s)
{
	const struct panel_text style = { PANEL_FONT_BOLD, 8.8f, c };

	panel_write(v->p, &style, at, (struct point){ align, 0.5f }, s, strlen(s));
}

void player_tip(const struct player_view *v, uint32_t id, const char *s)
{
	if (v->tips)
		panel_tip(v->p, id, s, strlen(s));
}

struct panel_use player_react(struct player_view *v, uint32_t id, struct rect r)
{
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK);

	if (a.clicked)
		v->clicked = id;
	return a;
}

void player_face(const struct player_view *v, struct rect r, float radius, const struct panel_use *a, struct color rest, struct color down)
{
	player_fill(v, r, radius, color_mix(color_mix(rest, player_lighter(rest), a->hover), down, a->press));
}

void player_button(struct player_view *v, uint32_t id, struct rect r, struct color rest)
{
	const struct panel_use a = player_react(v, id, r);

	player_face(v, r, 3, &a, rest, color_dim(rest, 0.7f));
}

struct paint player_sign(struct player_view *v, uint32_t id, struct rect r, struct color rest, const char *what)
{
	const struct panel_use a = player_react(v, id, r);

	player_face(v, r, 2, &a, rest, color_dim(rest, 0.7f));
	player_tip(v, id, what);
	return panel_paint(v->p);
}

void player_toggle(struct player_view *v, uint32_t id, struct rect r, bool on, const char *label, const char *what)
{
	const struct panel_use a = player_react(v, id, r);
	const float lit = panel_ease(v->p, id, PANEL_EASE_STATE, on);
	const struct color rest = color_mix(player_color(v, THEME_BG2), player_gray(v, 0x2a2a2a), a.hover);

	player_fill(v, r, 2, color_mix(rest, player_color(v, THEME_BLUE), lit));
	if (lit < 1) {
		const struct paint paint = panel_paint(v->p);

		paint_outline_inside(&paint, r, 2, 1, color_fade(player_color(v, THEME_OFF), 1 - lit));
	}
	player_caption(v, player_middle(r), 0.5f, player_color(v, THEME_WHITE), label);
	player_tip(v, id, what);
}

void player_lamp(struct player_view *v, uint32_t id, struct rect r, bool lit, const char *label, const char *what)
{
	const struct panel_use a = player_react(v, id, r);

	if (lit)
		player_fill(v, r, 2, player_color(v, THEME_BLUE));
	else
		player_face(v, r, 2, &a, player_color(v, THEME_BTN), player_color(v, THEME_BG2));
	player_caption(v, player_middle(r), 0.5f, player_color(v, THEME_WHITE), label);
	player_tip(v, id, what);
}

// The ring, and the face inside it.
static struct paint disc(const struct player_view *v, struct point at, float k, struct color ring, struct color face)
{
	const struct paint paint = panel_paint(v->p);

	paint_disc(&paint, at, 16.5f * k, COLOR_NONE, 1.5f * k, ring);
	paint_circle(&paint, at, 15 * k, face);
	return paint;
}

// Unlit rings are of 40 % of their colour.
void player_cue(const struct player_view *v, struct point at, float size, bool lit, bool loaded, float hover, float press)
{
	const float k = size / 36;
	const struct color face = color_mix(player_color(v, loaded ? THEME_BTN : THEME_BG2), player_gray(v, 0x2e2e2e), hover);

	disc(v, at, k, lit ? player_color(v, THEME_CUE_ORANGE) : color_rgb(0x785c28), color_mix(face, player_gray(v, 0x161616), 0.6f * press));
	player_write(v, (struct point){ at.x, at.y - 0.25f }, PANEL_FONT_BOLD, 9 * k, loaded ? player_color(v, THEME_WHITE) : player_gray(v, 0x323232), "CUE", 3);
}

void player_play(const struct player_view *v, struct point at, float size, bool playing, float hover, float press)
{
	const float k = size / 36;
	const struct color face = color_mix(player_color(v, playing ? THEME_BTN : THEME_BG2), player_gray(v, 0x2a2a2a), hover);
	const struct paint paint = disc(v, at, k, playing ? player_color(v, THEME_PLAY_GREEN) : color_rgb(0x246822),
		color_mix(face, player_gray(v, 0x161616), 0.6f * press));

	if (playing)
		mark_pause(&paint, at, k, player_color(v, THEME_WHITE));
	else
		mark_play(&paint, (struct point){ at.x + 0.4f, at.y }, k, player_gray(v, 0x646464));
}

long long player_tenths(double seconds)
{
	return seconds > 0 ? (long long)floor(seconds * 10) : 0;
}

void player_time(const struct player_view *v, struct point at, const char *sign, double seconds, struct color c)
{
	static const struct point left = { 0, 0.5f };
	const long long tenths = player_tenths(seconds);
	const struct panel_text big = { PANEL_FONT, 15, c };
	const struct panel_text small = { PANEL_FONT, 11.5f, c };
	struct rect r;
	char s[48];

	snprintf(s, sizeof(s), "%s%02lld:%02lld", sign, tenths / 600, tenths / 10 % 60);
	r = panel_write(v->p, &big, at, left, s, strlen(s));
	snprintf(s, sizeof(s), ".%lld", tenths % 10);
	panel_write(v->p, &small, (struct point){ r.x1, at.y + 1.4f }, left, s, strlen(s));
}

void player_time_plain(const struct player_view *v, const struct panel_text *style, struct point at, struct point align, const char *sign, double seconds)
{
	const long long tenths = player_tenths(seconds);
	char s[48];

	snprintf(s, sizeof(s), "%s%02lld:%02lld.%lld", sign, tenths / 600, tenths / 10 % 60, tenths % 10);
	panel_write(v->p, style, at, align, s, strlen(s));
}

void player_long(const struct player_view *v, uint32_t id, const struct panel_text *style, struct point at, float right, const char *s, size_t length)
{
	const struct rect r = { at.x, at.y - 9, right, at.y + 9 };

	if (!length || r.x1 <= r.x0)
		return;
	if (panel_write_in(v->p, style, r, s, length)) {
		panel_react(v->p, id, r, 0);
		panel_tip(v->p, id, s, length);
	}
}

// A disc with soft edges, and its hub.
static void no_track(const struct player_view *v, struct rect r)
{
	static const struct {
		float radius;
		uint32_t dark;
	} rings[] = { { 21.5f, 0x141414 }, { 21, 0x181818 }, { 20.5f, 0x1d1d1d }, { 19.5f, 0x1e1e1e }, { 6.5f, 0x191919 }, { 6, 0x141414 }, { 5.5f, 0x0f0f0f } };
	const float k = (r.y1 - r.y0) / 48;
	struct paint paint;

	panel_rect(v->p, r, player_gray(v, 0x0f0f0f));
	paint = panel_paint(v->p);
	for (int i = 0; i < 7; i++) {
		const uint32_t light = rings[i].radius > 10 ? 0xf0f0f0 : 0xffffff;

		paint_circle(&paint, player_middle(r), rings[i].radius * k, color_rgb(v->p->light ? light : rings[i].dark));
	}
}

void player_artwork(struct player_view *v, uint32_t id, struct rect r, bool loaded, const struct player_photo *photo)
{
	const struct point size = photo->size;

	if (!loaded) {
		no_track(v, r);
		return;
	}
	if (photo->picture && size.x > 0 && size.y > 0) {
		const float k = fminf((r.x1 - r.x0) / size.x, (r.y1 - r.y0) / size.y);

		panel_photo(v->p, photo->picture, player_around(player_middle(r), size.x * k, size.y * k), photo->tint);
	} else {
		struct paint paint;

		panel_rect(v->p, r, player_gray(v, 0x141414));
		paint = panel_paint(v->p);
		mark_note(&paint, player_middle(r), player_color(v, THEME_OFF));
	}
	player_react(v, id, r);
	player_tip(v, id, "Artwork:\nClick it to unload the track.");
}

void player_zoom(struct player_view *v, uint32_t first, struct rect back, float x)
{
	static const struct {
		float y;
		const char *tip;
	} buttons[] = { { 13, "Zoom In" }, { 37.4f, "Reset Zoom" }, { 63, "Zoom Out" } };
	const struct color white = player_color(v, THEME_WHITE);

	// The waveform does not show between them.
	panel_rect(v->p, back, player_color(v, THEME_ZOOM_BG));
	for (uint32_t i = 0; i < 3; i++) {
		const uint32_t id = first + i;
		const struct point at = { x, back.y0 + buttons[i].y };
		const struct rect r = player_around(at, 22, 20);

		if (i == 1) {
			player_button(v, id, r, COLOR_NONE);
			player_write(v, at, PANEL_FONT, 8.2f, white, "RST", 3);
		} else {
			const struct panel_use a = player_react(v, id, r);
			struct paint paint;

			if (a.hover > 0)
				player_fill(v, r, 2, color_fade(player_gray(v, 0x1a1a1a), a.hover));
			paint = panel_paint(v->p);
			mark_zoom(&paint, at, 7.0f / 6, i == 0, white);
		}
		player_tip(v, id, buttons[i].tip);
	}
}

bool player_knob(struct player_view *v, uint32_t id, struct point at, float rest, struct color fill, struct color pointer, float *value)
{
	const struct panel_use a = panel_react(v->p, id, player_around(at, 24, 24), REACT_CLICK | REACT_DRAG);
	const float moved = a.fine ? a.moved.y * 0.1f : a.moved.y;
	const struct color ring = color_mix(player_gray(v, 0x323232), player_gray(v, 0x464646), a.hover);
	bool changed = false;
	struct paint paint;
	float shown;

	if (a.double_clicked) {
		*value = rest;
		changed = true;
	} else if (a.dragged && (moved < 0 || moved > 0)) {
		*value = fminf(fmaxf(*value - moved / 150, 0), 1);
		changed = true;
	}
	shown = panel_glide(v->p, id, *value, a.double_clicked ? 0 : a.dragged ? INFINITY : 0.12f);
	paint = panel_paint(v->p);
	mark_knob(&paint, at, &(struct knob){ .radius = 8.5f, .thick = 3, .value = shown, .ring = ring,
		.fill = color_same(fill, COLOR_NONE) ? ring : fill, .pointer = pointer });
	return changed;
}

static const struct {
	const char *name;
	uint32_t color;
} STEMS[STEM_COUNT] = { { "VOCAL", 0x02da0c }, { "INST", 0xda1b02 }, { "BASS", 0xd20090 }, { "DRUMS", 0x4655ff } };

const char *player_stem_name(uint32_t stem)
{
	return STEMS[stem].name;
}

struct color player_stem_color(uint32_t stem)
{
	return color_rgb(STEMS[stem].color);
}

void player_stem(struct player_view *v, uint32_t id, struct rect r, uint32_t stem, bool sounds, float size)
{
	const char *name = player_stem_name(stem);
	const struct color color = sounds ? player_stem_color(stem) : player_gray(v, 0x8c8c8c);
	const struct panel_use a = player_react(v, id, r);
	char text[160];

	player_fill(v, r, 1, color_mix(player_gray(v, 0x0f0f0f), player_gray(v, 0x1e1e1e), a.hover));
	if (sounds) {
		const struct paint paint = panel_paint(v->p);

		paint_outline_inside(&paint, r, 1, 1, color);
	}
	player_write(v, player_middle(r), PANEL_FONT, size, color, name, strlen(name));
	snprintf(text, sizeof(text), "STEM MUTE (%s):\nThe %s Stem is output when set to on. The %s Stem is muted when set to off.", name, name, name);
	player_tip(v, id, text);
}
