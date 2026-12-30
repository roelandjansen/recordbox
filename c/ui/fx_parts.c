#include "fx_parts.h"

#include <math.h>
#include <string.h>

#include "marks.h"

struct fx_lay fx_row(struct rect r)
{
	return (struct fx_lay){ r.x0, r.y0, (r.x1 - r.x0) / 1280 };
}

struct rect fx_at(struct fx_lay l, float x, float y, float w, float h)
{
	return (struct rect){ l.x + floorf(x * l.k), l.y + y, l.x + ceilf((x + w) * l.k), l.y + y + h };
}

struct fx_lay fx_part(struct fx_lay l, float x, float y, float w)
{
	const struct rect r = fx_at(l, x, 0, w, 0);

	return (struct fx_lay){ r.x0, l.y + y, (r.x1 - r.x0) / w };
}

struct fx_lay fx_section(struct fx_lay l, float x, float w)
{
	struct fx_lay part = fx_part(l, x, 0, w);

	part.x -= x * part.k;
	return part;
}

struct rect fx_inside(struct rect r, float x, float y)
{
	return (struct rect){ r.x0 + x, r.y0 + y, r.x1 - x, r.y1 - y };
}

struct fx_text fx_word(const char *s)
{
	return (struct fx_text){ s, strlen(s) };
}

void fx_write(const struct player_view *v, struct rect r, float size, struct color c, struct fx_text s)
{
	const struct panel_text style = { PANEL_FONT_BOLD, size, c };
	const float room = r.x1 - r.x0 - 2;
	const float width = s.length ? panel_width(v->p, &style, s.text, s.length) : 0;

	if (s.length)
		player_write(v, player_middle(r), PANEL_FONT_BOLD, width > room && room > 0 ? size * room / width : size, c, s.text, s.length);
}

void fx_button(struct player_view *v, uint32_t id, struct rect r, float size, struct fx_text s, bool lit, bool enabled, const char *what)
{
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK);
	const float hover = panel_ease(v->p, id, PANEL_EASE_HOVER, a.hovered && enabled);
	const struct color rest = player_color(v, THEME_BTN);

	player_fill(v, r, 2, lit ? player_color(v, THEME_BLUE) : color_mix(rest, player_lighter(rest), hover));
	fx_write(v, r, size, player_color(v, enabled ? THEME_WHITE : THEME_OFF), s);
	player_tip(v, id, what);
	if (a.clicked && enabled)
		v->clicked = id;
}

static struct panel_use chosen(struct player_view *v, uint32_t id, struct rect r, bool lit, uint32_t rest, const char *what)
{
	const struct panel_use a = player_react(v, id, r);

	player_fill(v, r, 2, lit ? player_color(v, THEME_BLUE) :
		color_mix(player_gray(v, rest), player_lighter(player_color(v, THEME_BTN)), a.hover));
	player_tip(v, id, what);
	return a;
}

bool fx_choice(struct player_view *v, uint32_t id, struct rect r, struct fx_text s, bool lit, const char *what)
{
	const struct panel_use a = chosen(v, id, r, lit, 0x1e1e1e, what);

	if (!lit) {
		const struct paint paint = panel_paint(v->p);

		paint_outline_inside(&paint, r, 2, 1, color_rgb(0x646464));
	}
	fx_write(v, r, 9, player_color(v, THEME_WHITE), s);
	return a.pressed;
}

void fx_mode(struct player_view *v, uint32_t id, struct rect r, int dots, bool lit, const char *what)
{
	const struct point at = player_middle(r);
	const float apart = fminf((r.x1 - r.x0 - 6) / 2, 5.3f);
	struct paint paint;

	chosen(v, id, r, lit, 0x181818, what);
	paint = panel_paint(v->p);
	if (!lit)
		paint_outline_inside(&paint, r, 2, 1, player_gray(v, 0x646464));
	for (int i = 0; i < dots; i++)
		paint_circle(&paint, (struct point){ at.x + ((float)i - (float)(dots - 1) / 2) * apart, at.y }, 1.8f, player_color(v, THEME_WHITE));
}

void fx_list(struct player_view *v, uint32_t id, struct rect r, struct point sign, float k, const char *what)
{
	const struct panel_use a = player_react(v, id, r);
	const struct color rest = player_color(v, THEME_BTN);
	struct paint paint;

	player_fill(v, r, 2, color_mix(rest, player_lighter(rest), a.hover));
	paint = panel_paint(v->p);
	mark_arrow_down(&paint, sign, k, player_color(v, THEME_WHITE));
	player_tip(v, id, what);
}

void fx_arrow(struct player_view *v, uint32_t id, struct rect r, float way, bool enabled, const char *what)
{
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK);
	const float hover = panel_ease(v->p, id, PANEL_EASE_HOVER, a.hovered && enabled);
	const struct point at = { r.x0 + (way < 0 ? 8.5f : 6), player_middle(r).y };
	const struct paint paint = panel_paint(v->p);

	mark_chevron(&paint, at, 1.15f, way, enabled ? color_mix(color_rgb(0x888888), player_color(v, THEME_WHITE), hover) : color_rgb(0x464646));
	player_tip(v, id, what);
	if (a.clicked && enabled)
		v->clicked = id;
}

//
// Knobs
//

static float angle_of(float value)
{
	return (-225 + 270 * value) * 0.017453292f;
}

static void arc(const struct paint *p, struct point at, float radius, float from, float to, struct color c)
{
	struct point points[33];

	for (int i = 0; i < 33; i++) {
		const float angle = angle_of(from + (to - from) * (float)i / 32);

		points[i] = (struct point){ at.x + cosf(angle) * radius, at.y + sinf(angle) * radius };
	}
	paint_line(p, points, 33, 2.4f, c);
}

static void picture(const struct player_view *v, struct point at, float radius, bool middle, float value, struct color ring, struct color pointer)
{
	const struct paint paint = panel_paint(v->p);
	const float from = middle ? 0.5f : 0;
	const float x = cosf(angle_of(value));
	const float y = sinf(angle_of(value));
	const float in = radius - 2.4f;
	const float out = radius + 2;

	arc(&paint, at, radius, 0, 1, ring);
	if (fabsf(value - from) > 0.012f)
		arc(&paint, at, radius, from, value, player_color(v, THEME_BLUE));
	paint_straight(&paint, (struct point){ at.x + x * in, at.y + y * in }, (struct point){ at.x + x * out, at.y + y * out }, 2, pointer);
}

struct fx_turned fx_knob(struct player_view *v, uint32_t id, struct point at, float radius, bool middle, float *value, const char *what)
{
	const struct panel_use a = panel_react(v->p, id, player_around(at, radius * 2 + 7, radius * 2 + 7), REACT_CLICK | REACT_DRAG);
	const float moved = a.fine ? a.moved.y * 0.1f : a.moved.y;
	struct fx_turned t = { false, a.hovered || a.dragged };
	float shown;

	if (a.double_clicked) {
		*value = 0.5f;
		t.changed = true;
	} else if (a.dragged && (moved < 0 || moved > 0)) {
		*value = fminf(fmaxf(*value - moved / 150, 0), 1);
		t.changed = true;
	}
	shown = panel_glide(v->p, id, *value, a.double_clicked ? 0 : a.dragged ? INFINITY : 0.12f);
	picture(v, at, radius, middle, shown, color_mix(player_gray(v, 0x323232), player_gray(v, 0x464646), a.hover), player_color(v, THEME_WHITE));
	if (what)
		player_tip(v, id, what);
	return t;
}

void fx_knob_still(const struct player_view *v, struct point at, float radius, float value, struct color pointer)
{
	picture(v, at, radius, true, value, player_gray(v, 0x323232), pointer);
}

void fx_knob_none(const struct player_view *v, struct point at, float radius)
{
	const struct paint paint = panel_paint(v->p);

	paint_disc(&paint, at, radius, COLOR_NONE, 2.4f, player_gray(v, 0x282828));
}

void fx_half(const struct player_view *v, struct rect r, bool left, struct color c)
{
	struct rect inner = r;

	if (left)
		inner.x0 = r.x1 - 3;
	else
		inner.x1 = r.x0 + 3;
	player_fill(v, r, 2, c);
	panel_rect(v->p, inner, c);
}
