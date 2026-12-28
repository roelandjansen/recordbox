#include "player_parts.h"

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
