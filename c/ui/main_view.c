#include "main_view.h"

#include <math.h>

// To the 32nd of a point, so that neighbours keep one edge.
static float to_grid(float v)
{
	return roundf(v * 32) / 32;
}

static struct rect from_top(struct rect *rest, float height)
{
	struct rect r = *rest;

	r.y1 = to_grid(fminf(r.y0 + height, r.y1));
	rest->y0 = r.y1;
	return r;
}

static struct rect from_bottom(struct rect *rest, float height)
{
	struct rect r = *rest;

	r.y0 = to_grid(fmaxf(r.y1 - height, r.y0));
	rest->y1 = r.y0;
	return r;
}

// As measured in rekordbox 7.2.19: the browser ends 26 above the bottom in EXPORT, in the browse layouts and with the
// recorder open, and 28 in the others.
static float footer_height(const struct main_view *v)
{
	if (v->screen == MAIN_EXPORT || (v->screen == MAIN_PERFORMANCE && (v->browse || v->recorder)))
		return 26;
	return 28;
}

static float player_height(const struct main_view *v, float room)
{
	switch (v->screen) {
	case MAIN_EDIT:
		// (The browser draws from one above its own panel, so this is one more than rekordbox's.)
		return v->browser ? 293 : room;
	case MAIN_EXPORT:
		return v->browser_only ? 0 : v->player;
	case MAIN_PERFORMANCE:
		break;
	}
	return v->player;
}

void main_view_place(const struct main_view *v, struct main_places *to)
{
	struct rect rest = v->window;

	to->menubar = from_top(&rest, MAIN_MENUBAR);
	to->header = from_top(&rest, MAIN_HEADER);
	to->footer = from_bottom(&rest, footer_height(v));
	to->recorder = from_top(&rest, v->screen != MAIN_PERFORMANCE && v->recorder_export ? MAIN_RECORDER : 0);
	to->player = from_top(&rest, player_height(v, rest.y1 - rest.y0));
	to->browser = rest;
}
