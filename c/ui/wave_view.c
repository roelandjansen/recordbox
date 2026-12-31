#include "wave_view.h"

#include <math.h>
#include <string.h>

// More of them are not in one picture; see PANEL_PARTS.
#define NAMES 32
#define LETTERS 40

#define BEAT_GRAY 0x7c7c7c
#define LETTER 11			// width and height of the box of one

// Places across the time. Those named `_o` are from the outer edge, where the marks of the beats are, to the inside; those
// named `_b` are from the other edge, the base of half a waveform, also to the inside.
struct shape {
	bool half;
	bool flip;
	bool upright;
	float cut_o;			// what shows around the waveform
	float cut_b;
	float touch_o;			// the control
	float touch_b;
	float line_o;			// lines of beats
	float line_b;
	float count_o;
	float letter_o;			// the middle of its box
	float letters_o0;		// where the mouse takes hold of one
	float letters_o1;
	float memory_b0;		// the tip of its triangle
	float memory_b1;
	float cue_b0;
	float cue_b1;
	float cue_half;
	float play_o;
	float play_b;
	float phrase_b0;
	float phrase_b1;
	float name_b0;
	float near;			// the mouse shows the name of a phrase so far around
};

#define WHOLE { .cut_o = -20, .cut_b = -6, .touch_o = -19, .line_o = 5, .line_b = 5, .count_o = -10.2f, .letter_o = -5, \
	.letters_o0 = -13, .memory_b0 = 9, .memory_b1 = 1.8f, .cue_b0 = 7, .cue_b1 = -4.5f, .cue_half = 7.245f, .play_o = -18, .play_b = -4, \
	.phrase_b0 = -2, .phrase_b1 = -5, .name_b0 = 16, .near = 8 }
#define HALF(down) { .half = true, .flip = down, .cut_o = -27, .cut_b = -0.5f, .touch_o = -27, .line_o = 4, .count_o = 6.5f, .letter_o = -6, \
	.letters_o0 = -13, .memory_b0 = 7.2f, .cue_b0 = 10, .cue_half = 6.3f, .play_o = -2, .phrase_b0 = 3, .name_b0 = 14.5f, .near = 8 }

static const struct shape SHAPES[] = {
	[WAVE_WHOLE] = WHOLE,
	[WAVE_GRID] = WHOLE,
	[WAVE_UP] = HALF(false),
	[WAVE_DOWN] = HALF(true),
	[WAVE_UPRIGHT] = { .upright = true, .cut_o = -1, .cut_b = -2.5f, .touch_o = -1, .touch_b = -2.5f, .line_o = 5, .line_b = 5, .letter_o = 5.5f,
		.letters_o1 = 12, .memory_b0 = 7.2f, .cue_b0 = 8.5f, .cue_half = 5.35f, .play_o = -1, .play_b = -1, .phrase_b0 = 3, .name_b0 = 4 },
};

struct wave {
	struct panel *p;
	const struct wave_view *v;
	const struct shape *s;
	struct rect r;			// from marks to marks
	float a0;			// along the time
	float a1;
	float middle;
};

static struct wave wave_of(struct panel *p, struct rect r, const struct wave_view *v)
{
	const struct shape *s = &SHAPES[v->form];

	if (s->upright)
		return (struct wave){ p, v, s, { r.x0 + 1, r.y0, r.x1 - 2.5f, r.y1 }, r.y0, r.y1, v->middle };
	return (struct wave){ p, v, s, r, r.x0, r.x1, v->middle };
}

static float outer(const struct wave *w, float in)
{
	return w->s->upright ? w->r.x0 + in : w->s->flip ? w->r.y1 - in : w->r.y0 + in;
}

static float base(const struct wave *w, float in)
{
	return w->s->upright ? w->r.x1 - in : w->s->flip ? w->r.y0 + in : w->r.y1 - in;
}

static float along(const struct wave *w, double time)
{
	return w->middle + (float)((time - w->v->position) * w->v->scale);
}

static double time_at(const struct wave *w, float a)
{
	return w->v->position + (double)(a - w->middle) / w->v->scale;
}

static struct point spot(const struct wave *w, float a, float b)
{
	return w->s->upright ? (struct point){ b, a } : (struct point){ a, b };
}

// `b0` and `b1` in any order.
static struct rect area(const struct wave *w, float a0, float a1, float b0, float b1)
{
	const float low = fminf(b0, b1), high = fmaxf(b0, b1);

	return w->s->upright ? (struct rect){ low, a0, high, a1 } : (struct rect){ a0, low, a1, high };
}

static struct rect whole(const struct wave *w, float o, float b)
{
	return area(w, w->a0, w->a1, outer(w, o), base(w, b));
}

static void triangle(const struct wave *w, float a, float half, float tip, float foot, struct color c)
{
	const struct point points[] = { spot(w, a, tip), spot(w, a + half, foot), spot(w, a - half, foot) };
	struct paint paint = panel_paint(w->p);

	paint_polygon(&paint, points, 3, c);
}

static void line(const struct wave *w, float a, float b0, float b1, float width, struct color c)
{
	struct paint paint = panel_paint(w->p);

	paint_straight(&paint, spot(w, a, b0), spot(w, a, b1), width, c);
}

//
// Under the waveform
//

static void draw_loop(const struct wave *w)
{
	const struct color orange = theme_color(THEME_LOOP, false);
	const struct wave_view *v = w->v;
	const bool in = v->edge == WAVE_LOOP_IN;
	const struct panel_text style = { PANEL_FONT_BOLD, 8.5f, color_rgb(0) };
	const struct fx_text name = fx_word(in ? "IN" : "OUT");
	const float a = along(w, in ? v->loop_in : v->loop_out);
	const float length = w->s->upright ? 13 : 26, width = w->s->upright ? 26 : 13;
	struct rect tag;

	if (!(v->loop_out > v->loop_in))
		return;
	panel_rect(w->p, area(w, along(w, v->loop_in), along(w, v->loop_out), outer(w, 0), base(w, 0)), color_dim(orange, 0.22f));
	if (v->edge == WAVE_NO_EDGE)
		return;
	line(w, a, outer(w, 0), base(w, 0), 2, orange);
	tag = area(w, in ? a : a - length, in ? a + length : a, base(w, 0), base(w, width));
	panel_rect(w->p, tag, orange);
	panel_write(w->p, &style, player_middle(tag), (struct point){ 0.5f, 0.5f }, name.text, name.length);
}

static void draw_saved_loops(const struct wave *w)
{
	const struct color c = color_dim(theme_color(THEME_LOOP, false), 0.6f);

	for (size_t i = 0; i < w->v->cue_count; i++) {
		const struct overview_cue *cue = &w->v->cues[i];

		if (cue->end > cue->start)
			panel_rect(w->p, area(w, along(w, cue->start), along(w, cue->end), base(w, 6), base(w, 0)), c);
	}
}

// In the middle of a whole point, so that its line is one point wide.
static float beat_place(const struct wave *w, double time)
{
	const struct wave_view *v = w->v;

	if (v->steps)
		return (float)floor(v->zero + trunc(time * 1000) * v->scale / 1000) + 0.5f;
	return roundf(w->middle - 0.5f + (float)((time - v->position) * v->scale)) + 0.5f;
}

static void draw_beats(const struct wave *w)
{
	if (w->v->form == WAVE_GRID)
		return;
	for (size_t i = 0; i < w->v->beat_count; i++)
		// (That of a bar gets a white one over the waveform.)
		if (!w->s->half || !w->v->beats[i].bar)
			line(w, beat_place(w, w->v->beats[i].time), outer(w, w->s->line_o), base(w, w->s->line_b), 1, color_rgb(0x4c4c4c));
}

void wave_view_back_show(struct panel *p, struct rect r, const struct wave_view *v)
{
	const struct wave w = wave_of(p, r, v);
	const struct rect cut = whole(&w, w.s->cut_o, w.s->cut_b);

	panel_cut(p, &cut);
	draw_loop(&w);
	draw_saved_loops(&w);
	draw_beats(&w);
	panel_cut(p, NULL);
}

//
// Over it
//

static void draw_waiting(const struct wave *w)
{
	const bool upright = w->s->upright;
	const struct panel_text style = { PANEL_FONT, upright ? 11 : 12, color_rgb(0x969696) };
	const struct fx_text s = fx_word(w->v->state == WAVE_LOADS ? "Loading…" : "Analyzing…");
	struct point at = player_middle(w->r);

	if (w->v->state != WAVE_LOADS && w->v->state != WAVE_ANALYZES)
		return;
	if (upright)
		at.y += 20;
	else
		at.x += 60;
	panel_write(w->p, &style, at, (struct point){ upright ? 0.5f : 0, 0.5f }, s.text, s.length);
}

// Brighter where they are stronger.
static void draw_vocals(const struct wave *w)
{
	const struct wave_view *v = w->v;
	struct paint paint = panel_paint(w->p);

	if (!v->vocal_count || !(v->vocal_step > 0))
		return;
	for (float a = w->a0; a < w->a1; a++) {
		const double time = time_at(w, a);
		size_t from, to;
		uint8_t most = 0;
		struct color c;

		if (!(time >= 0 && time <= v->length))
			continue;
		from = (size_t)(time / v->vocal_step);
		to = (size_t)(time_at(w, a + 1) / v->vocal_step);
		if (to <= from)
			to = from + 1;
		for (; from < to && from < v->vocal_count; from++)
			if (v->vocals[from] > most)
				most = v->vocals[from];
		if (!most)
			continue;
		c = color_dim(color_rgb(0x4fc3d9), 0.35f + 0.65f * (most < 4 ? most : 4) / 4);
		paint_gradient(&paint, area(w, a, a + 1, outer(w, 5), outer(w, 7)), c, c);
	}
}

static void draw_name(const struct wave *w, float a, const struct overview_phrase *phrase)
{
	const struct panel_text style = { PANEL_FONT, 8.5f, color_rgb(0) };
	const float in = w->s->name_b0;
	struct paint paint = panel_paint(w->p);
	float wide = (float)phrase->name_length * 5.2f + 7;
	struct rect tag;

	if (w->s->upright) {
		wide = fminf(wide, w->r.x1 - w->r.x0 - 8);
		tag = area(w, a + 1, a + 12, base(w, in + wide), base(w, in));
	} else {
		tag = area(w, a + 1, a + 1 + wide, base(w, in), base(w, in - 11));
	}
	paint_rect(&paint, tag, 1, phrase->color);
	if (panel_width(w->p, &style, phrase->name, phrase->name_length) > wide)
		panel_write_in(w->p, &style, tag, phrase->name, phrase->name_length);
	else
		panel_write(w->p, &style, player_middle(tag), (struct point){ 0.5f, 0.5f }, phrase->name, phrase->name_length);
}

static void draw_phrases(const struct wave *w)
{
	const float near = w->s->near;
	int names = 0;

	for (size_t i = 0; i < w->v->phrase_count; i++) {
		const struct overview_phrase *phrase = &w->v->phrases[i];
		const float a0 = along(w, phrase->start), a1 = along(w, phrase->end);
		struct rect at;

		if (a1 < w->a0 || a0 > w->a1)
			continue;
		panel_rect(w->p, area(w, fmaxf(a0, w->a0) + 0.5f, fmaxf(fminf(a1, w->a1) - 0.5f, a0 + 1), base(w, w->s->phrase_b0), base(w, w->s->phrase_b1)), phrase->color);
		at = area(w, fmaxf(a0, w->a0 - near), fminf(a1, w->a1 + near), outer(w, w->s->upright ? w->s->touch_o : -near), base(w, w->s->upright ? w->s->touch_b : -near));
		// (Too far out, nothing of its name shows.)
		if (a0 >= w->a0 - 60 && names < NAMES && (w->v->names || panel_mouse_in(w->p, at))) {
			draw_name(w, a0, phrase);
			names++;
		}
	}
}

// At an edge, pointing into the waveform. `in`: 1 at the top or the left, -1 at the other side.
static void draw_mark(const struct wave *w, float a, float edge, float in, bool bar)
{
	const struct color c = bar ? theme_color(THEME_BAR_RED, false) : color_rgb(BEAT_GRAY);

	triangle(w, a, bar ? 2.5f : 1.5f, edge + in * (bar ? 4 : 3), edge, c);
	if (!bar)
		panel_rect(w->p, area(w, a - 0.5f, a + 0.5f, edge, edge + in * 4), c);
}

static void draw_grid(const struct wave *w)
{
	const bool grid = w->v->form == WAVE_GRID, half = w->s->half;
	const float in = w->s->flip ? -1 : 1;

	for (size_t i = 0; i < w->v->beat_count; i++) {
		const bool bar = w->v->beats[i].bar;
		const float a = beat_place(w, w->v->beats[i].time);

		if (grid) {
			const float b0 = outer(w, 4), b1 = base(w, 5);

			panel_rect(w->p, area(w, a - 1, a + 1, b0, b1), color_rgb(bar ? 0x450f0b : 0x04263a));
			panel_rect(w->p, area(w, a - 0.5f, a + 0.5f, b0, b1), color_rgb(bar ? 0xd43024 : 0x52b1e1));
		}
		draw_mark(w, a, outer(w, grid ? -1 : 0), in, bar);
		if (!half)
			draw_mark(w, a, base(w, 0), -1, bar);
		if (!grid && bar && (w->v->state >= WAVE_COMES || w->v->form == WAVE_WHOLE)) {
			const float b0 = outer(w, w->s->line_o), b1 = base(w, w->s->line_b);

			// With a black one after it, it also shows on the brightest part.
			panel_rect(w->p, area(w, a - 0.5f, a + 0.5f, b0, b1), color_rgb(0xffffff));
			panel_rect(w->p, area(w, a + 0.5f, a + 1.5f, b0, b1), color_rgb(0));
		}
	}
}

static void draw_count(const struct wave *w)
{
	const struct panel_text style = { PANEL_FONT_BOLD, 14, theme_color(THEME_BEAT_BLUE, false) };

	if (w->v->count.length)
		panel_write(w->p, &style, (struct point){ w->middle - 2, outer(w, w->s->count_o) }, (struct point){ 1, 0.5f }, w->v->count.text, w->v->count.length);
}

static void draw_cues(const struct wave *w)
{
	const struct panel_text style = { PANEL_FONT, 10, color_rgb(0) };
	int letters = 0;

	for (size_t i = 0; i < w->v->cue_count; i++) {
		const struct overview_cue *cue = &w->v->cues[i];
		const float a = along(w, cue->start), half = LETTER / 2.0f;

		if (a < w->a0 - 20 || a > w->a1 + 20)
			continue;
		if (cue->letter) {
			const float o = w->s->letter_o;
			const struct rect box = area(w, a - half, a + half, outer(w, o - half), outer(w, o + half));

			line(w, a, outer(w, 0), base(w, 0), 1, cue->color);
			panel_rect(w->p, box, cue->color);
			if (letters++ < LETTERS)
				panel_write(w->p, &style, player_middle(box), (struct point){ 0.5f, 0.5f }, &cue->letter, 1);
		} else {
			triangle(w, a, 6, base(w, w->s->memory_b0), base(w, w->s->memory_b1), cue->color);
		}
	}
}

static void draw_place(const struct wave *w)
{
	const struct shape *s = w->s;
	const float b0 = outer(w, s->play_o), b1 = base(w, s->play_b);

	triangle(w, along(w, w->v->cue), s->cue_half, base(w, s->cue_b0), base(w, s->cue_b1), theme_color(THEME_CUE_MARK, false));
	panel_rect(w->p, area(w, w->middle - 1.5f, w->middle + 1.5f, b0, b1), (struct color){ 0, 0, 0, 128 });
	panel_rect(w->p, area(w, w->middle - 0.5f, w->middle + 0.5f, b0, b1), color_rgb(0xe0e0e0));
}

void wave_view_show(struct panel *p, struct rect r, const struct wave_view *v)
{
	const struct wave w = wave_of(p, r, v);
	const struct rect cut = whole(&w, w.s->cut_o, w.s->cut_b);

	panel_cut(p, &cut);
	draw_waiting(&w);
	draw_vocals(&w);
	draw_phrases(&w);
	draw_grid(&w);
	if (v->state != WAVE_EMPTY)
		draw_count(&w);
	draw_cues(&w);
	if (v->state != WAVE_EMPTY)
		draw_place(&w);
	panel_cut(p, NULL);
	panel_react(p, WAVE_CONTROL, whole(&w, w.s->touch_o, w.s->touch_b), REACT_CLICK | REACT_DRAG);
}

// The nearest one, by the box of its letter or by its triangle.
uint32_t wave_view_cue_at(struct rect r, const struct wave_view *v, struct point at)
{
	const struct wave w = wave_of(NULL, r, v);
	const struct shape *s = w.s;
	const float a = s->upright ? at.y : at.x, b = s->upright ? at.x : at.y;
	// How far it is from the outer edge and from the other one.
	const float o = s->flip ? w.r.y1 - b : b - outer(&w, 0), i = s->flip ? b - w.r.y0 : base(&w, 0) - b;
	const bool letters = o >= s->letters_o0 && o <= s->letters_o1;
	const bool triangles = s->upright ? i >= -1 && i <= 9 : i >= 0 && i <= 18;
	uint32_t best = UINT32_MAX;
	float least = 0;

	for (size_t n = 0; n < v->cue_count; n++) {
		const bool letter = v->cues[n].letter;
		const float off = fabsf(a - along(&w, v->cues[n].start));

		if (!(letter ? letters && off <= 6 : triangles && off <= 7) || (best != UINT32_MAX && off >= least))
			continue;
		best = (uint32_t)n;
		least = off;
	}
	return best;
}
