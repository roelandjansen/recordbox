#include "controls.h"

#include <math.h>

#define BLUE 0x1473eb
#define GRAY 0x969696
#define ARROW 0x878787

static struct color gray(const struct look *l, uint32_t rgb)
{
	return color_gray(rgb, l->light);
}

// White on dark, black on light.
static struct color ink(const struct look *l)
{
	return color_rgb(l->light ? 0x000000 : 0xffffff);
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

	paint_rect(&l->paint, track, t / 2.0f, shown(l, color_mix(gray(l, GRAY), color_rgb(BLUE), on), 0.3f));
	paint_circle(&l->paint, (struct point){ at.x + knob + 0.4f * t, at.y + 0.5f * t }, 0.4f * t, shown(l, color_rgb(0xffffff), 0.3f));
	if (l->enabled && hovered > 0)
		paint_rect(&l->paint, track, t / 2.0f, color_white(hovered >= 1 ? 26 : (uint8_t)roundf(26.0f * hovered)));
}

void control_radio(const struct look *l, struct point at, float h, float on)
{
	const float t = 0.85f * h;

	paint_circle(&l->paint, (struct point){ at.x + t / 2.0f, at.y + t / 2.0f }, t / 2.0f,
		shown(l, color_mix(gray(l, GRAY), color_rgb(BLUE), on), 0.5f));
	if (on > 0) {
		const float dot = on >= 1 ? 0.2125f * h : 0.2125f * h * (0.4f + 0.6f * on);

		paint_circle(&l->paint, (struct point){ at.x + 0.425f * h, at.y + 0.425f * h }, dot, shown(l, color_rgb(0xffffff), 0.5f));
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
		paint_rect(&l->paint, r, 0, color_fade(shown(l, color_rgb(BLUE), 0.5f), on));
	paint_outline(&l->paint, r, 0, 1, shown(l, gray(l, GRAY), 0.5f));
	if (on > 0) {
		const struct color c = color_fade(shown(l, ink(l), 0.5f), on);

		tick(l, at, size, left, c);
		tick(l, at, size, right, c);
	}
}

void control_slider(const struct look *l, struct rect track, float x, float hovered)
{
	const float h = track.y1 - track.y0;
	const float top = track.y0 + roundf(0.4f * h);
	const float strong = !l->enabled ? 0.35f : hovered >= 1 ? 1.0f : hovered <= 0 ? 0.9f : 0.9f + 0.1f * hovered;

	paint_rect(&l->paint, (struct rect){ track.x0, top, track.x1, top + roundf(0.2f * h) }, 0, shown(l, gray(l, 0x0f0f0f), 0.3f));
	paint_rect(&l->paint, (struct rect){ x, track.y0, x + 5.0f, track.y0 + h }, 0, color_dim(ink(l), strong));
}

void control_button(const struct look *l, struct rect r, float hovered, float pressed)
{
	const struct rect in = { r.x0 + 0.75f, r.y0 + 0.75f, r.x1 - 0.75f, r.y1 - 0.75f };
	struct color top = color_mix(gray(l, 0x242427), gray(l, 0x2e2e32), hovered);
	struct color bottom = color_mix(gray(l, 0x1a1a1c), gray(l, 0x232326), hovered);

	paint_rect(&l->paint, r, 2.5f, gray(l, 0x000000));
	top = color_mix(top, gray(l, 0x161618), pressed);
	bottom = color_mix(bottom, gray(l, 0x1c1c1e), pressed);
	paint_gradient(&l->paint, in, top, bottom);
	if (pressed < 1)
		paint_rect(&l->paint, (struct rect){ in.x0 + 0.5f, in.y0, in.x1 - 0.5f, in.y0 + 0.5f }, 0,
			color_fade(gray(l, 0x323335), 1.0f - fmaxf(pressed, 0)));
}

void control_arrow(const struct look *l, struct rect r, float padding, bool dimmed)
{
	const float x = r.x1 + padding;
	const float y = floorf((r.y0 + r.y1) / 2.0f);
	const struct point points[] = { { x - 17, y - 2 }, { x - 10, y + 3 }, { x - 3, y - 2 } };

	paint_line(&l->paint, points, 3, 2, gray(l, dimmed ? 0x2e2e2e : l->enabled ? ARROW : 0x4a4a4a));
}

void control_hint(const struct look *l, struct rect r)
{
	paint_outline_inside(&l->paint, r, 1, 0.6f, gray(l, 0x646464));
}
