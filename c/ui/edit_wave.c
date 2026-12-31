#include "edit_wave.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

// More of them are not in one picture; see PANEL_PARTS.
#define LETTERS 40

#define GROUND 0x191919
#define FRAME 0x323232
#define BAR 0x4b4b4b
#define BLUE 0x007de1
#define CHOSEN 0x40a0ff
#define RULER 16

static const struct point CENTER = { 0.5f, 0.5f };
static const struct point LEFT = { 0, 0.5f };
static const struct color BLACK = { 0, 0, 0, 255 };

// rekordbox gives the height of a line, and this is that of the letters.
static float letters(float line)
{
	return line * 0.895f;
}

static void upright(struct panel *p, float x0, float x1, float y0, float y1, struct color c)
{
	panel_rect(p, (struct rect){ x0, y0, x1, y1 }, c);
}

//
// All of it
//

static double whole_scale(struct rect r, const struct edit_whole *w)
{
	return (double)(r.x1 - r.x0) / fmax(w->length, 1);
}

void edit_whole_back_show(struct panel *p, struct rect r, const struct edit_whole *w)
{
	const double scale = whole_scale(r, w);

	panel_cut(p, &r);
	panel_rect(p, r, color_rgb(BAR));
	for (double at = 32; at < w->length; at += 32) {
		const float x = r.x0 + (float)(at * scale);

		upright(p, x, x + 1, r.y0, r.y1, color_rgb(GROUND));
	}
	panel_cut(p, NULL);
}

void edit_whole_show(struct panel *p, struct rect r, const struct edit_whole *w)
{
	const double scale = whole_scale(r, w);
	const struct color blue = color_rgb(BLUE);
	const float play = r.x0 + (float)(w->play * scale);

	panel_cut(p, &r);
	if (w->shows.to > w->shows.from) {
		const float x = r.x0 + (float)(w->shows.from * scale);

		panel_outline(p, (struct rect){ x, r.y0, fmaxf(r.x0 + (float)(w->shows.to * scale), x + 2), r.y1 }, 1, blue);
	}
	for (uint32_t i = 0; i < w->chosen.kind; i++) {
		const float x = r.x0 + (float)((i ? w->chosen.at.to : w->chosen.at.from) * scale);

		upright(p, x, x + 1, r.y0, r.y1, blue);
	}
	upright(p, play - 2, play + 2, r.y0 + 2, r.y1 - 2, BLACK);
	upright(p, play - 1.5f, play + 1.5f, r.y0 + 2, r.y1 - 2, blue);
	panel_cut(p, NULL);
	panel_react(p, 1, r, REACT_CLICK | REACT_DRAG);
}

//
// A part of it
//

static float along(struct rect r, const struct edit_wave *w, double beat)
{
	return r.x0 + (float)((beat - w->from) * w->scale);
}

// Lines of the beats and the numbers of the bars: fewer of them if there is no room.
static void draw_beats(struct panel *p, struct rect r, const struct edit_wave *w)
{
	const struct panel_text style = { PANEL_FONT, letters(12), color_rgb(0xafafaf) };
	const double visible = (double)(r.x1 - r.x0) / w->scale;
	const long long first = (long long)fmax(floor(w->from), 0);
	const long long last = (long long)fmin(ceil(w->from + visible), w->length);
	const long long off = ((w->bar % 4) + 4) % 4;
	long long lines = 1, labels = 1;
	struct paint paint;

	while (lines < 64 && (double)lines * w->scale < 5)
		lines *= 4;
	while (labels < 512 && (double)labels * w->scale < 38)
		labels *= labels == 1 ? 4 : 2;
	for (long long k = first; k <= last; k++) {
		const long long at = k - off;
		const long long bar = at >= 0 ? at / 4 : -((3 - at) / 4);
		char name[48];

		if (at % labels || !((double)k < w->length))
			continue;
		panel_write(p, &style, (struct point){ along(r, w, (double)k) + 3, r.y0 + 7 }, LEFT, name,
			(size_t)snprintf(name, sizeof(name), "%lld.%lld", bar + 1 + (off > 0), at - 4 * bar + 1));
	}
	paint = panel_paint(p);
	for (long long k = first; k <= last; k++) {
		const bool bar = (k - off) % 4 == 0;
		const float x = roundf(along(r, w, (double)k) - 0.5f);
		const struct color c = color_rgb(bar ? BAR : FRAME);

		if ((k - off) % lines == 0)
			paint_gradient(&paint, (struct rect){ x, r.y0 + (bar ? 10 : 13), x + 1, r.y1 }, c, c);
	}
}

struct rect edit_wave_back_show(struct panel *p, struct rect r, const struct edit_wave *w)
{
	const float x0 = fmaxf(along(r, w, 0), r.x0), x1 = fminf(along(r, w, w->length), r.x1);

	panel_cut(p, &r);
	panel_rect(p, r, BLACK);
	upright(p, x0, x1, r.y0, r.y0 + RULER, color_rgb(FRAME));
	upright(p, x0, x1, r.y0 + RULER, r.y1, color_rgb(GROUND));
	draw_beats(p, r, w);
	panel_cut(p, NULL);
	return (struct rect){ r.x0, r.y0 + RULER, r.x1, r.y1 };
}

static void draw_cues(struct panel *p, struct rect r, const struct edit_wave *w)
{
	size_t named = 0;

	for (size_t i = 0; i < w->cue_count; i++) {
		const struct overview_cue *c = &w->cues[i];
		const float x = along(r, w, c->start), end = c->letter && c->end > c->start ? along(r, w, c->end) : x;

		if (end < r.x0 - 13 || x > r.x1 + 9)
			continue;
		if (!c->letter) {
			const struct paint paint = panel_paint(p);

			mark_triangle(&paint, (struct point){ x, r.y0 + RULER }, 1, c->color);
			continue;
		}
		if (end > x)
			upright(p, x, end, r.y1 - 5, r.y1, color_dim(c->color, 0.6f));
		upright(p, x - 0.5f, x + 0.5f, r.y0, r.y1, c->color);
		if (named++ < LETTERS) {
			const struct panel_text style = { PANEL_FONT_BOLD, 8.5f, BLACK };
			const struct rect box = { x, r.y0 + 1, x + 12, r.y0 + 13 };
			const struct paint paint = panel_paint(p);

			paint_rect(&paint, box, 1, c->color);
			panel_write(p, &style, player_middle(box), CENTER, &c->letter, 1);
		}
	}
}

// How long the range is, in white with a black edge.
static void write_length(struct panel *p, struct rect r, float x, double length, double bpm)
{
	static const struct point around[] = { { -1, 0 }, { 1, 0 }, { 0, -1 }, { 0, 1 }, { 0, 0 } };
	const long long count = (long long)fmax(round(length), 0);
	const long long seconds = (long long)floor(length * 60 / fmax(bpm, 1e-6));
	char lines[3][48];
	float y = (r.y0 + RULER + r.y1) / 2 - 26;

	snprintf(lines[0], sizeof(lines[0]), "%lld.%lld Bars", count / 4, count % 4);
	snprintf(lines[1], sizeof(lines[1]), "%lld Beats", count);
	snprintf(lines[2], sizeof(lines[2]), "%02lld:%02lld", seconds / 60, seconds % 60);
	for (int i = 0; i < 3; i++) {
		const float size = i ? 14 : 18;

		for (int n = 0; n < 5; n++) {
			const struct panel_text style = { PANEL_FONT, letters(size), n == 4 ? panel_color(p, THEME_WHITE) : BLACK };

			panel_write(p, &style, (struct point){ x + around[n].x, y + around[n].y }, (struct point){ 0.5f, 0 }, lines[i], strlen(lines[i]));
		}
		y += size + 1;
	}
}

static void draw_chosen(struct panel *p, struct rect r, const struct edit_wave *w)
{
	const struct color c = color_rgb(CHOSEN);
	const float x0 = along(r, w, w->chosen.at.from), x1 = along(r, w, w->chosen.at.to);

	if (w->chosen.kind == EDIT_NO_CHOICE)
		return;
	if (w->chosen.kind == EDIT_RANGE) {
		const float middle = (fmaxf(x0, r.x0) + fminf(x1, r.x1)) / 2;

		upright(p, x0, x1, r.y0 + RULER, r.y1, color_fade(c, 76 / 255.0f));
		upright(p, x0 - 0.5f, x0 + 0.5f, r.y0, r.y1, c);
		upright(p, x1 - 0.5f, x1 + 0.5f, r.y0, r.y1, c);
		write_length(p, r, fmaxf(fminf(middle, r.x1 - 50), r.x0 + 50), w->chosen.at.to - w->chosen.at.from, w->bpm);
	} else {
		struct paint paint;

		upright(p, x0 - 0.5f, x0 + 0.5f, r.y0, r.y1, c);
		paint = panel_paint(p);
		paint_polygon(&paint, (struct point[]){ { x0 - 4, r.y0 }, { x0 + 4, r.y0 }, { x0, r.y0 + 6 } }, 3, c);
	}
}

static void draw_bpm(struct panel *p, struct rect r, double bpm)
{
	const struct color white = panel_color(p, THEME_WHITE);
	const struct panel_text large = { PANEL_FONT, letters(18), white }, small = { PANEL_FONT, letters(13), white };
	const struct rect box = { r.x0, r.y0 + 31, r.x0 + 56, r.y0 + 57 };
	const long long hundredths = llround(bpm * 100);
	const float y = (box.y0 + box.y1) / 2;
	char s[32];
	struct rect at;

	panel_rect(p, box, (struct color){ 0, 0, 0, 153 });
	at = panel_write(p, &large, (struct point){ box.x0 + 5, y }, LEFT, s, (size_t)snprintf(s, sizeof(s), "%lld.", hundredths / 100));
	panel_write(p, &small, (struct point){ at.x1, y + 2 }, LEFT, s, (size_t)snprintf(s, sizeof(s), "%02lld", hundredths % 100));
}

void edit_wave_show(struct panel *p, struct rect r, const struct edit_wave *w)
{
	const struct color white = panel_color(p, THEME_WHITE);
	const float play = along(r, w, w->play);

	panel_cut(p, &r);
	for (size_t i = 0; i < w->silent_count; i++) {
		const float x0 = fmaxf(along(r, w, w->silent[i].from), r.x0), x1 = fminf(along(r, w, w->silent[i].to), r.x1);

		if (x1 > x0)
			upright(p, x0, x1, r.y0 + RULER, r.y1, color_fade(color_rgb(0x707070), 0.8f));
	}
	draw_cues(p, r, w);
	draw_chosen(p, r, w);
	upright(p, play - 1.5f, play + 1.5f, r.y0, r.y1, BLACK);
	upright(p, play - 0.5f, play + 0.5f, r.y0, r.y1, white);
	draw_bpm(p, r, w->bpm);
	if (w->drops) {
		const float x = roundf(along(r, w, w->drop) - 0.5f) + 0.5f;

		upright(p, x - 1, x + 1, r.y0, r.y1, white);
	}
	panel_cut(p, NULL);
	panel_react(p, EDIT_WAVE_RULER, (struct rect){ r.x0, r.y0, r.x1, r.y0 + RULER }, REACT_DRAG);
	panel_react(p, EDIT_WAVE, (struct rect){ r.x0, r.y0 + RULER, r.x1, r.y1 }, REACT_CLICK | REACT_DRAG);
}

//
// The zoom
//

void edit_zoom_show(struct panel *p, struct rect r, const struct edit_zoom *z)
{
	struct player_view v = { .p = p, .r = r, .tips = z->look.tips };
	const float x = r.x0 + (z->open ? 90 : 0);
	const struct rect fold = { x, r.y0, x + 26, r.y0 + 30 };
	const struct point m = player_middle(fold);
	const enum edit_picture sign = z->open ? EDIT_ARROW_DOWN : EDIT_ARROW_UP;
	struct panel_use a;
	struct color c;

	panel_rect(p, z->open ? r : fold, (struct color){ 0, 0, 0, 153 });
	if (z->open) {
		const struct rect reset = { r.x0 + 35, r.y0 + 11, r.x0 + 54, r.y0 + 19 };

		edit_sign(&v, &z->look, EDIT_ZOOM_CLOSER, (struct rect){ r.x0 + 10, r.y0 + 7.5f, r.x0 + 25, r.y0 + 22.5f }, EDIT_ZOOM_IN, z->closer, COLOR_NONE, "Zoom In");
		a = player_react(&v, EDIT_ZOOM_RESET, fx_inside(reset, -4, -4));
		c = color_mix(color_mix(color_rgb(0x969696), color_rgb(0xafafaf), a.hover), color_rgb(0x7d7d7d), a.press);
		player_write(&v, player_middle(reset), PANEL_FONT_BOLD, letters(10), c, "RST", 3);
		player_tip(&v, EDIT_ZOOM_RESET, "Reset Zoom");
		edit_sign(&v, &z->look, EDIT_ZOOM_FARTHER, (struct rect){ r.x0 + 64, r.y0 + 7.5f, r.x0 + 79, r.y0 + 22.5f }, EDIT_ZOOM_OUT, z->farther, COLOR_NONE, "Zoom Out");
	}
	a = player_react(&v, EDIT_ZOOM_FOLD, fold);
	c = color_mix(color_rgb(0x646464), color_rgb(0xafafaf), a.hover);
	if (z->look.pictures[sign] != PANEL_COLORS) {
		panel_picture(p, z->look.pictures[sign], player_around(m, 10, 6), c);
	} else {
		const struct paint paint = panel_paint(p);
		const float tip = z->open ? 3 : -3;

		paint_line(&paint, (struct point[]){ { m.x - 5, m.y - tip }, { m.x, m.y + tip }, { m.x + 5, m.y - tip } }, 3, 1.5f, c);
	}
}
