#include "marks.h"

#include <math.h>

#include "color.h"

#define PI 3.14159265358979f

static struct point from(struct point at, float x, float y)
{
	return (struct point){ at.x + x, at.y + y };
}

static struct rect box(struct point at, float x, float y, float w, float h)
{
	return (struct rect){ at.x + x, at.y + y, at.x + x + w, at.y + y + h };
}

void mark_arrow_down(const struct paint *p, struct point at, float k, struct color color)
{
	const struct point points[] = { from(at, -4 * k, -2 * k), from(at, 0, 2 * k), from(at, 4 * k, -2 * k) };

	paint_line(p, points, 3, k * 0.9f, color);
}

void mark_gear(const struct paint *p, struct point at, float k, struct color color, struct color back)
{
	const float in = 4.6f * k;
	const float out = 7 * k;
	const float half = 1.615f * k;

	for (int i = 0; i < 8; i++) {
		const float angle = (float)i * (PI / 4);
		const float s = sinf(angle);
		const float c = cosf(angle);
		const struct point tooth[] = {
			from(at, s * in - c * half, -c * in - s * half),
			from(at, s * out - c * half, -c * out - s * half),
			from(at, s * out + c * half, -c * out + s * half),
			from(at, s * in + c * half, -c * in + s * half),
		};

		paint_polygon(p, tooth, 4, color);
	}
	paint_circle(p, at, 5.75f * k, color);
	paint_circle(p, at, 3.95f * k, back);
}

void mark_record(const struct paint *p, struct point at, struct color color)
{
	paint_disc(p, at, 6, COLOR_NONE, 1, color);
	paint_circle(p, at, 3.5f, color);
}

void mark_layout(const struct paint *p, struct point at, enum mark_layout layout, struct color color)
{
	switch (layout) {
	case MARK_TWO_PLAYERS:
		for (int i = 0; i < 2; i++) {
			const float y = i ? 0.75f : -7.75f;

			paint_outline_inside(p, box(at, -9, y, 18, 7), 0, 1, color);
			paint_rect(p, box(at, -6.5f, y + 2.5f, 2, 2), 0, color);
		}
		break;
	case MARK_DUAL_PLAYER:
		paint_outline_inside(p, box(at, -9, -7, 14, 10), 0, 1.5f, color);
		paint_outline_inside(p, box(at, -5, -3, 14, 10), 0, 1.5f, color);
		break;
	case MARK_FULL_BROWSER:
		paint_outline_inside(p, box(at, -9, -6.5f, 18, 13), 0, 1.5f, color);
		paint_rect(p, box(at, -7.5f, -4, 15, 1), 0, color);
		break;
	case MARK_ONE_PLAYER:
	case MARK_SIMPLE_PLAYER:
		paint_outline_inside(p, box(at, -9, -4.5f, 18, 9), 0, 1.5f, color);
		if (layout == MARK_ONE_PLAYER)
			paint_rect(p, box(at, -6, -1.5f, 3, 3), 0, color);
		break;
	}
}

void mark_decks(const struct paint *p, struct point at, enum mark_decks decks, struct color color)
{
	static const float two_rows[] = { 5, 11 };
	static const float two_columns[] = { 4, 12 };
	static const float four_rows[] = { 3, 6.6f, 10.3f, 14 };
	static const float four_columns[] = { 2, 6.2f, 10.4f, 14.5f };

	switch (decks) {
	case MARK_TWO_ROWS:
		for (int i = 0; i < 2; i++)
			paint_rect(p, box(at, -9, two_rows[i] - 9, 18, 2), 0, color);
		break;
	case MARK_TWO_COLUMNS:
		for (int i = 0; i < 2; i++)
			paint_rect(p, box(at, two_columns[i] - 9, -9, 2, 18), 0, color);
		break;
	case MARK_FOUR_ROWS:
		for (int i = 0; i < 4; i++)
			paint_rect(p, box(at, -9, four_rows[i] - 9, 18, 1.5f), 0, color);
		break;
	case MARK_FOUR_COLUMNS:
		for (int i = 0; i < 4; i++)
			paint_rect(p, box(at, four_columns[i] - 9, -9, 1.5f, 18), 0, color);
		break;
	case MARK_BROWSE:
		paint_outline_inside(p, box(at, -9, -5.5f, 18, 11), 0, 1, color);
		paint_rect(p, box(at, -9, -5.5f, 18, 3), 0, color);
		break;
	}
}

// Where on the ring a value is: from the left bottom over the top to the right bottom.
static float angle_of(float value)
{
	return (140 + 260 * value) * (PI / 180);
}

static void arc(const struct paint *p, struct point at, const struct knob *k, float to, struct color color)
{
	struct point points[PAINT_POINTS];
	const int steps = (int)fmaxf(ceilf(to * 40), 2);

	for (int i = 0; i <= steps; i++) {
		const float angle = angle_of(to * (float)i / (float)steps);

		points[i] = from(at, cosf(angle) * k->radius, sinf(angle) * k->radius);
	}
	paint_line(p, points, (size_t)steps + 1, k->thick, color);
}

void mark_knob(const struct paint *p, struct point at, const struct knob *k)
{
	const float value = k->value > 0 ? fminf(k->value, 1) : 0;
	const float angle = angle_of(value);
	const float x = cosf(angle);
	const float y = sinf(angle);
	const float out = k->radius + k->thick / 2;
	const float in = out - 5;
	const struct point pointer[] = {
		from(at, x * out - y, y * out + x),
		from(at, x * in - y, y * in + x),
		from(at, x * in + y, y * in - x),
		from(at, x * out + y, y * out - x),
	};

	arc(p, at, k, 1, k->ring);
	if (!color_same(k->fill, k->ring) && value > 0.001f)
		arc(p, at, k, value, k->fill);
	paint_polygon(p, pointer, 4, k->pointer);
}

void mark_chevron(const struct paint *p, struct point at, float k, float way, struct color color)
{
	const struct point points[] = { from(at, -2 * way * k, -4 * k), from(at, 2 * way * k, 0), from(at, -2 * way * k, 4 * k) };

	paint_line(p, points, 3, k * 0.9f, color);
}

void mark_triangle(const struct paint *p, struct point tip, float way, struct color color)
{
	const struct point points[] = { tip, from(tip, -8 * way, -4), from(tip, -8 * way, 4) };

	paint_polygon(p, points, 3, color);
}

void mark_cross(const struct paint *p, struct point at, float half, float thick, struct color color)
{
	paint_straight(p, from(at, -half, -half), from(at, half, half), thick, color);
	paint_straight(p, from(at, -half, half), from(at, half, -half), thick, color);
}

void mark_menu(const struct paint *p, struct point at, float k, struct color color)
{
	for (int i = 0; i < 3; i++)
		paint_rect(p, box(at, -4 * k, (3.25f * (float)i - 4) * k, 8 * k, 1.5f * k), 0, color);
}

void mark_track(const struct paint *p, struct point at, float k, float way, struct color color)
{
	const struct point head[] = { from(at, 1.5f * way * k, -2 * k), from(at, 4 * way * k, 0), from(at, 1.5f * way * k, 2 * k) };

	paint_polygon(p, head, 3, color);
	paint_rect(p, box(at, (way > 0 ? -2 : -2.5f) * k, -0.5f * k, 4.5f * k, k), 0, color);
	paint_rect(p, box(at, (way > 0 ? -4 : 3) * k, -2 * k, k, 4 * k), 0, color);
}

void mark_play(const struct paint *p, struct point at, float k, struct color color)
{
	const struct point points[] = { from(at, -3 * k, -3.55f * k), from(at, 4.35f * k, 0), from(at, -3 * k, 3.55f * k) };

	paint_polygon(p, points, 3, color);
}

void mark_pause(const struct paint *p, struct point at, float k, struct color color)
{
	paint_rect(p, box(at, -4 * k, -4 * k, 2.75f * k, 8 * k), 0.5f * k, color);
	paint_rect(p, box(at, 1.25f * k, -4 * k, 2.75f * k, 8 * k), 0.5f * k, color);
}

// The lines are a little under one step, as their soft edges add to them.
void mark_zoom(const struct paint *p, struct point at, float k, bool plus, struct color color)
{
	paint_disc(p, from(at, -0.5f * k, -k), 4.5f * k - 0.425f * k, COLOR_NONE, 0.85f * k, color);
	paint_straight(p, from(at, 3 * k, 2.5f * k), from(at, 5.5f * k, 5 * k), 0.9f * k, color);
	paint_straight(p, from(at, -3 * k, -k), from(at, 2 * k, -k), 0.75f * k, color);
	if (plus)
		paint_straight(p, from(at, -0.5f * k, -3.5f * k), from(at, -0.5f * k, 1.5f * k), 0.75f * k, color);
}

void mark_note(const struct paint *p, struct point at, struct color color)
{
	const struct point top = from(at, 0.5f, -12);

	paint_circle(p, from(at, -4, 8), 5, color);
	paint_straight(p, from(at, 0.5f, 8), top, 2, color);
	paint_straight(p, top, from(at, 9, -8), 2, color);
}

void mark_star(const struct paint *p, struct point at, bool filled, struct color color)
{
	const struct point middle = from(at, 0, 0.4f);
	struct point points[10];

	for (int i = 0; i < 10; i++) {
		const float angle = PI / 5 * (float)i - PI / 2;
		const float radius = i % 2 ? 2.3f : 5.6f;

		points[i] = from(middle, cosf(angle) * radius, sinf(angle) * radius);
	}
	if (!filled) {
		paint_loop(p, points, 10, 0.8f, color);
		return;
	}
	for (int i = 0; i < 10; i++) {
		const struct point part[] = { middle, points[i], points[(i + 1) % 10] };

		paint_polygon(p, part, 3, color);
	}
}

void mark_bubble(const struct paint *p, struct point at, struct color color)
{
	const struct point tail[] = { from(at, 2, 6.5f), from(at, 6.5f, 6.5f), from(at, 2, 10) };

	paint_rect(p, box(at, 0, 0, 12, 7), 2, color);
	paint_polygon(p, tail, 3, color);
}

// Between two opposite corners.
static struct rect between(struct point a, struct point b)
{
	return (struct rect){ fminf(a.x, b.x), fminf(a.y, b.y), fmaxf(a.x, b.x), fmaxf(a.y, b.y) };
}

void mark_grid_move(const struct paint *p, struct point at, float way, struct color color)
{
	const struct point head[] = { from(at, way * 3.75f, -2), from(at, way * 6.75f, 0), from(at, way * 3.75f, 2) };

	for (int i = 0; i < 3; i++) {
		const float x = -5.25f + 3 * (float)i;

		paint_rect(p, between(from(at, way * x, -5), from(at, way * (x + 2), 5)), 0, color);
	}
	paint_polygon(p, head, 3, color);
}

void mark_grid_here(const struct paint *p, struct point at, struct color color, struct color below)
{
	paint_rect(p, box(at, -1, -5, 2, 5), 0, color);
	paint_rect(p, box(at, -1, 0, 2, 5), 0, below);
}

void mark_tempo(const struct paint *p, struct point at, bool plus, struct color color)
{
	const struct point half = plus ? (struct point){ 5.5f, 0.75f } : (struct point){ 5, 1 };

	paint_rect(p, between(from(at, -half.x, -half.y), from(at, half.x, half.y)), 0, color);
	if (plus)
		paint_rect(p, between(from(at, -half.y, -half.x), from(at, half.y, half.x)), 0, color);
}

void mark_bend(const struct paint *p, struct point at, float k, float way, struct color color)
{
	const struct point tip = from(at, way * 5 * k, 2 * k);
	const struct point barb[] = { tip, from(at, way * 0.5f * k, -2 * k), from(at, way * k, 0.5f * k) };

	paint_rect(p, between(from(at, way * -5 * k, 0.5f * k), tip), 0, color);
	paint_polygon(p, barb, 3, color);
}

// From one angle to another, in degrees from the right, in so many steps.
static void round_line(const struct paint *p, struct point at, float radius, float from_angle, float to_angle, int steps, float width, struct color color)
{
	struct point points[PAINT_POINTS];

	if (steps >= PAINT_POINTS)
		steps = PAINT_POINTS - 1;
	for (int i = 0; i <= steps; i++) {
		const float angle = (from_angle + (to_angle - from_angle) * (float)i / (float)steps) * (PI / 180);

		points[i] = from(at, cosf(angle) * radius, sinf(angle) * radius);
	}
	paint_line(p, points, (size_t)steps + 1, width, color);
}

void mark_link(const struct paint *p, struct point at, float k, struct color color)
{
	// Each is open where the other passes through it.
	round_line(p, from(at, -2.2f * k, 1.7f * k), 3.5f * k, -10, 290, 20, 1.45f * k, color);
	round_line(p, from(at, 2.2f * k, -1.7f * k), 3.5f * k, 170, 470, 20, 1.45f * k, color);
}

void mark_both(const struct paint *p, struct point at, bool on)
{
	static const struct point places[2][2] = { { { 0.75f, 0.75f }, { 9.75f, 11.75f } }, { { 2.75f, 3.75f }, { 7.75f, 8.75f } } };
	const float k = 1.13f;

	for (int i = 0; i < 2; i++) {
		const struct point o = from(at, (places[on][i].x - 11.5f) * k, (places[on][i].y - 10.5f) * k);

		paint_outline_inside(p, box(o, -0.75f, -0.75f, 12.5f * k + 1.5f, 8.5f * k + 1.5f), 0, 1.5f, color_rgb(on ? 0x1473eb : 0xffffff));
	}
}

void mark_gain(const struct paint *p, struct point at, float angle, bool lit)
{
	const float up = angle - 90;
	const float x = cosf(up * (PI / 180));
	const float y = sinf(up * (PI / 180));

	paint_circle(p, at, 10, color_rgb(0x191919));
	if (lit && fabsf(angle) > 1)
		round_line(p, at, 8.75f, -90, up, (int)fmaxf(ceilf(fabsf(angle) / 4), 2), 2.5f, color_rgb(0x1473eb));
	paint_straight(p, from(at, x * 4.5f, y * 4.5f), from(at, x * 10, y * 10), 2, color_rgb(lit ? 0xffffff : 0xc8c8c8));
}

void mark_headphones(const struct paint *p, struct point at, struct color color)
{
	round_line(p, from(at, 0, 2), 7.5f, 180, 360, 16, 1.8f, color);
	paint_rect(p, box(at, -9, 1.5f, 3.5f, 7), 1, color);
	paint_rect(p, box(at, 5.5f, 1.5f, 3.5f, 7), 1, color);
}

void mark_scissors(const struct paint *p, struct point at, struct color color)
{
	for (int way = -1; way <= 1; way += 2) {
		paint_disc(p, from(at, 3 * (float)way, 3.8f), 1.9f, COLOR_NONE, 1.1f, color);
		paint_straight(p, from(at, 2 * (float)way, 2.1f), from(at, -2.7f * (float)way, -6), 1.2f, color);
	}
}

void mark_capture(const struct paint *p, struct rect r, struct color color)
{
	paint_outline_inside(p, (struct rect){ r.x0, r.y0, r.x1 - 3, r.y1 - 3 }, 2, 1.2f, color);
	paint_disc(p, (struct point){ r.x1 - 2, r.y1 - 2 }, 1.6f, COLOR_NONE, 1.2f, color);
}

void mark_file(const struct paint *p, struct rect r, enum mark_file file, struct color color)
{
	static const float bars[] = { 0.3f, 0.7f, 1, 0.55f, 0.85f, 0.4f };
	const float x0 = r.x0 + 0.6f, y0 = r.y0 + 0.6f, x1 = r.x1 - 0.6f, y1 = r.y1 - 0.6f;
	const float cut = file == MARK_NEW ? 5 : 3, middle = (r.y0 + r.y1) / 2;

	if (file == MARK_RENDER) {
		const float step = (r.x1 - r.x0 - 1.5f) / 5;

		for (int i = 0; i < 6; i++) {
			const float x = r.x0 + (float)i * step, half = bars[i] * (r.y1 - r.y0) / 2;

			paint_rect(p, (struct rect){ x, middle - half, x + 1.5f, middle + half }, 0, color);
		}
		return;
	}
	paint_loop(p, (struct point[]){ { x0, y0 }, { x1 - cut, y0 }, { x1, y0 + cut }, { x1, y1 }, { x0, y1 } }, 5, 1.2f, color);
	if (file == MARK_NEW) {
		paint_line(p, (struct point[]){ { x1 - cut, y0 }, { x1 - cut, y0 + cut }, { x1, y0 + cut } }, 3, 1.2f, color);
	} else {
		paint_rect(p, (struct rect){ r.x0 + 3, r.y0, r.x1 - 5, r.y0 + 4.5f }, 0, color);
		paint_line(p, (struct point[]){ { r.x0 + 3, y1 }, { r.x0 + 3, y1 - 5 }, { r.x1 - 3, y1 - 5 }, { r.x1 - 3, y1 } }, 4, 1.2f, color);
	}
}
