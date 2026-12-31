#include "scroll.h"

#include <math.h>

#define LEAST 16			// height of the handle
#define HANDLE 1

struct handle {
	float y;
	float length;
};

static struct handle handle_place(struct rect rail, const struct scroll *s)
{
	const float height = rail.y1 - rail.y0;
	const float length = fminf(fmaxf(height * s->shown / s->all, LEAST), height);
	const float part = fminf(fmaxf(s->at / fmaxf(s->all - s->shown, 1), 0), 1);

	return (struct handle){ rail.y0 + (height - length) * part, length };
}

// The handle goes with the mouse from where it is held. Beside it, its middle goes to the mouse first.
static bool move(struct rect rail, struct handle h, const struct panel_use *u, struct scroll *s)
{
	const float free = rail.y1 - rail.y0 - h.length;

	if (!u->has_at || !(u->pressed || u->dragged))
		return false;
	if (u->pressed)
		s->held = u->at.y >= h.y && u->at.y <= h.y + h.length ? u->at.y - h.y : h.length / 2;
	s->at = fminf(fmaxf((u->at.y - s->held - rail.y0) / fmaxf(free, 1), 0), 1) * (s->all - s->shown);
	return true;
}

bool scroll_show(struct panel *p, struct rect r, struct scroll *s)
{
	const struct rect rail = { r.x0, r.y0 + s->top, r.x1, r.y0 + s->top + s->shown };
	struct paint paint;
	struct panel_use u;
	struct handle h;
	struct color c;

	panel_rect(p, (struct rect){ r.x0, r.y0, r.x1, rail.y0 }, panel_color(p, THEME_BG2));
	panel_rect(p, rail, theme_gray(0x000000, p->light));
	// Where it meets the bar at the bottom.
	panel_rect(p, (struct rect){ r.x0 + 1, r.y1 - 11, r.x0 + 11, r.y1 - 1 }, panel_color(p, THEME_SCROLL));
	if (s->shown < 1 || s->all <= s->shown + 0.5f)
		return false;
	h = handle_place(rail, s);
	u = panel_react(p, HANDLE, rail, REACT_DRAG);
	c = u.dragged ? theme_gray(0x5a5a5a, p->light) : color_mix(theme_gray(0x323232, p->light), theme_gray(0x4a4a4a, p->light), u.hover);
	paint = panel_paint(p);
	paint_rect(&paint, (struct rect){ r.x0 + 2, h.y, r.x0 + 10, h.y + h.length }, 2, c);
	return move(rail, h, &u, s);
}
