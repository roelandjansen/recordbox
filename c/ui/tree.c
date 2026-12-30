#include "tree.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#define PI 3.14159265358979f
#define LETTERS 10.5f

struct sign {
	const struct paint *paint;
	struct point at;		// its left top
	struct color color;
	struct color back;
};

static struct point off(const struct sign *s, float x, float y)
{
	return (struct point){ s->at.x + x, s->at.y + y };
}

static void fill(const struct sign *s, float x0, float y0, float x1, float y1)
{
	paint_rect(s->paint, (struct rect){ s->at.x + x0, s->at.y + y0, s->at.x + x1, s->at.y + y1 }, 0, s->color);
}

static void hole(const struct sign *s, float x0, float y0, float x1, float y1)
{
	paint_rect(s->paint, (struct rect){ s->at.x + x0, s->at.y + y0, s->at.x + x1, s->at.y + y1 }, 0, s->back);
}

static void arrow(const struct paint *p, struct point at, bool open, struct color color)
{
	const float a = 3.25f;
	const struct point down[] = { { at.x - 4, at.y - a }, { at.x + 4, at.y - a }, { at.x, at.y + a } };
	const struct point right[] = { { at.x - a, at.y - 4 }, { at.x + a, at.y }, { at.x - a, at.y + 4 } };

	paint_polygon(p, open ? down : right, 3, color);
}

//
// The signs
//

// 11.5 x 13
static void note(const struct sign *s)
{
	paint_ellipse(s->paint, off(s, 3, 10.3f), (struct point){ 3, 2.6f }, s->color);
	fill(s, 5, 0, 6.1f, 10.3f);
	paint_line(s->paint, (struct point[]){ off(s, 5.6f, 0.4f), off(s, 8.2f, 2.6f), off(s, 10.6f, 5.2f), off(s, 8.4f, 8.4f) }, 4, 1.15f, s->color);
}

// 12 x 10
static void folder(const struct sign *s)
{
	fill(s, 0, 2, 12, 10);
	paint_polygon(s->paint, (struct point[]){ off(s, 1.06f, 2.1f), off(s, 2, 0), off(s, 5, 0), off(s, 6.03f, 2.1f) }, 4, s->color);
}

// A sheet with four lines, 10 x 11. `lines`: how many of them are whole; of the others only the dot shows.
static void sheet(const struct sign *s, int lines)
{
	fill(s, 0, 0, 10, 11);
	for (int i = 0; i < 4; i++) {
		const float y = 2 + 2 * (float)i;

		hole(s, 2, y, 3, y + 1);
		if (i < lines)
			hole(s, 4, y, 8, y + 1);
	}
}

// The sheet with a wheel over its corner, 15 x 16.
static void smart(const struct sign *s)
{
	const struct point o = off(s, 9.5f, 10.47f);

	sheet(s, 1);
	paint_circle(s->paint, o, 6.3f, s->back);
	for (int i = 0; i < 4; i++) {
		const float x = sinf((float)i * PI / 4) * 5.5f;
		const float y = -cosf((float)i * PI / 4) * 5.5f;

		paint_straight(s->paint, (struct point){ o.x - x, o.y - y }, (struct point){ o.x + x, o.y + y }, 1.25f, s->color);
	}
	paint_circle(s->paint, o, 3.7f, s->color);
	paint_circle(s->paint, o, 2.05f, s->back);
}

// A USB stick, 8 x 14.
static void device(const struct sign *s)
{
	fill(s, 0, 6, 8, 14);
	fill(s, 1, 0, 7, 5);
	hole(s, 2, 1, 3, 3);
	hole(s, 5, 1, 6, 3);
}

// A frame with two lines and an arrow at its corner, 12 x 13.
static void cue_list(const struct sign *s)
{
	fill(s, 0.86f, 1.36f, 9.43f, 3.07f);
	fill(s, 0.86f, 1.36f, 1.71f, 11.64f);
	fill(s, 8.57f, 1.36f, 9.43f, 5.89f);
	fill(s, 0.86f, 9.93f, 5.3f, 11.64f);
	fill(s, 1.71f, 4.36f, 8.57f, 5.64f);
	fill(s, 1.71f, 6.93f, 3.57f, 8.64f);
	paint_polygon(s->paint, (struct point[]){ off(s, 4.75f, 6.91f), off(s, 11.17f, 6.91f), off(s, 7.96f, 12.48f) }, 3, s->color);
}

// Two sheets, one behind the other, 13 x 11.
static void all_samples(const struct sign *s)
{
	fill(s, 5, 4.5f, 13, 11);
	hole(s, 0, 0, 8.5f, 6);
	fill(s, 0.5f, 0.5f, 8, 5.5f);
	hole(s, 2, 2.5f, 6.5f, 3.5f);
}

// Scissors, 11 x 11.
static void capture(const struct sign *s)
{
	paint_straight(s->paint, off(s, 2, 0.5f), off(s, 8, 8), 1.3f, s->color);
	paint_straight(s->paint, off(s, 9, 0.5f), off(s, 3, 8), 1.3f, s->color);
	paint_disc(s->paint, off(s, 1.9f, 9.1f), 1.9f, COLOR_NONE, 1.2f, s->color);
	paint_disc(s->paint, off(s, 9.1f, 9.1f), 1.9f, COLOR_NONE, 1.2f, s->color);
}

static void sign_show(const struct paint *p, struct point at, enum tree_sign sign, struct color color, struct color back)
{
	static const struct point sizes[] = {
		[TREE_NOTE] = { 11.5f, 13 },
		[TREE_FOLDER_OPEN] = { 12, 10 },
		[TREE_FOLDER_CLOSED] = { 12, 10 },
		[TREE_LIST] = { 10, 11 },
		[TREE_SMART] = { 10, 11 },	// (the sheet)
		[TREE_DEVICE] = { 8, 14 },
		[TREE_CUE_LIST] = { 12, 13 },
		[TREE_ALL_SAMPLES] = { 13, 11 },
		[TREE_CAPTURE] = { 11, 11 },
	};
	const struct sign s = { p, { at.x - sizes[sign].x / 2, at.y - sizes[sign].y / 2 }, color, back };

	switch (sign) {
	case TREE_NONE:
	case TREE_OPEN:
	case TREE_CLOSED:
		break;
	case TREE_NOTE:
		note(&s);
		break;
	case TREE_FOLDER_OPEN:
	case TREE_FOLDER_CLOSED:
		folder(&s);
		break;
	case TREE_LIST:
		sheet(&s, 4);
		break;
	case TREE_SMART:
		smart(&s);
		break;
	case TREE_DEVICE:
		device(&s);
		break;
	case TREE_CUE_LIST:
		cue_list(&s);
		break;
	case TREE_ALL_SAMPLES:
		all_samples(&s);
		break;
	case TREE_CAPTURE:
		capture(&s);
		break;
	}
}

//
// The row
//

// Where a name begins and what it can use, and the right end of the count.
struct lay {
	float name;
	float end;
	float count;
};

static bool arrow_only(enum tree_sign s)
{
	return s == TREE_NONE || s == TREE_OPEN || s == TREE_CLOSED;
}

static bool is_folder(enum tree_sign s)
{
	return s == TREE_FOLDER_OPEN || s == TREE_FOLDER_CLOSED;
}

static struct lay lay_of(struct panel *p, struct rect r, const struct tree_row *t, const struct panel_text *style, const char *count)
{
	const float left = r.x0 + t->indent;
	const float wide = count[0] ? panel_width(p, style, count, strlen(count)) : 0;
	struct lay l = { 0 };

	switch (t->look) {
	case TREE_BRANCH:
		l.name = left + (arrow_only(t->sign) ? 28 : 43);
		l.end = r.x1 - (t->sign == TREE_CUE_LIST ? 114 : 4);
		if (count[0]) {
			// The count goes to the right if the name needs its room.
			const float name = t->name.length ? panel_width(p, style, t->name.text, t->name.length) : 0;
			const float x = fminf(fmaxf(l.name + name + 6, r.x1 - 30.5f - wide), r.x1 - 6 - wide);

			l.end = x - 6;
			l.count = x + wide;
		}
		l.end = fmaxf(l.end, l.name + 20);
		break;
	case TREE_COLLECTION:
		l = (struct lay){ left + 20, r.x1 - (count[0] ? 40 : 4), r.x1 - 10 };
		break;
	case TREE_COLUMN:
		l = (struct lay){ left + 22, r.x1 - (is_folder(t->sign) ? 14 : count[0] ? 34 : 4), r.x1 - 6 };
		break;
	}
	return l;
}

static struct color ground(struct panel *p, struct rect r, const struct tree_row *t)
{
	const struct panel_use a = panel_react(p, TREE_ROW, r, t->drags ? REACT_CLICK | REACT_DRAG : REACT_CLICK);
	const float selected = panel_ease(p, TREE_ROW, PANEL_EASE_SELECT, t->selected);
	const struct color lit = theme_gray(0x262626, p->light);
	const struct color rest = panel_color(p, THEME_BG2);
	struct color back;

	if (t->look == TREE_COLLECTION) {
		back = color_mix(a.hover > 0 ? color_fade(lit, a.hover) : COLOR_NONE, panel_color(p, THEME_ROW_SEL), selected);
		if (back.a)
			panel_rect(p, (struct rect){ r.x0 + 1, r.y0, r.x1 - 1, r.y1 }, back);
		return back;
	}
	back = color_mix(color_mix(rest, lit, a.hover), panel_color(p, THEME_ROW_SEL), selected);
	if (t->selected || memcmp(&back, &rest, sizeof(back)) != 0)
		panel_rect(p, r, back);
	return back;
}

void tree_row_show(struct panel *p, struct rect r, const struct tree_row *t)
{
	const struct color back = ground(p, r, t);
	// The blue of a selected one is the same in both appearances, and so is what is on it.
	const bool light = p->light && !t->selected;
	const struct color white = theme_color(THEME_WHITE, light);
	const struct color dim = theme_color(THEME_DIM, light);
	const struct color sign = t->selected ? white : theme_color(THEME_TREE_ICON, light);
	const float left = r.x0 + t->indent;
	const float y = (r.y0 + r.y1) / 2;
	const bool folder = is_folder(t->sign);
	const bool open = t->sign == TREE_OPEN || t->sign == TREE_FOLDER_OPEN;
	const struct panel_text letters = { PANEL_FONT, LETTERS, white };
	const struct paint paint = panel_paint(p);
	char count[24] = "";
	struct lay l;

	if (t->count >= 0 && !(t->look == TREE_COLUMN && folder))
		snprintf(count, sizeof(count), "%" PRId64, t->count);
	l = lay_of(p, r, t, &letters, count);
	switch (t->look) {
	case TREE_BRANCH:
		if (t->sign == TREE_OPEN || t->sign == TREE_CLOSED)
			arrow(&paint, (struct point){ left + 15, y }, open, white);
		else if (folder)
			arrow(&paint, (struct point){ left + 7.5f, y }, open, white);
		sign_show(&paint, (struct point){ left + 31, y }, t->sign, sign, back);
		break;
	case TREE_COLLECTION:
		if (t->sign != TREE_NONE)
			arrow(&paint, (struct point){ left + 9, y }, open, white);
		break;
	case TREE_COLUMN:
		sign_show(&paint, (struct point){ left + 11, y }, t->sign, sign, back);
		if (folder)
			arrow(&paint, (struct point){ r.x1 - 8, y }, false, t->selected ? white : dim);
		break;
	}
	if (t->name.length)
		panel_write_in(p, &letters, (struct rect){ l.name, r.y0, l.end, r.y1 }, t->name.text, t->name.length);
	if (count[0])
		panel_write(p, &letters, (struct point){ l.count, y }, (struct point){ 1, 0.5f }, count, strlen(count));
}
