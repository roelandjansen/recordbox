// The whole track in small. See overview.h.

#include "overview.h"

#include <math.h>

#define FONT(height) ((height) / 1.1172f)	// for a height with that of its longest letters
#define MOST_NAMES 100				// each takes a part of the panel

enum { PLACE = 1 };

static const struct point CENTER = { 0.5f, 0.5f };

// Where the waveform is.
struct wave {
	struct panel *p;
	const struct overview *o;
	float x0;
	float width;
	float base;
	float height;
};

static double length_of(const struct overview *o)
{
	return fmax(o->length, 0.001);
}

static float across(const struct wave *w, double time)
{
	return w->x0 + (float)(time / length_of(w->o)) * w->width;
}

// Not moved to whole pixels, as next to each other they are one area.
static void column(struct paint *paint, float x, float y0, float y1, struct color c)
{
	if (c.a > 0 && y1 > y0)
		paint_gradient(paint, (struct rect){ x, y0, x + 1, y1 }, c, c);
}

static void draw_wave(const struct wave *w)
{
	const struct overview *o = w->o;
	const float progress = (float)(o->at / length_of(o));
	const float done = w->x0 + w->width * fminf(fmaxf(progress, 0), 1);

	if (o->picture != PANEL_COLORS) {
		// It is 25 high, and the last row is under the base line.
		const struct rect r = { w->x0, w->base - w->height, w->x0 + w->width, w->base + w->height / 24 };
		const struct rect parts[] = { { r.x0, r.y0, done, r.y1 }, { done, r.y0, r.x1, r.y1 } };
		const struct color white = color_white(255);

		for (int i = 0; i < 2; i++)
			if (parts[i].x1 > parts[i].x0) {
				panel_cut(w->p, &parts[i]);
				panel_photo(w->p, o->picture, r, i == 0 ? color_dim(white, 0.45f) : white);
			}
		panel_cut(w->p, NULL);
	} else if (o->column_count) {
		struct paint paint = panel_paint(w->p);

		for (size_t i = 0; i < o->column_count; i++) {
			const struct overview_column *c = &o->columns[i];
			const bool played = (float)i / (float)o->column_count < progress;

			for (int k = 0; k < 3; k++)
				column(&paint, w->x0 + (float)i, w->base - c->heights[k], w->base, played ? color_dim(c->colors[k], 0.45f) : c->colors[k]);
		}
	}
}

static void draw_waiting(struct panel *p, struct point at)
{
	static const char s[] = "Analyzing…";

	panel_write(p, &(struct panel_text){ PANEL_FONT, 11, panel_color(p, THEME_DIM) }, at, CENTER, s, sizeof(s) - 1);
}

static void draw_separated(const struct wave *w, float y0, float y1)
{
	for (size_t i = 0; i < w->o->separated_count; i++) {
		const struct point part = w->o->separated[i];

		panel_rect(w->p, (struct rect){ w->x0 + w->width * part.x, y0, w->x0 + w->width * part.y, y1 }, color_rgb(0x077de1));
	}
}

// Brighter where they are stronger.
static void draw_vocals(const struct wave *w, float y0, float y1)
{
	const struct overview *o = w->o;
	const size_t count = (size_t)fmaxf(w->width, 1);
	struct paint paint;

	if (!o->vocal_count || !(o->vocal_step > 0))
		return;
	paint = panel_paint(w->p);
	for (size_t i = 0; i < count; i++) {
		size_t from = (size_t)((double)i / (double)count * length_of(o) / o->vocal_step);
		size_t to = (size_t)((double)(i + 1) / (double)count * length_of(o) / o->vocal_step);
		uint8_t most = 0;

		if (to <= from)
			to = from + 1;
		for (; from < to && from < o->vocal_count; from++)
			if (o->vocals[from] > most)
				most = o->vocals[from];
		if (most)
			column(&paint, w->x0 + (float)i, y0, y1, color_dim(color_rgb(0x4fc3d9), 0.35f + 0.65f * (most < 4 ? most : 4) / 4));
	}
}

static struct rect phrase_area(const struct wave *w, const struct overview_phrase *phrase, float y0, float y1)
{
	const float x0 = across(w, phrase->start);

	return (struct rect){ x0 + 0.5f, y0, fmaxf(across(w, phrase->end) - 0.5f, x0 + 1), y1 };
}

static void draw_phrases(const struct wave *w, float y0, float y1)
{
	for (size_t i = 0; i < w->o->phrase_count; i++)
		panel_rect(w->p, phrase_area(w, &w->o->phrases[i], y0, y1), w->o->phrases[i].color);
}

static void draw_names(const struct wave *w, float y0, float y1)
{
	const struct panel_text style = { PANEL_FONT, FONT(11), color_rgb(0) };
	int names = 0;

	for (size_t i = 0; i < w->o->phrase_count && names < MOST_NAMES; i++) {
		const struct overview_phrase *phrase = &w->o->phrases[i];
		const struct rect r = phrase_area(w, phrase, y0, y1);

		if (r.x1 - r.x0 <= 14)
			continue;
		panel_cut(w->p, &r);
		panel_write(w->p, &style, (struct point){ r.x0 + 3, (r.y0 + r.y1) / 2 }, (struct point){ 0, 0.5f }, phrase->name, phrase->name_length);
		names++;
	}
	panel_cut(w->p, NULL);
}

// A white mark for each.
static void draw_minutes(const struct wave *w, float y)
{
	const double minute = 60 / length_of(w->o) * w->width;

	for (double k = 1; k * minute < w->width + 0.5; k++) {
		const float x = roundf(w->x0 + (float)(k * minute) - 0.5f);

		panel_rect(w->p, (struct rect){ x, y, x + 1, y + 2 }, panel_color(w->p, THEME_WHITE));
	}
}

static void draw_loops(const struct wave *w, float top)
{
	const struct color fill = color_dim(panel_color(w->p, THEME_LOOP), 0.25f);

	for (size_t i = 0; i < w->o->cue_count; i++) {
		const struct overview_cue *cue = &w->o->cues[i];
		const float x = across(w, cue->start);

		if (cue->end > cue->start)
			panel_rect(w->p, (struct rect){ x, top, fmaxf(across(w, cue->end), x + 1), w->base }, fill);
	}
}

// What differs between the two views.
struct marks {
	float triangle;			// of a memory cue
	struct rect box;		// of the letter of a hot cue, from its line and the top
	float letter_x;			// from the middle of that
	struct panel_text letter;
};

static void draw_cues(const struct wave *w, float top, const struct marks *m)
{
	for (size_t i = 0; i < w->o->cue_count; i++) {
		const struct overview_cue *cue = &w->o->cues[i];
		const float x = across(w, cue->start);
		const float y = w->base + 0.5f;
		struct paint paint = panel_paint(w->p);

		if (cue->letter) {
			const struct rect box = { x + m->box.x0, top + m->box.y0, x + m->box.x1, top + m->box.y1 };
			const struct point middle = { (box.x0 + box.x1) / 2 + m->letter_x, (box.y0 + box.y1) / 2 };

			paint_straight(&paint, (struct point){ x, top }, (struct point){ x, w->base }, 1, cue->color);
			panel_rect(w->p, box, cue->color);
			panel_write(w->p, &m->letter, middle, CENTER, &cue->letter, 1);
		} else {
			const float s = m->triangle;
			const struct point corners[] = { { x, y }, { x + s, y + s * 1.2f }, { x - s, y + s * 1.2f } };

			paint_polygon(&paint, corners, 3, cue->color);
		}
	}
}

static void draw_line(const struct wave *w, float y0, float y1, struct color c)
{
	const float x = across(w, w->o->at);

	panel_rect(w->p, (struct rect){ x - 0.5f, y0, x + 0.5f, y1 }, c);
}

// The place that CUE goes to: a triangle that points at it.
static void draw_place(const struct wave *w, float y, float half, float height)
{
	const float x = across(w, w->o->cue);
	const struct point corners[] = { { x, y }, { x + half, y + height }, { x - half, y + height } };
	const struct paint paint = panel_paint(w->p);

	paint_polygon(&paint, corners, 3, panel_color(w->p, THEME_CUE_MARK));
}

static float use(const struct wave *w, struct rect area)
{
	const struct panel_use used = panel_react(w->p, PLACE, area, REACT_CLICK | REACT_DRAG);

	if (!(used.clicked || used.dragged) || !used.has_at || w->width <= 0)
		return -1;
	return fminf(fmaxf((used.at.x - w->x0) / w->width, 0), 1);
}

float overview_show(struct panel *p, struct rect r, const struct overview *o)
{
	const float base = r.y0 + 30;
	const float height = 29 * 24.0f / 25;
	const struct wave w = { p, o, r.x0, r.x1 - r.x0, base, height };
	const struct wave picture = { p, o, r.x0 - 0.5f, w.width + 0.5f, r.y0 + 2 + height, height };
	const struct marks marks = { 5, { -5.5f, 0, 6.5f, 11 }, -0.25f, { PANEL_FONT, 10, color_rgb(0) } };

	draw_wave(&picture);
	if (o->waiting)
		draw_waiting(p, (struct point){ (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2 });
	draw_separated(&w, base + 1.5f, base + 2.5f);
	draw_vocals(&w, r.y0 + 1, r.y0 + 3.5f);
	draw_phrases(&w, base + 12.5f, base + 15.5f);
	if (o->loaded) {
		static const uint32_t grays[] = { 0x6b6b6b, 0x515151, 0x020202 };

		for (int i = 0; i < 3; i++) {
			const float in = 0.5f * (float)i;

			panel_rect(p, (struct rect){ r.x0 - 1 + in, base + 3 + in, r.x1 - in, base + 6 - in }, theme_gray(grays[i], p->light));
		}
		draw_minutes(&w, base + 8);
		draw_loops(&w, r.y0);
		draw_cues(&w, r.y0, &marks);
		draw_line(&w, r.y0 + 11, base + 12, panel_color(p, THEME_WHITE));
		draw_place(&w, base - 0.5f, 0.63f * 9.5f, 9.5f);
	}
	return use(&w, (struct rect){ r.x0, r.y0 - 4, r.x1, r.y1 + 4 });
}

float overview_deck_show(struct panel *p, struct rect r, const struct overview_rows *rows, const struct overview *o)
{
	// 2 of the gray around it stay at both sides.
	const struct wave w = { p, o, r.x0 + 2, r.x1 - r.x0 - 4, r.y0 + rows->base, rows->height };
	const float top = w.base - w.height - 3;
	const float y = r.y1 - rows->phrases - 5;
	const struct marks marks = { 4, { -5, 0, 5, 9 }, 0, { PANEL_FONT_BOLD, FONT(10), color_rgb(0) } };

	panel_rect(p, r, panel_color(p, THEME_BG));
	draw_wave(&w);
	if (o->waiting)
		draw_waiting(p, (struct point){ (r.x0 + r.x1) / 2, w.base - w.height / 2 });
	draw_separated(&w, w.base + 3, w.base + 5);
	draw_vocals(&w, r.y0 + 2, r.y0 + 5);
	if (rows->phrases > 0)
		draw_phrases(&w, y, y + rows->phrases);
	if (rows->phrases > 10)
		draw_names(&w, y, y + rows->phrases);
	if (o->loaded) {
		draw_minutes(&w, w.base + 4);
		draw_loops(&w, top);
		draw_cues(&w, top, &marks);
		draw_line(&w, top, w.base, theme_gray(0xc8c8c8, p->light));
		panel_cut(p, &r);
		draw_place(&w, w.base - 5, 5.35f, 8.5f);
		panel_cut(p, NULL);
	}
	return use(&w, (struct rect){ w.x0, top, w.x0 + w.width, w.base + 6 });
}
