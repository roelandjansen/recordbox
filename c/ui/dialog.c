#include "dialog.h"

#include <math.h>

#include "sheet.h"

#define EDGE SHEET_EDGE
#define TITLE 18.0f			// the height of its line
#define CROSS 14.0f
#define CROSS_GAP 8.0f			// between the cross and the title, at least
#define TITLE_GAP 2.0f			// at both sides of a title without one
#define GRIP_SIDE 5.0f			// to each side of the edge
#define GRIP_CORNER 10.0f

#define CLOSE 1u

static const struct panel_text TITLE_TEXT = { PANEL_FONT_DIALOG_BOLD, 13, { 0, 0, 0, 0 } };

// The bar without the line under it.
static float bar(const struct dialog *d)
{
	return d->title ? TITLE + 2 * d->margin : 0;
}

struct point dialog_inside(const struct dialog *d, struct point at)
{
	return (struct point){ at.x + EDGE + d->margin, at.y + EDGE + d->margin + (d->title ? bar(d) + EDGE : 0) };
}

struct rect dialog_around(const struct dialog *d, struct point at, struct point size)
{
	const struct point in = dialog_inside(d, at);

	return (struct rect){ at.x, at.y, in.x + size.x + d->margin + EDGE, in.y + size.y + d->margin + EDGE };
}

struct point dialog_room(const struct dialog *d, struct rect screen)
{
	const struct rect least = dialog_around(d, (struct point){ 0, 0 }, (struct point){ 0, 0 });

	return (struct point){ fmaxf(screen.x1 - screen.x0 - least.x1, 0), fmaxf(screen.y1 - screen.y0 - least.y1, 0) };
}

float dialog_least(struct panel *p, const struct dialog *d)
{
	const float cross = d->closes ? CROSS + CROSS_GAP : TITLE_GAP;

	// The title is in the middle, so there is as much room at the left.
	return d->title ? panel_width(p, &TITLE_TEXT, d->title, d->title_length) + 2 * cross : 0;
}

struct point dialog_middle(struct rect screen, struct point size)
{
	return (struct point){ fmaxf(roundf((screen.x0 + screen.x1 - size.x) / 2), screen.x0), fmaxf(roundf((screen.y0 + screen.y1 - size.y) / 2), screen.y0) };
}

struct rect dialog_grip(struct rect r, uint32_t n, uint32_t *sides)
{
	static const uint32_t ALL[DIALOG_GRIPS] = { DIALOG_LEFT, DIALOG_RIGHT, DIALOG_TOP, DIALOG_BOTTOM, DIALOG_LEFT | DIALOG_TOP,
		DIALOG_RIGHT | DIALOG_TOP, DIALOG_LEFT | DIALOG_BOTTOM, DIALOG_RIGHT | DIALOG_BOTTOM };

	*sides = n < DIALOG_GRIPS ? ALL[n] : 0;

	const bool flat = !(*sides & (DIALOG_LEFT | DIALOG_RIGHT));
	const bool tall = !(*sides & (DIALOG_TOP | DIALOG_BOTTOM));
	const struct point out = { flat ? -GRIP_CORNER : tall ? GRIP_SIDE : GRIP_CORNER, tall ? -GRIP_CORNER : flat ? GRIP_SIDE : GRIP_CORNER };
	const struct rect line = { *sides & DIALOG_RIGHT ? r.x1 : r.x0, *sides & DIALOG_BOTTOM ? r.y1 : r.y0, *sides & DIALOG_LEFT ? r.x0 : r.x1,
		*sides & DIALOG_TOP ? r.y0 : r.y1 };

	return (struct rect){ line.x0 - out.x, line.y0 - out.y, line.x1 + out.x, line.y1 + out.y };
}


struct rect dialog_pulled(struct rect r, uint32_t sides, struct point mouse, struct point least, struct rect screen)
{
	mouse = (struct point){ roundf(mouse.x), roundf(mouse.y) };
	if (sides & DIALOG_LEFT)
		r.x0 = fminf(fmaxf(mouse.x, screen.x0), r.x1 - least.x);
	else if (sides & DIALOG_RIGHT)
		r.x1 = fmaxf(fminf(mouse.x, screen.x1), r.x0 + least.x);
	if (sides & DIALOG_TOP)
		r.y0 = fminf(fmaxf(mouse.y, screen.y0), r.y1 - least.y);
	else if (sides & DIALOG_BOTTOM)
		r.y1 = fmaxf(fminf(mouse.y, screen.y1), r.y0 + least.y);
	return r;
}

void dialog_back_show(const struct paint *p, struct rect r, const struct dialog *d, bool light)
{
	sheet_show(p, r, SHEET_DIALOG, theme_size(THEME_DIALOG_RADIUS), d->ground, light);
}

static float to_pixel(const struct panel *p, float v)
{
	return roundf(v * p->scale) / p->scale;
}

static bool cross_show(struct panel *p, struct rect top)
{
	const struct point middle = { top.x1 - (top.y1 - top.y0) / 2, (top.y0 + top.y1) / 2 };
	const struct rect r = { to_pixel(p, middle.x - CROSS / 2), to_pixel(p, middle.y - CROSS / 2), to_pixel(p, middle.x + CROSS / 2),
		to_pixel(p, middle.y + CROSS / 2) };
	const struct panel_use use = panel_react(p, CLOSE, r, REACT_CLICK);
	const struct color rest = color_rgb(p->light ? 0x3C3C3C : 0xB4B4B4);
	const struct color color = color_mix(rest, panel_color(p, THEME_WHITE), use.active > use.hover ? use.active : use.hover);
	const struct paint paint = panel_paint(p);

	paint_straight(&paint, (struct point){ r.x0 + 2, r.y0 + 2 }, (struct point){ r.x1 - 2, r.y1 - 2 }, 1, color);
	paint_straight(&paint, (struct point){ r.x1 - 2, r.y0 + 2 }, (struct point){ r.x0 + 2, r.y1 - 2 }, 1, color);
	return use.clicked;
}

// Three slanted lines in the corner at the right bottom.
static void corner_show(struct panel *p, struct rect r, struct color color)
{
	const float in = EDGE + 3;
	const struct point at = { to_pixel(p, r.x1 - in), to_pixel(p, r.y1 - in) };
	const struct paint paint = panel_paint(p);

	for (float w = 2; w <= 10; w += 4)
		paint_straight(&paint, (struct point){ at.x - w, at.y }, (struct point){ at.x, at.y - w }, 1, color);
}

static void sides_show(struct panel *p, struct rect r, uint32_t sides, struct color color)
{
	const float round = theme_size(THEME_DIALOG_RADIUS);

	if (sides & DIALOG_LEFT)
		panel_rect(p, (struct rect){ r.x0, r.y0 + round, r.x0 + EDGE, r.y1 - round }, color);
	if (sides & DIALOG_RIGHT)
		panel_rect(p, (struct rect){ r.x1 - EDGE, r.y0 + round, r.x1, r.y1 - round }, color);
	if (sides & DIALOG_TOP)
		panel_rect(p, (struct rect){ r.x0 + round, r.y0, r.x1 - round, r.y0 + EDGE }, color);
	if (sides & DIALOG_BOTTOM)
		panel_rect(p, (struct rect){ r.x0 + round, r.y1 - EDGE, r.x1 - round, r.y1 }, color);
}

bool dialog_show(struct panel *p, struct rect r, const struct dialog *d, uint32_t sides, float lit)
{
	const struct rect top = { r.x0 + EDGE, r.y0 + EDGE, r.x1 - EDGE, r.y0 + EDGE + bar(d) };
	const struct color edge = panel_color(p, THEME_WIN_EDGE);
	bool closed = false;

	if (d->sizes) {
		const struct color color = color_mix(edge, panel_color(p, THEME_WHITE), lit);

		corner_show(p, r, sides == (DIALOG_RIGHT | DIALOG_BOTTOM) ? color : edge);
		if (lit > 0)
			sides_show(p, r, sides, color);
	}
	if (!d->title)
		return false;

	struct panel_text text = TITLE_TEXT;
	const struct paint paint = panel_paint(p);
	const float side = d->closes ? CROSS + CROSS_GAP : TITLE_GAP;

	paint_straight(&paint, (struct point){ top.x0, top.y1 + EDGE / 2 }, (struct point){ top.x1, top.y1 + EDGE / 2 }, EDGE, edge);
	if (d->closes)
		closed = cross_show(p, top);
	text.color = p->light ? color_rgb(0) : color_rgb(0xB3B3B4);
	if (panel_width(p, &text, d->title, d->title_length) + 2 * side <= top.x1 - top.x0 + 0.5f)
		panel_write(p, &text, (struct point){ (top.x0 + top.x1) / 2, (top.y0 + top.y1) / 2 }, (struct point){ 0.5f, 0.5f }, d->title, d->title_length);
	else
		panel_write_in(p, &text, (struct rect){ top.x0 + side, top.y0, top.x1 - side, top.y1 }, d->title, d->title_length);
	return closed;
}
