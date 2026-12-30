#include "wave_marks.h"

#include <math.h>

#define FONT(height) ((height) / 1.1172f)	// for a height with that of its longest letters
#define OVER 8.0f				// so that what goes on beyond the waveform has no soft edge there

static struct color shade(uint32_t rgb, float alpha)
{
	return color_fade(color_rgb(rgb), alpha / 255);
}

//
// Places
//

static float along(const struct rect *r, const struct wave_marks *m, double time)
{
	const float middle = m->down ? (r->y0 + r->y1) / 2 : (r->x0 + r->x1) / 2;

	return middle + (float)((time - m->position) * m->scale);
}

static bool there(const struct wave_span *s)
{
	return s->to > s->from;
}

// All of the waveform between two places, and up to `over` beyond its ends. False: nothing of it shows.
static bool between(const struct rect *r, bool down, float from, float to, float over, struct rect *part)
{
	const float begin = down ? r->y0 : r->x0;
	const float end = down ? r->y1 : r->x1;
	const float first = fmaxf(from, begin - over);
	const float last = fminf(to, end + over);

	*part = down ? (struct rect){ r->x0, first, r->x1, last } : (struct rect){ first, r->y0, last, r->y1 };
	return last > first && first < end && last > begin;
}

static bool span(const struct rect *r, const struct wave_marks *m, const struct wave_span *s, float over, struct rect *part)
{
	return there(s) && between(r, m->down, along(r, m, s->from), along(r, m, s->to), over, part);
}

static void line(struct panel *p, const struct rect *r, bool down, float at, float width, struct color c)
{
	const struct paint paint = panel_paint(p);
	const float begin = down ? r->y0 : r->x0;
	const float end = down ? r->y1 : r->x1;

	if (at + width <= begin || at - width >= end)
		return;
	if (down)
		paint_straight(&paint, (struct point){ r->x0, at }, (struct point){ r->x1, at }, width, c);
	else
		paint_straight(&paint, (struct point){ at, r->y0 }, (struct point){ at, r->y1 }, width, c);
}

//
// Parts
//

static void slicer(struct panel *p, const struct rect *r, const struct wave_marks *m)
{
	const struct panel_text style = { PANEL_FONT, 9, shade(0xffffff, 200) };
	const struct color edge = shade(0xffffff, 120);
	struct rect part;

	for (uint32_t i = 0; i < WAVE_SLICES; i++) {
		const float from = along(r, m, m->slices[i]);
		const char number = (char)('1' + i);
		// The letters of the hot cues are at the left if the time runs down.
		const struct point at = m->down ? (struct point){ r->x0 + 14, from + 2 } : (struct point){ from + 4, r->y0 + 3 };

		if (!between(r, m->down, from, along(r, m, m->slices[i + 1]), OVER, &part))
			continue;
		if (m->slice == i + 1)
			panel_rect(p, part, shade(0x1473eb, m->again ? 90 : 50));
		else
			panel_rect(p, part, shade(0xffffff, i % 2 ? 8 : 16));
		line(p, r, m->down, from, 1, edge);
		panel_write(p, &style, at, (struct point){ 0, 0 }, &number, 1);
	}
	line(p, r, m->down, along(r, m, m->slices[WAVE_SLICES]), 1, edge);
	if (m->behind >= 0)
		line(p, r, m->down, along(r, m, m->behind), 1.5f, color_rgb(0xffd80a));
}

static void censor(struct panel *p, const struct rect *r, const struct wave_marks *m)
{
	const struct color c = m->censors ? shade(0x93850e, 110) : shade(0x969696, 70);
	struct rect part;

	for (size_t i = 0; i < m->censored_count; i++) {
		const float from = along(r, m, m->censored[i].from);

		if (between(r, m->down, from, fmaxf(along(r, m, m->censored[i].to), from + 1), OVER, &part))
			panel_rect(p, part, c);
	}
	if (m->censor_from >= 0)
		line(p, r, m->down, along(r, m, m->censor_from), 1.5f, color_rgb(0x93850e));
}

// The line through it goes up for a deck that comes in.
static void fade(struct panel *p, const struct rect *r, const struct wave_marks *m, const struct wave_span *s, bool in)
{
	const struct color blue = panel_color(p, THEME_BLUE);
	const float from = along(r, m, s->from);
	const float to = along(r, m, s->to);
	const struct paint paint = panel_paint(p);
	struct rect part;

	if (!span(r, m, s, OVER, &part))
		return;
	panel_rect(p, part, color_dim(blue, 0.18f));
	if (m->down)
		paint_straight(&paint, (struct point){ in ? r->x0 + 2 : r->x1 - 2, from }, (struct point){ in ? r->x1 - 2 : r->x0 + 2, to }, 1, blue);
	else
		paint_straight(&paint, (struct point){ from, in ? r->y1 - 2 : r->y0 + 2 }, (struct point){ to, in ? r->y0 + 2 : r->y1 - 2 }, 1, blue);
	line(p, r, m->down, from, 1, blue);
	line(p, r, m->down, to, 1, blue);
}

static bool taken(struct panel *p, uint32_t id, struct rect part, struct color c)
{
	panel_rect(p, part, c);
	return panel_react(p, id, part, REACT_DRAG).pressed;
}

uint32_t wave_marks_show(struct panel *p, struct rect r, const struct wave_marks *m)
{
	uint32_t used = WAVE_MARKS_NOTHING;
	struct rect part;

	panel_cut(p, &r);
	if (m->cuts && !there(&m->cut)) {
		if (panel_react(p, WAVE_MARKS_NO_CUT, r, REACT_CLICK).clicked)
			used = WAVE_MARKS_NO_CUT;
	} else if (m->cuts && span(&r, m, &m->cut, 0, &part) && taken(p, WAVE_MARKS_CUT, part, shade(0x1473eb, 50))) {
		used = WAVE_MARKS_CUT;
	}
	fade(p, &r, m, &m->fade_in, true);
	fade(p, &r, m, &m->fade_out, false);
	if (m->slices)
		slicer(p, &r, m);
	censor(p, &r, m);
	if (span(&r, m, &m->drums, 0, &part) && taken(p, WAVE_MARKS_DRUMS, part, shade(0x8214eb, 102)))
		used = WAVE_MARKS_DRUMS;
	panel_cut(p, NULL);
	return used;
}

//
// Dragging
//

struct rect wave_drag_place(struct point mouse, bool drums)
{
	if (drums)
		return (struct rect){ mouse.x + 10, mouse.y + 4, mouse.x + 50, mouse.y + 18 };
	return player_around(mouse, 90, 22);
}

void wave_drag_show(struct panel *p, struct point mouse, bool drums, struct fx_text s)
{
	const struct rect r = wave_drag_place(mouse, drums);
	const struct player_view v = { p, r, false, 0 };

	player_fill(&v, r, 2, shade(drums ? 0x8214eb : 0x1473eb, 160));
	if (s.length)
		player_write(&v, player_middle(r), PANEL_FONT_BOLD, FONT(11), player_color(&v, THEME_WHITE), s.text, s.length);
}
