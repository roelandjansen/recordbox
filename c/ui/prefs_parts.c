#include "prefs_parts.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "controls.h"

#define PI 3.14159265f
#define KNOB_FROM (1.2f * PI)
#define KNOB_TO (2.8f * PI)
#define KNOB_RADIUS 20.25f
#define KNOB_THICK 5.5f

//
// Drawings
//

// `angle` from straight up, to the right.
static struct point around(struct point c, float angle, float radius)
{
	return (struct point){ c.x + radius * sinf(angle), c.y - radius * cosf(angle) };
}

static void knob_ring(const struct paint *p, struct point c, float to, struct color color)
{
	struct point points[41];

	for (int i = 0; i < 41; i++)
		points[i] = around(c, KNOB_FROM + (to - KNOB_FROM) * (float)i / 40, KNOB_RADIUS);
	paint_line(p, points, 41, KNOB_THICK, color);
}

void prefs_knob(const struct paint *p, struct point at, float value, bool light, bool enabled)
{
	const struct point c = { at.x + 30, at.y + 25 };
	const float dim = enabled ? 1 : 0.35f;
	const float now = KNOB_FROM + (KNOB_TO - KNOB_FROM) * fminf(fmaxf(value, 0), 1);

	knob_ring(p, c, KNOB_TO, color_dim(theme_color(THEME_SEP, light), dim));
	if (value > 0)
		knob_ring(p, c, now, color_dim(theme_color(THEME_BLUE, light), dim));
	paint_straight(p, around(c, now, KNOB_RADIUS - KNOB_THICK / 2 - 2), around(c, now, KNOB_RADIUS + KNOB_THICK / 2 + 2.5f), 1.5f,
		color_dim(theme_color(THEME_WHITE, light), dim));
}

void prefs_curve(const struct paint *p, struct point at, uint32_t kind, struct color color)
{
	const uint32_t corner = mesh_vertex(p->mesh, at.x + 24, at.y, color);
	uint32_t last = mesh_vertex(p->mesh, at.x, at.y, color);

	// (A fan from the right bottom keeps every triangle inside of the shape.)
	for (int i = 0; i <= 24; i++) {
		const float t = (float)i / 24;
		const float up = 15 * (kind == 0 ? powf(t, 4) : kind == 1 ? t : 0.6f + 0.4f * powf(t, 0.35f));
		const uint32_t next = mesh_vertex(p->mesh, at.x + (float)i, at.y - (kind == 0 ? fmaxf(up, 1.5f) : up), color);

		mesh_triangle(p->mesh, corner, last, next);
		last = next;
	}
}

void prefs_crossfade(const struct paint *p, struct point at, bool sharp, struct color color)
{
	const float in = sharp ? 6 : 19, y = sharp ? 0.5f : 1;

	paint_straight(p, at, (struct point){ at.x + 20, at.y }, 1.5f, color);
	paint_straight(p, (struct point){ at.x + 1, at.y + 11 }, (struct point){ at.x + in, at.y + y }, 1.5f, color);
	paint_straight(p, (struct point){ at.x + 19, at.y + 11 }, (struct point){ at.x + 20 - in, at.y + y }, 1.5f, color);
}

void prefs_signal(const struct paint *p, struct point at, bool light)
{
	const struct rect r = { at.x + 12, at.y + 36, at.x + 132, at.y + 156 };
	const struct color lines = theme_gray(0x323232, light);
	const float x = (r.x0 + r.x1) / 2, y = (r.y0 + r.y1) / 2;

	paint_rect(p, (struct rect){ at.x, at.y, at.x + 294, at.y + 222 }, 0, theme_gray(0x191919, light));
	paint_rect(p, r, 0, color_rgb(0));
	paint_straight(p, (struct point){ x, r.y0 }, (struct point){ x, r.y1 }, 1, lines);
	paint_straight(p, (struct point){ r.x0, y }, (struct point){ r.x1, y }, 1, lines);
}

void prefs_turntable(const struct paint *p, struct point at, bool light)
{
	const struct color c = theme_gray(0x646464, light);

	paint_outline_inside(p, (struct rect){ at.x, at.y, at.x + 150, at.y + 133 }, 4, 1, c);
	paint_disc(p, (struct point){ at.x + 75, at.y + 66.5f }, 44, COLOR_NONE, 1, c);
}

void prefs_channel(const struct paint *p, struct point at, bool light)
{
	paint_disc(p, at, 9, COLOR_NONE, 1.5f, theme_gray(0x646464, light));
}

void prefs_jog(const struct paint *p, struct point at, bool light)
{
	paint_rect(p, (struct rect){ at.x, at.y, at.x + 100, at.y + 100 }, 0, theme_gray(0, light));
	paint_disc(p, (struct point){ at.x + 50, at.y + 50 }, 46, COLOR_NONE, 1, theme_gray(0x323232, light));
}

void prefs_color(const struct paint *p, struct rect r, struct color color, bool light)
{
	const float y = (r.y0 + r.y1) / 2, down = floorf(y);
	const struct point arrow[] = { { r.x1 - 27, down - 2 }, { r.x1 - 20, down + 3 }, { r.x1 - 13, down - 2 } };

	paint_rect(p, r, 0, theme_color(THEME_GREY, light));
	paint_circle(p, (struct point){ r.x0 + 20, y }, 5, color);
	paint_line(p, arrow, 3, 2, theme_color(THEME_BG2, light));
}

//
// The two lists
//

static struct rect at_size(struct rect r, float x, float y, float w, float h)
{
	return (struct rect){ r.x0 + x, r.y0 + y, r.x0 + x + w, r.y0 + y + h };
}

struct rect prefs_order_list(struct rect r, uint32_t list)
{
	return list ? at_size(r, 344, 54, 264, 387) : at_size(r, 20, 54, 264, 410);
}

static bool move_show(struct panel *p, uint32_t id, struct rect r, const char *sign, bool enabled, const char *tip)
{
	const struct panel_text text = { PANEL_FONT_DIALOG, 12, panel_color(p, enabled ? THEME_WHITE : THEME_OFF) };
	const struct panel_use use = panel_react(p, id, r, enabled ? REACT_CLICK : 0);
	const struct look look = { panel_paint(p), p->light, enabled };

	control_button(&look, r, use.hover, use.press);
	panel_write(p, &text, (struct point){ (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2 }, (struct point){ 0.5f, 0.5f }, sign, strlen(sign));
	panel_tip(p, id, tip, strlen(tip));
	return use.clicked;
}

static bool order_show(struct panel *p, uint32_t id, struct rect r, bool up, bool enabled)
{
	const char *tip = up ? "Up" : "Down";
	const struct panel_use use = panel_react(p, id, r, enabled ? REACT_CLICK : 0);
	const float edge = up ? 12 : 8, tip_y = up ? 8 : 12;
	const struct point points[] = { { r.x0 + 6, r.y0 + edge }, { r.x0 + 10, r.y0 + tip_y }, { r.x0 + 14, r.y0 + edge } };
	const struct color ground = enabled ? color_mix(theme_gray(0x555555, p->light), theme_gray(0x666666, p->light), use.hover) : theme_gray(0x3A3A3A, p->light);
	const struct paint paint = panel_paint(p);

	paint_rect(&paint, r, 2, ground);
	paint_line(&paint, points, 3, 1, panel_color(p, enabled ? THEME_WHITE : THEME_OFF));
	panel_tip(p, id, tip, strlen(tip));
	return use.clicked;
}

enum prefs_order_done prefs_order_show(struct panel *p, struct rect r, const struct prefs_order *o)
{
	enum prefs_order_done done = PREFS_ORDER_NOTHING;

	panel_rect(p, r, panel_color(p, THEME_BG2));
	for (uint32_t i = 0; i < 2; i++) {
		const struct rect list = prefs_order_list(r, i);
		const struct panel_text head = { PANEL_FONT_DIALOG_BOLD, i ? 15.75f : 14, panel_color(p, THEME_WHITE) };

		panel_rect(p, list, panel_color(p, THEME_BG));
		panel_write(p, &head, (struct point){ (list.x0 + list.x1) / 2, r.y0 + (i ? 30.75f : 29.5f) }, (struct point){ 0.5f, 0.5f }, o->heads[i],
			strlen(o->heads[i]));
	}
	if (move_show(p, PREFS_ORDER_ADD, at_size(r, 304, 221, 20, 20), ">", o->can_add, "Make active"))
		done = PREFS_ORDER_ADD;
	if (move_show(p, PREFS_ORDER_REMOVE, at_size(r, 304, 251, 20, 20), "<", o->can_remove,
		o->can_remove ? "Make inactive" : "Greyed items are always shown on the players."))
		done = PREFS_ORDER_REMOVE;
	if (order_show(p, PREFS_ORDER_DOWN, at_size(r, 452, 446, 20, 20), false, o->can_go_down))
		done = PREFS_ORDER_DOWN;
	if (order_show(p, PREFS_ORDER_UP, at_size(r, 478, 446, 20, 20), true, o->can_go_up))
		done = PREFS_ORDER_UP;
	return done;
}

uint32_t prefs_names_show(struct panel *p, struct rect r, const struct prefs_name *names, uint32_t count)
{
	uint32_t clicked = 0;

	for (uint32_t i = 0; i < count; i++) {
		const struct prefs_name *n = &names[i];
		const struct rect row = at_size(r, 0, PREFS_NAME_HEIGHT * (float)i, r.x1 - r.x0, PREFS_NAME_HEIGHT);
		const struct panel_use use = panel_react(p, i, row, REACT_CLICK);
		const struct color letters = panel_color(p, n->chosen ? THEME_ON_ACCENT : n->fixed ? THEME_OFF : THEME_WHITE);
		const struct panel_text text = { PANEL_FONT_DIALOG, 13, letters };

		if (n->chosen)
			panel_rect(p, row, panel_color(p, THEME_BLUE));
		panel_write_in(p, &text, (struct rect){ row.x0 + 6, row.y0, row.x1 - 6, row.y1 }, n->name, n->length);
		if (use.clicked)
			clicked = i + 1;
	}
	return clicked;
}

//
// The keys
//

static bool head_show(struct panel *p, struct rect r, const struct prefs_key *k)
{
	const float x = r.x0 + 12, y = (r.y0 + r.y1) / 2;
	const struct point open[] = { { x - 4, y - 2.5f }, { x + 4, y - 2.5f }, { x, y + 3.5f } };
	const struct point closed[] = { { x - 2.5f, y - 4 }, { x + 3.5f, y }, { x - 2.5f, y + 4 } };
	const struct panel_use use = panel_react(p, k->id, r, REACT_CLICK);
	const struct paint paint = panel_paint(p);

	paint_polygon(&paint, k->open ? open : closed, 3, color_mix(panel_color(p, THEME_DIM2), panel_color(p, THEME_WHITE), use.hover));
	panel_label(p, true, 16, panel_color(p, THEME_WHITE), (struct rect){ r.x0 + 24, r.y0, r.x1, r.y1 }, LABEL_LEFT, k->name, k->name_length);
	return use.clicked;
}

static bool key_show(struct panel *p, struct rect r, const struct prefs_key *k, bool fixed)
{
	const struct rect name = { r.x0 + 40, r.y0, r.x1 - 190, r.y1 };
	const struct rect key = { r.x1 - 186, r.y0 + 2, r.x1 - 16, r.y0 + 22 };
	const struct panel_use use = panel_react(p, k->id, key, fixed ? 0 : REACT_CLICK);
	const struct color ground = color_mix(theme_gray(0x323232, p->light), theme_gray(0x3C3C3C, p->light), use.hover);
	const struct paint paint = panel_paint(p);

	paint_rect(&paint, key, 3, k->waits ? panel_color(p, THEME_BLUE) : ground);
	panel_label(p, false, 15, panel_color(p, k->works ? THEME_WHITE : THEME_DIM2), name, LABEL_LEFT, k->name, k->name_length);
	panel_label(p, false, 14, panel_color(p, fixed ? THEME_DIM2 : k->waits ? THEME_ON_ACCENT : THEME_WHITE), key, LABEL_CENTER, k->key, k->key_length);
	panel_tip(p, k->id, k->tip, k->tip_length);
	return use.clicked;
}

uint32_t prefs_keys_show(struct panel *p, struct rect r, const struct prefs_key *keys, uint32_t count, bool fixed)
{
	uint32_t clicked = 0;

	for (uint32_t i = 0; i < count; i++) {
		const struct rect row = at_size(r, 0, PREFS_KEY_HEIGHT * (float)i, r.x1 - r.x0, PREFS_KEY_HEIGHT);

		if (keys[i].key ? key_show(p, row, &keys[i], fixed) : head_show(p, row, &keys[i]))
			clicked = i + 1;
	}
	return clicked;
}

//
// What is silence
//

#define SILENCE_LOW -78.0f
#define SILENCE_RANGE 72.0f
#define SILENCE_USUAL -38.0f
#define SILENCE_HANDLE 5.0f

// From the left end of r.
static float level_at(struct rect r, float db)
{
	return r.x0 + (r.x1 - r.x0) * ((fminf(fmaxf(db, SILENCE_LOW), SILENCE_LOW + SILENCE_RANGE) - SILENCE_LOW) / SILENCE_RANGE);
}

float prefs_silence_show(struct panel *p, struct rect r, const struct prefs_silence *s)
{
	const struct rect field = at_size(r, 84, 0, 100, 20), track = at_size(r, 200, 0, 398, 20);
	const float way = track.x1 - track.x0 - SILENCE_HANDLE, middle = (track.y0 + track.y1) / 2;
	const struct panel_text number = { PANEL_FONT_DIALOG, 13.5f, color_rgb(0) }, ends = { PANEL_FONT_DIALOG, 12, panel_color(p, THEME_WHITE) };
	const struct panel_use use = panel_react(p, 1, track, REACT_CLICK | REACT_DRAG);
	const struct paint paint = panel_paint(p);
	float value = s->value;
	char now[16];

	if (use.double_clicked || (use.clicked && use.with_key))
		value = SILENCE_USUAL;
	else if (use.has_at)
		value = roundf(SILENCE_LOW + SILENCE_RANGE * fminf(fmaxf((use.at.x - track.x0 - SILENCE_HANDLE) / way, 0), 1));

	const float x = track.x0 + (value - SILENCE_LOW) / SILENCE_RANGE * way + 2.5f;

	snprintf(now, sizeof(now), "%ddB", (int)roundf(value));
	panel_rect(p, field, panel_color(p, THEME_ON_ACCENT));
	panel_rect(p, (struct rect){ track.x0, middle - 2, track.x1, middle + 2 }, theme_gray(0x0F0F0F, p->light));
	paint_rect(&paint, (struct rect){ x, track.y0, x + SILENCE_HANDLE, track.y1 }, 0.5f, theme_gray(0xE6E6E6, p->light));

	// (rekordbox draws each 280 x 12 with a black edge of 1, and makes it larger.)
	for (uint32_t i = 0; i < 2; i++) {
		const struct rect row = at_size(r, 164, 36 + 15 * (float)i, 300, 15);

		panel_rect(p, row, color_rgb(0));
		panel_rect(p, (struct rect){ row.x0 + 1.3f, row.y0 + 1.25f, row.x1 - 1, row.y1 - 1 }, panel_color(p, THEME_WHITE));
		if (s->levels[i] > SILENCE_LOW)
			panel_rect(p, (struct rect){ row.x0, row.y0, level_at(row, s->levels[i]), row.y1 }, color_rgb(0));
		if (s->peaks[i] > SILENCE_LOW)
			panel_rect(p, (struct rect){ level_at(row, s->peaks[i]), row.y0, fminf(level_at(row, s->peaks[i]) + 2, row.x1), row.y1 }, color_rgb(0));
	}
	panel_write(p, &number, (struct point){ (field.x0 + field.x1) / 2, middle }, (struct point){ 0.5f, 0.5f }, now, strlen(now));
	panel_write(p, &ends, (struct point){ r.x0 + 169, r.y0 + 73.5f }, (struct point){ 0, 0.5f }, "-78dB", 5);
	panel_write(p, &ends, (struct point){ r.x0 + 458.5f, r.y0 + 73.5f }, (struct point){ 1, 0.5f }, "-6dB", 4);
	return value;
}
