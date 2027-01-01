#include "react.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

// Up to this far, in points, a control beside the mouse can be meant.
#define REACH 5.0f
// A click moves the mouse less than this, and takes no longer than this.
#define CLICK_POINTS 6.0f
#define CLICK_SECONDS 0.8
// To the next click of a double click.
#define DOUBLE_SECONDS 0.3

struct near {
	const struct react_control *control;
	uint32_t senses;		// none when it is not enabled
	bool inside;
};

// Controls, and where the one with a certain id is.
struct list {
	struct react_control *all;
	size_t count;
	size_t room;			// a power of two
	uint32_t *places;		// twice as many: its number and 1 more, near where its id belongs; 0: free
};

struct react {
	struct list shown;		// in this picture, for the next one
	struct react_control *controls;
	size_t control_count;
	size_t control_room;
	struct near *near;		// those near the mouse, from back to front; as many places as `controls`
	size_t near_count;

	//
	// The mouse
	//
	double time;
	struct point at;
	bool has_at;
	struct point now;		// the same, but not after it left the window
	bool has_now;
	bool down[REACT_BUTTONS];
	bool pressing;			// a press has not ended yet
	struct point press_at;
	double press_time;
	bool moved;			// too far for a click
	double click_time;
	double click_time_before;

	//
	// In this picture
	//
	bool pressed;
	unsigned releases;
	uint64_t click_ends;		// a bit for each release, the first 64: it ended a click
	unsigned clicks[REACT_BUTTONS];	// 2: a click, 4: a double one, 8: a triple one; more is possible

	//
	// The controls that it is about; 0: none
	//
	uint64_t click_hit;
	uint64_t drag_hit;
	uint64_t click_held;		// where a button went down
	uint64_t drag_held;
	uint64_t clicked;
	uint64_t dragged;
	uint64_t drag_started;
	uint64_t drag_stopped;
	size_t top;			// nothing behind this one of `near` is hovered
};

struct react *react_new(void)
{
	struct react *r = calloc(1, sizeof(*r));

	if (r) {
		r->click_time = -HUGE_VAL;
		r->click_time_before = -HUGE_VAL;
	}
	return r;
}

void react_free(struct react *r)
{
	if (!r)
		return;
	free(r->shown.all);
	free(r->shown.places);
	free(r->controls);
	free(r->near);
	free(r);
}

//
// Places
//

static bool upside_down(struct rect r)
{
	return r.x1 < r.x0 || r.y1 < r.y0;
}

static bool holds(struct rect r, struct point p)
{
	return r.x0 <= p.x && p.x <= r.x1 && r.y0 <= p.y && p.y <= r.y1;
}

static bool holds_rect(struct rect r, struct rect other)
{
	return r.x0 <= other.x0 && other.x1 <= r.x1 && r.y0 <= other.y0 && other.y1 <= r.y1;
}

// To the power of two.
static float distance(struct rect r, struct point p)
{
	const float x = p.x < r.x0 ? r.x0 - p.x : p.x > r.x1 ? p.x - r.x1 : 0;
	const float y = p.y < r.y0 ? r.y0 - p.y : p.y > r.y1 ? p.y - r.y1 : 0;

	return x * x + y * y;
}

static float thickness(struct rect r)
{
	return fminf(r.x1 - r.x0, r.y1 - r.y0);
}

// A thin control, such as an edge that changes a size, can still be reached under a much thicker one.
static bool back_wins(struct rect back, struct rect front)
{
	return !holds_rect(front, back) && thickness(back) <= 0.5f * thickness(front) && thickness(back) <= 16;
}

//
// Which control the mouse is for
//

// The nearest one that senses this, at most `reach` (to the power of two) away; the one in front if there are more.
static const struct near *nearest(const struct react *r, uint32_t senses, const struct near *but, float reach)
{
	const struct near *best = NULL;

	for (size_t i = 0; i < r->near_count; i++) {
		const struct near *n = &r->near[i];
		const float d = distance(n->control->area, r->at);

		if (!(n->senses & senses) || n == but)
			continue;
		if (best && d == reach && back_wins(best->control->area, n->control->area))
			continue;
		if (d <= reach) {
			reach = d;
			best = n;
		}
	}
	return best;
}

static bool in_front(const struct react *r, size_t i)
{
	const struct near *n = &r->near[i];

	// All of it is under something of another window or menu.
	for (size_t j = i + 1; j < r->near_count; j++) {
		if (r->near[j].control->layer != n->control->layer && holds_rect(r->near[j].control->area, n->control->area))
			return false;
	}
	return true;
}

static void find_near(struct react *r)
{
	size_t first = 0;
	size_t kept = 0;

	r->near_count = 0;
	for (size_t i = 0; i < r->control_count; i++) {
		const struct react_control *c = &r->controls[i];

		if (!upside_down(c->area) && distance(c->area, r->at) <= REACH * REACH)
			r->near[r->near_count++] = (struct near){ .control = c, .senses = c->enabled ? c->senses : 0 };
	}

	// What is all around the mouse hides the layers behind it.
	for (size_t i = r->near_count; i-- > 0;) {
		const struct rect a = r->near[i].control->area;

		if (holds((struct rect){ a.x0 + REACH, a.y0 + REACH, a.x1 - REACH, a.y1 - REACH }, r->at)) {
			first = i;
			break;
		}
	}
	for (size_t i = 0; i < r->near_count; i++) {
		bool same_layer = i >= first;

		for (size_t j = first; !same_layer && j < r->near_count; j++)
			same_layer = r->near[j].control->layer == r->near[i].control->layer;
		if (same_layer)
			r->near[kept++] = r->near[i];
	}
	r->near_count = kept;

	kept = 0;
	for (size_t i = 0; i < r->near_count; i++) {
		// (Those after i are still at their old places.)
		if (in_front(r, i))
			r->near[kept++] = r->near[i];
	}
	r->near_count = kept;
	for (size_t i = 0; i < r->near_count; i++)
		r->near[i].inside = holds(r->near[i].control->area, r->at);
}

static void find_hit(struct react *r)
{
	const struct near *click = nearest(r, REACT_CLICK, NULL, 0);
	const struct near *drag = nearest(r, REACT_DRAG, NULL, 0);

	if (!click && !drag) {
		const struct near *n = nearest(r, REACT_CLICK | REACT_DRAG, NULL, HUGE_VALF);

		click = n && n->senses & REACT_CLICK ? n : NULL;
		drag = n && n->senses & REACT_DRAG ? n : NULL;
	} else if (!click) {
		// On something that can be dragged, such as a window; what lies on it is meant first.
		const struct near *n = nearest(r, REACT_CLICK, NULL, HUGE_VALF);

		if (n) {
			if (holds_rect(drag->control->area, n->control->area)) {
				click = n;
				drag = n->senses & REACT_DRAG ? n : drag;
			}
		} else {
			n = nearest(r, REACT_DRAG, drag, HUGE_VALF);
			if (n && holds_rect(drag->control->area, n->control->area))
				drag = n;
		}
	} else if (drag) {
		if (drag < click)
			drag = click->senses & REACT_DRAG ? click : drag;
		else
			click = drag->senses & REACT_CLICK ? drag : NULL;
	}
	r->click_hit = click ? click->control->id : 0;
	r->drag_hit = drag ? drag->control->id : 0;
	r->top = click ? (size_t)(click - r->near) : 0;
	if (drag && (size_t)(drag - r->near) > r->top)
		r->top = (size_t)(drag - r->near);
}

//
// The mouse
//

static bool any_down(const struct react *r)
{
	for (int i = 0; i < REACT_BUTTONS; i++) {
		if (r->down[i])
			return true;
	}
	return false;
}

static bool can_be_click(const struct react *r)
{
	return (any_down(r) || r->releases > 0) && !r->moved && !(r->pressing && r->time - r->press_time > CLICK_SECONDS);
}

static bool surely_dragging(const struct react *r)
{
	return (any_down(r) || r->releases > 0) && !r->pressed && !can_be_click(r) && r->click_ends == 0;
}

static void take_button(struct react *r, uint32_t button, bool pressed)
{
	if (pressed) {
		r->pressing = true;
		r->press_at = r->now;
		r->press_time = r->time;
		r->moved = false;
		r->pressed = true;
	} else {
		// (The button itself still counts as down.)
		if (can_be_click(r)) {
			const bool twice = r->time - r->click_time < DOUBLE_SECONDS;
			const bool thrice = r->time - r->click_time_before < 2 * DOUBLE_SECONDS;

			r->clicks[button] |= thrice ? 8u : twice ? 4u : 2u;
			if (r->releases < 64)
				r->click_ends |= UINT64_C(1) << r->releases;
			r->click_time_before = r->click_time;
			r->click_time = r->time;
		}
		r->releases++;
		r->pressing = false;
	}
	r->down[button] = pressed;
}

static void take_events(struct react *r, const struct react_event *events, size_t count)
{
	r->at = r->now;
	r->has_at = r->has_now;
	r->pressed = false;
	r->releases = 0;
	r->click_ends = 0;
	memset(r->clicks, 0, sizeof(r->clicks));
	for (size_t i = 0; i < count; i++) {
		const struct react_event *e = &events[i];

		if (e->kind == REACT_LEAVE)
			r->has_now = false;
		if (e->kind != REACT_MOVE && (e->kind != REACT_BUTTON || e->button >= REACT_BUTTONS))
			continue;
		r->now = e->at;
		r->has_now = true;
		r->at = e->at;
		r->has_at = true;
		if (e->kind == REACT_BUTTON)
			take_button(r, e->button, e->pressed);
		else if (r->pressing && hypotf(r->press_at.x - e->at.x, r->press_at.y - e->at.y) > CLICK_POINTS)
			r->moved = true;
	}
}

//
// What it means for the controls
//

static const struct react_control *find(const struct react *r, uint64_t id)
{
	for (size_t i = 0; id != 0 && i < r->control_count; i++) {
		if (r->controls[i].id == id)
			return &r->controls[i];
	}
	return NULL;
}

static void react(struct react *r, const struct react_event *events, size_t count)
{
	const uint64_t before = r->dragged;
	const bool dragging = surely_dragging(r);
	unsigned release = 0;
	const struct react_control *c;

	if (!find(r, r->click_held))
		r->click_held = 0;
	r->clicked = 0;
	for (size_t i = 0; i < count; i++) {
		if (events[i].kind == REACT_STOP) {
			r->dragged = 0;
			r->drag_held = 0;
		}
	}
	for (size_t i = 0; i < count; i++) {
		if (events[i].kind != REACT_BUTTON || events[i].button >= REACT_BUTTONS)
			continue;
		if (events[i].pressed) {
			if (!r->click_held)
				r->click_held = r->click_hit;
			if (!r->drag_held)
				r->drag_held = r->drag_hit;
		} else {
			if (release < 64 && (r->click_ends >> release & 1) && !dragging && find(r, r->click_held))
				r->clicked = r->click_held;
			release++;
			r->click_held = 0;
			r->drag_held = 0;
			r->dragged = 0;
		}
	}
	c = r->dragged ? NULL : find(r, r->drag_held);
	// What can be clicked too is only dragged once it can be no click any more.
	if (c && c->enabled && c->senses & REACT_DRAG && (!(c->senses & REACT_CLICK) || dragging))
		r->dragged = c->id;

	if (!can_be_click(r))
		r->click_held = 0;
	if (!any_down(r) || !r->has_now) {
		r->click_held = 0;
		r->drag_held = 0;
	}
	r->drag_started = r->dragged != before ? r->dragged : 0;
	r->drag_stopped = r->dragged != before ? before : 0;
}

// Where this id is in `places`, or the free place for it.
static size_t place_of(const struct list *l, uint64_t id)
{
	const size_t mask = l->room * 2 - 1;
	size_t i = (size_t)(id * UINT64_C(0x9E3779B97F4A7C15) >> 32) & mask;

	while (l->places[i] && l->all[l->places[i] - 1].id != id)
		i = (i + 1) & mask;
	return i;
}

static bool grow(struct list *l)
{
	const size_t room = l->room ? l->room * 2 : 64;
	struct react_control *all = realloc(l->all, room * sizeof(*all));
	uint32_t *places;

	if (!all)
		return false;
	l->all = all;
	places = calloc(room * 2, sizeof(*places));
	if (!places)
		return false;
	free(l->places);
	l->places = places;
	l->room = room;
	for (size_t i = 0; i < l->count; i++)
		l->places[place_of(l, l->all[i].id)] = (uint32_t)i + 1;
	return true;
}

bool react_shows(struct react *r, const struct react_control *c)
{
	struct list *l = &r->shown;
	struct react_control *known;
	size_t i;

	if (l->count == l->room && !grow(l))
		return false;
	i = place_of(l, c->id);
	if (!l->places[i]) {
		l->all[l->count++] = *c;
		l->places[i] = (uint32_t)l->count;
		return true;
	}
	known = &l->all[l->places[i] - 1];
	known->area = c->area;
	known->whole = c->whole;
	known->senses |= c->senses;
	known->enabled |= c->enabled;
	return true;
}

bool react_find(const struct react *r, uint64_t id, struct react_control *c)
{
	const struct list *l = &r->shown;
	const struct react_control *before;

	if (l->count > 0) {
		const size_t i = place_of(l, id);

		if (l->places[i]) {
			*c = l->all[l->places[i] - 1];
			return true;
		}
	}
	before = find(r, id);
	if (before)
		*c = *before;
	return before != NULL;
}

// The controls of this layer, or with `others` those of none of them, in the order in which they were shown.
static void take_layer(struct react *r, const uint64_t *layers, size_t count, bool others)
{
	for (size_t i = 0; i < r->shown.count; i++) {
		const struct react_control *c = &r->shown.all[i];
		bool in = false;

		for (size_t k = 0; k < count && !in; k++)
			in = c->layer == layers[k];
		if (in != others)
			r->controls[r->control_count++] = *c;
	}
}

// From back to front, layer by layer.
static bool take_controls(struct react *r, const uint64_t *layers, size_t layer_count)
{
	struct list *l = &r->shown;

	r->control_count = 0;
	r->near_count = 0;
	if (l->count > r->control_room) {
		struct react_control *c = realloc(r->controls, l->room * sizeof(*c));
		struct near *n;

		if (!c)
			return false;
		r->controls = c;
		n = realloc(r->near, l->room * sizeof(*n));
		if (!n)
			return false;
		r->near = n;
		r->control_room = l->room;
	}
	take_layer(r, layers, layer_count, true);
	for (size_t i = 0; i < layer_count; i++)
		take_layer(r, &layers[i], 1, false);
	l->count = 0;
	if (l->places)
		memset(l->places, 0, l->room * 2 * sizeof(*l->places));
	return true;
}

bool react_begin(struct react *r, double time, const uint64_t *layers, size_t layer_count, const struct react_event *events,
	size_t event_count)
{
	const bool ok = take_controls(r, layers, layer_count);

	r->time = time;
	take_events(r, events, event_count);
	r->click_hit = 0;
	r->drag_hit = 0;
	r->top = 0;
	if (r->has_at) {
		find_near(r);
		find_hit(r);
	}
	react(r, events, event_count);
	return ok;
}

static bool is_hovered(const struct react *r, uint64_t id)
{
	if (r->clicked || r->dragged)
		return id == r->clicked || id == r->dragged;
	if (id == r->click_hit || id == r->drag_hit)
		return true;
	for (size_t i = r->top; i < r->near_count; i++) {
		if (r->near[i].inside && r->near[i].control->id == id && r->near[i].control->senses == 0)
			return true;
	}
	return false;
}

struct reaction react_to(const struct react *r, struct react_who who)
{
	struct reaction a = { 0 };
	const bool clicked = r->clicked == who.id;
	bool busy;

	if (who.id == 0)
		return a;
	a.inside = r->click_hit == who.id || r->drag_hit == who.id;
	for (size_t i = 0; !a.inside && i < r->near_count; i++)
		a.inside = r->near[i].inside && r->near[i].control->id == who.id;
	a.held = r->releases == 0 && (r->click_held == who.id || r->drag_held == who.id);
	if (who.enabled) {
		a.hovered = is_hovered(r, who.id);
		a.clicked = clicked && r->click_ends != 0 && who.senses & REACT_CLICK;
		a.key_clicked = who.focused && who.enter && who.senses & REACT_CLICK;
		a.drag_started = r->drag_started == who.id;
		a.dragged = r->releases == 0 && r->dragged == who.id;
		a.drag_stopped = r->drag_stopped == who.id;
	}
	busy = a.held || clicked || a.drag_stopped;
	a.has_at = r->has_at && busy;
	if (a.has_at)
		a.at = r->at;
	// While something else is held, nothing is hovered.
	if (any_down(r) && !busy)
		a.hovered = false;
	a.loses_focus = who.focused && (!who.enabled || who.senses == 0 || (r->pressed && !a.hovered));
	return a;
}

bool react_clicks(const struct react *r, uint32_t button, unsigned count)
{
	return button < REACT_BUTTONS && count >= 1 && count <= 3 && (r->clicks[button] & 1u << count) != 0;
}

uint64_t react_dragged(const struct react *r)
{
	return r->dragged;
}

bool react_dragging(const struct react *r)
{
	return any_down(r) && r->moved;
}
