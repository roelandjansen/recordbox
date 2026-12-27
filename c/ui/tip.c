#include "tip.h"

#include <math.h>

#define GAP 4.0f

static struct rect around(struct rect a, struct rect b)
{
	return (struct rect){ fminf(a.x0, b.x0), fminf(a.y0, b.y0), fmaxf(a.x1, b.x1), fmaxf(a.y1, b.y1) };
}

void tips_begin(struct tips *t, uint64_t window)
{
	uint32_t kept = 0;

	for (uint32_t i = 0; i < t->count; i++) {
		struct tip tip = t->shown[i];

		if (tip.window == window) {
			if (tip.before)
				continue;
			tip.before = true;
		}
		t->shown[kept++] = tip;
	}
	t->count = kept;
}

static struct tip *find(struct tips *t, uint64_t window, uint64_t id)
{
	for (uint32_t i = 0; i < t->count; i++) {
		if (!t->shown[i].before && t->shown[i].window == window && t->shown[i].id == id)
			return &t->shown[i];
	}
	return NULL;
}

void tips_menu(struct tips *t, uint64_t window, uint64_t layer)
{
	if (t->count < TIPS_MAX)
		t->shown[t->count++] = (struct tip){ .window = window, .layer = layer };
}

bool tips_wanted(const struct tips *t, uint64_t window, uint64_t layer, uint64_t id, const struct tip_mouse *mouse, float *wait)
{
	const struct tip *other = NULL;
	bool open = false;

	*wait = -1;
	for (uint32_t i = 0; i < t->count; i++) {
		if (t->shown[i].before && t->shown[i].id == 0 && t->shown[i].window == window && t->shown[i].layer == layer)
			return false;
	}
	if (mouse->since_scroll < mouse->delay) {
		*wait = mouse->delay - mouse->since_scroll;
		return false;
	}
	for (uint32_t i = 0; i < t->count; i++) {
		if (!t->shown[i].before || t->shown[i].window != window)
			continue;
		open = open || t->shown[i].id == id;
		// (The last one that a layer showed.)
		if (t->shown[i].layer == layer)
			other = &t->shown[i];
	}
	// Who clicks something and stays there does not want to read about it.
	if (mouse->since_click < mouse->since_move + 0.1f)
		return false;
	if (open && mouse->inside)
		return true;
	if ((other && other->id != id) || !mouse->hovered)
		return false;
	if (!open && !(t->ever && (float)(mouse->time - t->last) < mouse->again)) {
		const float rest = fminf(fminf(mouse->since_scroll, mouse->since_move), mouse->since_click);

		if (!mouse->still) {
			*wait = 0;
			return false;
		}
		if (mouse->delay - rest > 0) {
			*wait = mouse->delay - rest;
			return false;
		}
	}
	return !mouse->dragging;
}

struct tip_place tips_place(struct tips *t, uint64_t window, uint64_t layer, uint64_t id, double time, struct rect control, struct point size,
	struct rect screen, bool finger)
{
	struct tip *tip = find(t, window, id);
	struct tip_place p = { 0 };
	struct rect a;

	t->ever = true;
	t->last = time;
	if (!tip && t->count < TIPS_MAX) {
		tip = &t->shown[t->count++];
		*tip = (struct tip){ .window = window, .layer = layer, .id = id, .area = control };
	}
	a = tip ? tip->area : control;
	p.number = tip ? tip->count : 0;

	if (!finger && a.y1 + GAP + size.y <= screen.y1) {
		p.at = (struct point){ a.x0, a.y1 + GAP };
	} else if (screen.y0 + size.y + GAP <= a.y0) {
		p.at = (struct point){ a.x0, a.y0 - GAP };
		p.bottom = true;
	} else if (a.x1 + GAP + size.x <= screen.x1) {
		p.at = (struct point){ a.x1 + GAP, a.y0 };
	} else if (screen.x0 + size.x + GAP <= a.x0) {
		p.at = (struct point){ a.x0 - GAP, a.y0 };
		p.right = true;
	} else {
		p.at = (struct point){ screen.x0, screen.y0 };
	}
	return p;
}

void tips_drawn(struct tips *t, uint64_t window, uint64_t id, struct rect area)
{
	struct tip *tip = find(t, window, id);

	if (!tip)
		return;
	tip->count++;
	tip->area = around(tip->area, area);
}
