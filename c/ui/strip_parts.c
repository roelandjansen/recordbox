#include "strip_parts.h"

#include <string.h>

#include "marks.h"
#include "strip.h"

static const struct point CENTER = { 0.5f, 0.5f };

struct point strip_place(const struct strip_view *v, float x)
{
	return (struct point){ v->r.x0 + (x - 80) * ((v->r.x1 - v->r.x0) / 1220), v->r.y0 + 24 };
}

struct rect strip_around(struct point at, float w, float h)
{
	return (struct rect){ at.x - w / 2, at.y - h / 2, at.x + w / 2, at.y + h / 2 };
}

struct rect strip_box(const struct strip_view *v, float x, float w)
{
	return strip_around(strip_place(v, x), w, 20);
}

struct point strip_middle(struct rect r)
{
	return (struct point){ (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2 };
}

struct color strip_gray(const struct strip_view *v, uint32_t rgb)
{
	return theme_gray(rgb, v->p->light);
}

struct color strip_color(const struct strip_view *v, enum theme_color c)
{
	return panel_color(v->p, c);
}

static uint8_t add(uint8_t v)
{
	return v > 235 ? 255 : (uint8_t)(v + 20);
}

struct color strip_lighter(struct color c)
{
	return (struct color){ add(c.r), add(c.g), add(c.b), 255 };
}

void strip_fill(const struct strip_view *v, struct rect r, float radius, struct color c)
{
	const struct paint paint = panel_paint(v->p);

	paint_rect(&paint, r, radius, c);
}

void strip_write(const struct strip_view *v, struct point at, enum panel_font font, float size, struct color c, const char *s, size_t length)
{
	const struct panel_text style = { font, size, c };

	panel_write(v->p, &style, at, CENTER, s, length);
}

void strip_caption(const struct strip_view *v, struct point at, float align, struct color c, const char *s)
{
	const struct panel_text style = { PANEL_FONT_BOLD, 8.8f, c };

	panel_write(v->p, &style, at, (struct point){ align, 0.5f }, s, strlen(s));
}

void strip_tip(const struct strip_view *v, uint32_t id, const char *s)
{
	if (v->tips)
		panel_tip(v->p, id, s, strlen(s));
}

struct panel_use strip_react(struct strip_view *v, uint32_t id, struct rect r)
{
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK);

	if (a.clicked)
		v->clicked = id;
	return a;
}

void strip_face(const struct strip_view *v, struct rect r, float radius, const struct panel_use *a, struct color rest, struct color down)
{
	strip_fill(v, r, radius, color_mix(color_mix(rest, strip_lighter(rest), a->hover), down, a->press));
}

void strip_button(struct strip_view *v, uint32_t id, struct rect r, struct color rest)
{
	const struct panel_use a = strip_react(v, id, r);

	strip_face(v, r, 3, &a, rest, color_dim(rest, 0.7f));
}

struct paint strip_sign(struct strip_view *v, uint32_t id, struct rect r, struct color rest, const char *what)
{
	const struct panel_use a = strip_react(v, id, r);

	strip_face(v, r, 2, &a, rest, color_dim(rest, 0.7f));
	strip_tip(v, id, what);
	return panel_paint(v->p);
}

void strip_toggle(struct strip_view *v, uint32_t id, struct rect r, bool on, const char *label, const char *what)
{
	const struct panel_use a = strip_react(v, id, r);
	const float lit = panel_ease(v->p, id, PANEL_EASE_STATE, on);
	const struct color rest = color_mix(strip_color(v, THEME_BG2), strip_gray(v, 0x2a2a2a), a.hover);

	strip_fill(v, r, 2, color_mix(rest, strip_color(v, THEME_BLUE), lit));
	if (lit < 1) {
		const struct paint paint = panel_paint(v->p);

		paint_outline_inside(&paint, r, 2, 1, color_fade(strip_color(v, THEME_OFF), 1 - lit));
	}
	strip_caption(v, strip_middle(r), 0.5f, strip_color(v, THEME_WHITE), label);
	strip_tip(v, id, what);
}

void strip_quantize_and_menu(struct strip_view *v, bool quantize)
{
	struct point at = strip_place(v, 1259.5f);
	struct paint paint;

	strip_toggle(v, STRIP_QUANTIZE, strip_box(v, 1222.5f, 33), quantize, "Q", "Quantize ON/OFF");
	at.y -= 0.5f;
	paint = strip_sign(v, STRIP_MENU, strip_around(at, 21, 21), strip_color(v, THEME_BTN), "Show Menu items");
	mark_menu(&paint, at, 1.625f, strip_color(v, THEME_WHITE));
}
