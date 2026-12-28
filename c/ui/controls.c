#include "controls.h"

#include <math.h>

#include "theme.h"

static struct color of(const struct look *l, enum theme_color color)
{
	return theme_color(color, l->light);
}

// How strong rekordbox draws a control that is switched off depends on the kind of control.
static struct color shown(const struct look *l, struct color c, float disabled)
{
	return l->enabled ? c : color_dim(c, disabled);
}

void control_switch(const struct look *l, struct point at, float h, float on, float hovered)
{
	const float t = 0.85f * h;
	const struct rect track = { at.x, at.y, at.x + 2.0f * t, at.y + t };
	const float knob = on >= 1 ? 1.1f * t : on <= 0 ? 0.1f * t : (0.1f + on) * t;

	paint_rect(&l->paint, track, t / 2.0f, shown(l, color_mix(of(l, THEME_GREY), of(l, THEME_BLUE), on), 0.3f));
	paint_circle(&l->paint, (struct point){ at.x + knob + 0.4f * t, at.y + 0.5f * t }, 0.4f * t, shown(l, of(l, THEME_ON_ACCENT), 0.3f));
	if (l->enabled && hovered > 0)
		paint_rect(&l->paint, track, t / 2.0f, color_white(hovered >= 1 ? 26 : (uint8_t)roundf(26.0f * hovered)));
}

void control_radio(const struct look *l, struct point at, float h, float on)
{
	const float t = 0.85f * h;

	paint_circle(&l->paint, (struct point){ at.x + t / 2.0f, at.y + t / 2.0f }, t / 2.0f,
		shown(l, color_mix(of(l, THEME_GREY), of(l, THEME_BLUE), on), 0.5f));
	if (on > 0) {
		const float dot = on >= 1 ? 0.2125f * h : 0.2125f * h * (0.4f + 0.6f * on);

		paint_circle(&l->paint, (struct point){ at.x + 0.425f * h, at.y + 0.425f * h }, dot, shown(l, of(l, THEME_ON_ACCENT), 0.5f));
	}
}

// A quarter of the tick, given in 32nds of the box.
static void tick(const struct look *l, struct point at, float size, const float part[8], struct color c)
{
	struct point points[4];

	for (int i = 0; i < 4; i++)
		points[i] = (struct point){ at.x + part[2 * i] * size / 32.0f, at.y + part[2 * i + 1] * size / 32.0f };
	paint_polygon(&l->paint, points, 4, c);
}

void control_check(const struct look *l, struct point at, float size, float on)
{
	static const float left[8] = { 3, 12.5f, 7.5f, 9.5f, 13.5f, 17, 14.5f, 24.5f };
	static const float right[8] = { 13.5f, 17, 26, -0.5f, 32, 1.5f, 14.5f, 24.5f };
	const struct rect r = { at.x, at.y, at.x + size, at.y + size };

	if (on > 0)
		paint_rect(&l->paint, r, 0, color_fade(shown(l, of(l, THEME_BLUE), 0.5f), on));
	paint_outline(&l->paint, r, 0, 1, shown(l, of(l, THEME_GREY), 0.5f));
	if (on > 0) {
		const struct color c = color_fade(shown(l, of(l, THEME_WHITE), 0.5f), on);

		tick(l, at, size, left, c);
		tick(l, at, size, right, c);
	}
}

void control_slider(const struct look *l, struct rect track, float x, float hovered)
{
	const float h = track.y1 - track.y0;
	const float top = track.y0 + roundf(0.4f * h);
	const float strong = !l->enabled ? 0.35f : hovered >= 1 ? 1.0f : hovered <= 0 ? 0.9f : 0.9f + 0.1f * hovered;

	paint_rect(&l->paint, (struct rect){ track.x0, top, track.x1, top + roundf(0.2f * h) }, 0, shown(l, of(l, THEME_TRACK), 0.3f));
	paint_rect(&l->paint, (struct rect){ x, track.y0, x + 5.0f, track.y0 + h }, 0, color_dim(of(l, THEME_WHITE), strong));
}

void control_button(const struct look *l, struct rect r, float hovered, float pressed)
{
	const struct rect in = { r.x0 + 0.75f, r.y0 + 0.75f, r.x1 - 0.75f, r.y1 - 0.75f };
	struct color top = color_mix(of(l, THEME_BUTTON_TOP), of(l, THEME_BUTTON_TOP_OVER), hovered);
	struct color bottom = color_mix(of(l, THEME_BUTTON_BOTTOM), of(l, THEME_BUTTON_BOTTOM_OVER), hovered);

	paint_rect(&l->paint, r, 2.5f, of(l, THEME_BUTTON_EDGE));
	top = color_mix(top, of(l, THEME_BUTTON_TOP_DOWN), pressed);
	bottom = color_mix(bottom, of(l, THEME_BUTTON_BOTTOM_DOWN), pressed);
	paint_gradient(&l->paint, in, top, bottom);
	if (pressed < 1)
		paint_rect(&l->paint, (struct rect){ in.x0 + 0.5f, in.y0, in.x1 - 0.5f, in.y0 + 0.5f }, 0,
			color_fade(of(l, THEME_BUTTON_SHINE), 1.0f - fmaxf(pressed, 0)));
}

void control_arrow(const struct look *l, struct rect r, float padding, bool dimmed)
{
	const float x = r.x1 + padding;
	const float y = floorf((r.y0 + r.y1) / 2.0f);
	const struct point points[] = { { x - 17, y - 2 }, { x - 10, y + 3 }, { x - 3, y - 2 } };

	paint_line(&l->paint, points, 3, 2, of(l, dimmed ? THEME_ARROW_DIM : l->enabled ? THEME_ARROW : THEME_ARROW_OFF));
}

void control_hint(const struct look *l, struct rect r)
{
	paint_outline_inside(&l->paint, r, 1, 0.6f, of(l, THEME_HINT));
}

static bool no_edge(const struct face *f)
{
	return f->edge_width <= 0 || f->edge.a == 0;
}

static float between(float a, float b, float t)
{
	return a + (b - a) * t;
}

static struct face faded(struct face f, float t)
{
	f.fill = color_fade(f.fill, t);
	f.edge = color_fade(f.edge, t);
	return f;
}

static struct face face_mix(struct face a, struct face b, float t)
{
	struct face m;

	if (t <= 0 || (!a.there && !b.there))
		return a;
	if (t >= 1)
		return b;
	if (!b.there)
		return faded(a, 1 - t);
	if (!a.there)
		return faded(b, t);
	m = (struct face){
		.there = true,
		.fill = color_mix(a.fill, b.fill, t),
		.radius = roundf(between(a.radius, b.radius, t)),
		.grow = between(a.grow, b.grow, t),
	};
	if (no_edge(&b)) {
		m.edge = color_fade(a.edge, 1 - t);
		m.edge_width = a.edge_width;
	} else if (no_edge(&a)) {
		m.edge = color_fade(b.edge, t);
		m.edge_width = b.edge_width;
	} else {
		m.edge = color_mix(a.edge, b.edge, t);
		m.edge_width = between(a.edge_width, b.edge_width, t);
	}
	return m;
}

struct face control_face_now(const struct faces *f)
{
	return face_mix(face_mix(f->rest, f->over, f->hovered), f->down, f->pressed);
}

void control_face(const struct paint *p, struct rect r, const struct faces *f)
{
	const struct face m = control_face_now(f);
	const struct rect grown = { r.x0 - m.grow, r.y0 - m.grow, r.x1 + m.grow, r.y1 + m.grow };

	if (m.there)
		paint_box(p, grown, m.radius, m.fill, m.edge_width, m.edge);
}

void control_triangle(const struct paint *p, struct rect r, bool above, struct color color)
{
	const float x = (r.x0 + r.x1) / 2;
	const float y = (r.y0 + r.y1) / 2;
	const float w = 0.7f * (r.x1 - r.x0) / 2;
	const float h = 0.45f * (r.y1 - r.y0) / 2;
	const struct point up[3] = { { x - w, y + h }, { x + w, y + h }, { x, y - h } };
	const struct point down[3] = { { x - w, y - h }, { x + w, y - h }, { x, y + h } };

	paint_polygon(p, above ? up : down, 3, color);
}
