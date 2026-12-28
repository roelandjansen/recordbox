#include "recorder.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#define RADIANS (3.14159265358979f / 180)
#define KNOB_STEPS 36

// Where things are, from the left top of the strip, and the sizes of the times.
struct places {
	struct rect source;
	struct rect knob;
	struct rect indicator;
	float bar;			// the height of each of its two bars
	struct rect button;
	struct rect recorded;
	struct rect slash;
	struct rect left;
	float recorded_size;
	float slash_size;
	float left_size;
};

// As rekordbox has them.
static const struct places wide = {
	.source = { 0, 14, 88, 32 },
	.knob = { 112, 14, 136, 38 },
	.indicator = { 141, 18, 221, 29 },
	.bar = 4,
	.button = { 245, 6, 277, 38 },
	.recorded = { 301, 12, 371, 32 },
	.slash = { 373, 16, 382, 31 },
	.left = { 384, 16, 438, 31 },
	.recorded_size = 17,
	.slash_size = 12.5f,
	.left_size = 13.4f,
};

static const struct places small = {
	.source = { 0, 10, 88, 28 },
	.knob = { 98, 10, 122, 34 },
	.indicator = { 127, 15, 207, 24 },
	.bar = 3,
	.button = { 217, 9, 238, 28 },
	.recorded = { 243, 13, 293, 27 },
	.slash = { 295, 15, 302, 26 },
	.left = { 304, 15, 344, 26 },
	.recorded_size = 9,
	.slash_size = 9,
	.left_size = 9,
};

static struct rect moved(struct rect r, struct point by)
{
	return (struct rect){ r.x0 + by.x, r.y0 + by.y, r.x1 + by.x, r.y1 + by.y };
}

static struct point middle(struct rect r)
{
	return (struct point){ (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2 };
}

static struct color gray(const struct panel *p, uint32_t rgb)
{
	return theme_gray(rgb, p->light);
}

static void tip(struct panel *p, const struct recorder *rec, uint32_t id, const char *s)
{
	if (rec->tips)
		panel_tip(p, id, s, strlen(s));
}

static void source(struct panel *p, struct rect r, const struct recorder *rec)
{
	static const char name[] = "Master Out";
	const struct color white = panel_color(p, THEME_WHITE);
	const struct panel_text style = { PANEL_FONT_BOLD, 11.75f, white };
	const float y = middle(r).y + 0.25f;
	const float x = r.x1 - 4.25f;
	const struct point arrow[] = { { x - 3.6f, y - 2 }, { x, y + 2 }, { x + 3.6f, y - 2 } };
	struct paint paint;

	panel_react(p, RECORDER_SOURCE, r, REACT_CLICK);
	panel_write(p, &style, (struct point){ r.x0 + 6, y }, (struct point){ 0, 0.5f }, name, sizeof(name) - 1);
	paint = panel_paint(p);
	paint_line(&paint, arrow, 3, 1, white);
	tip(p, rec, RECORDER_SOURCE, "Recording source:\nSelect a channel to be recorded.");
}

// From the left bottom over the top to the right bottom.
static struct point on_knob(struct point at, float value, float radius)
{
	const float angle = (-225 + 270 * value) * RADIANS;

	return (struct point){ at.x + cosf(angle) * radius, at.y + sinf(angle) * radius };
}

// Dragged up or down; a double click for the middle.
static void knob(struct panel *p, struct rect r, const struct recorder *rec, struct recorder_use *use)
{
	const struct panel_use a = panel_react(p, RECORDER_LEVEL, r, REACT_CLICK | REACT_DRAG);
	const struct paint paint = panel_paint(p);
	const struct point at = middle(r);
	struct point ring[KNOB_STEPS + 1];
	float value;

	if (a.double_clicked)
		use->level = 0;
	else if (a.dragged)
		use->level = fmaxf(-1, fminf(1, rec->level - a.moved.y / 75));
	use->level_set = a.double_clicked || a.let_go;

	for (int i = 0; i <= KNOB_STEPS; i++)
		ring[i] = on_knob(at, (float)i / KNOB_STEPS, 8.75f);
	paint_line(&paint, ring, KNOB_STEPS + 1, 2.5f, color_mix(gray(p, 0x323232), gray(p, 0x464646), a.hover));
	value = (use->level + 1) / 2;
	paint_straight(&paint, on_knob(at, value, 5.5f), on_knob(at, value, 10), 2, panel_color(p, THEME_WHITE));
	tip(p, rec, RECORDER_LEVEL, "Recording Level knob:\nAdjust recording level.");
}

// Green, then amber, and red at the end.
struct color recorder_segment(uint32_t n)
{
	static const struct {
		float at;
		float rgb[3];
	} stops[] = {
		{ 0, { 5, 153, 66 } }, { 44, { 10, 153, 65 } }, { 70, { 224, 143, 0 } }, { 78, { 224, 143, 0 } }, { 87, { 196, 12, 10 } },
	};
	const float x = n < RECORDER_SEGMENTS ? (float)n : RECORDER_SEGMENTS - 1;
	size_t i = 0;
	float rgb[3];

	while (i + 2 < sizeof(stops) / sizeof(stops[0]) && stops[i + 1].at <= x)
		i++;
	for (int k = 0; k < 3; k++)
		rgb[k] = stops[i].rgb[k] + (stops[i + 1].rgb[k] - stops[i].rgb[k]) * ((x - stops[i].at) / (stops[i + 1].at - stops[i].at));
	return (struct color){ (uint8_t)rgb[0], (uint8_t)rgb[1], (uint8_t)rgb[2], 255 };
}

static void segment(const struct paint *paint, struct rect bar, uint32_t n)
{
	const float width = (bar.x1 - bar.x0) / RECORDER_SEGMENTS;
	const float x = bar.x0 + width * (float)n;
	const struct color color = recorder_segment(n);

	// Without soft edges, as they touch.
	paint_gradient(paint, (struct rect){ x, bar.y0, x + width, bar.y1 }, color, color);
}

static void indicator(struct panel *p, struct rect r, float height, const struct recorder *rec)
{
	for (int i = 0; i < 2; i++) {
		const float y = i ? r.y1 - height : r.y0;
		const struct rect bar = { r.x0, y, r.x1, y + height };
		const uint32_t shown = rec->shown[i] < RECORDER_SEGMENTS ? rec->shown[i] : RECORDER_SEGMENTS;
		const struct paint paint = panel_paint(p);

		panel_rect(p, bar, gray(p, 0x323232));
		for (uint32_t n = 0; n < shown; n++)
			segment(&paint, bar, n);
		if (rec->held[i] > shown && rec->held[i] <= RECORDER_SEGMENTS)
			segment(&paint, bar, rec->held[i] - 1);
	}
	panel_react(p, RECORDER_INDICATOR, (struct rect){ r.x0 - 2, r.y0 - 2, r.x1 + 2, r.y1 + 2 }, 0);
	tip(p, rec, RECORDER_INDICATOR, "Recording Level Indicator:\nShow recording level.");
}

// A tile of 21 x 19 with a disc, as large as fits.
static void button(struct panel *p, struct rect r, const struct recorder *rec, struct recorder_use *use)
{
	const struct panel_use a = panel_react(p, RECORDER_BUTTON, r, REACT_CLICK);
	const struct paint paint = panel_paint(p);
	const struct point at = middle(r);
	const struct color red = color_rgb(0xc80000);
	const float k = fminf((r.x1 - r.x0) / 21, (r.y1 - r.y0) / 19);
	const struct rect tile = { at.x - 10.5f * k, at.y - 9.5f * k, at.x + 10.5f * k, at.y + 9.5f * k };

	use->pressed = a.clicked;
	paint_rect(&paint, tile, 2 * k, rec->lit ? red : color_mix(gray(p, 0x292929), gray(p, 0x343434), a.hover));
	paint_circle(&paint, (struct point){ at.x, at.y - 0.5f * k }, 5 * k, rec->lit ? gray(p, 0xafafaf) : red);
	tip(p, rec, RECORDER_BUTTON, "Start/Stop recording.");
}

static void write_time(struct panel *p, float size, struct color color, struct point at, struct point align, uint64_t seconds)
{
	const struct panel_text style = { PANEL_FONT, size, color };
	char s[40];
	const int length = snprintf(s, sizeof(s), "%02llu:%02llu:%02llu", (unsigned long long)(seconds / 3600),
		(unsigned long long)(seconds % 3600 / 60), (unsigned long long)(seconds % 60));

	panel_write(p, &style, at, align, s, (size_t)length);
}

static void times(struct panel *p, const struct places *b, struct point o, const struct recorder *rec)
{
	const struct rect recorded = moved(b->recorded, o);
	const struct rect left = moved(b->left, o);
	const struct point slash = middle(moved(b->slash, o));
	const struct color dim = gray(p, 0x878787);
	const struct panel_text style = { PANEL_FONT, b->slash_size, dim };
	const struct rect all = { recorded.x0, fminf(recorded.y0, left.y0), left.x1, fmaxf(recorded.y1, left.y1) };

	write_time(p, b->recorded_size, rec->wide ? dim : panel_color(p, THEME_WHITE),
		(struct point){ recorded.x1 + 0.25f, middle(recorded).y + 0.25f }, (struct point){ 1, 0.5f }, rec->recorded);
	panel_write(p, &style, (struct point){ slash.x - 0.5f, slash.y + 0.25f }, (struct point){ 0.5f, 0.5f }, "/", 1);
	write_time(p, b->left_size, dim, (struct point){ left.x0, middle(left).y + 0.25f }, (struct point){ 0, 0.5f }, rec->left);
	panel_react(p, RECORDER_TIME, all, 0);
	tip(p, rec, RECORDER_TIME, "Show recorded time and remaining time.");
}

struct recorder_use recorder_show(struct panel *p, struct rect r, const struct recorder *rec)
{
	const struct places *b = rec->wide ? &wide : &small;
	const struct point o = { r.x1 - 10 - b->left.x1, r.y0 };
	struct recorder_use use = { .level = rec->level };

	if (rec->wide)
		panel_rect(p, r, panel_color(p, THEME_BG2));
	source(p, moved(b->source, o), rec);
	knob(p, moved(b->knob, o), rec, &use);
	indicator(p, moved(b->indicator, o), b->bar, rec);
	button(p, moved(b->button, o), rec, &use);
	times(p, b, o, rec);
	return use;
}
