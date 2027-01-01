#include "layers.h"

#include <math.h>
#include <stdlib.h>

struct state {
	struct layer layer;
	struct point at;
	struct point corner;
	struct point size;
	bool sized;
	struct rect area;		// when it was last drawn
	double since;

	//
	// Whether it shows: in the picture before, and in this one
	//
	bool before;
	bool now;

	bool raise;
};

struct layers {
	struct state *all;		// from back to front
	size_t count;
	size_t room;
};

struct layers *layers_new(void)
{
	return calloc(1, sizeof(struct layers));
}

void layers_free(struct layers *l)
{
	if (l)
		free(l->all);
	free(l);
}

static struct state *find(const struct layers *l, uint64_t id)
{
	for (size_t i = 0; i < l->count; i++) {
		if (l->all[i].layer.id == id)
			return &l->all[i];
	}
	return NULL;
}

// Also when it is new, then at the front. NULL: no memory.
static struct state *get(struct layers *l, struct layer a)
{
	struct state *s = find(l, a.id);

	if (s)
		return s;
	if (l->count == l->room) {
		size_t room = l->room ? l->room * 2 : 16;
		struct state *all = realloc(l->all, room * sizeof(*all));

		if (!all)
			return NULL;
		l->all = all;
		l->room = room;
	}
	s = &l->all[l->count++];
	*s = (struct state){ .layer = a };
	return s;
}

// Places and sizes are in steps of 1/32, so that sums of them are exact.
static float step(float v)
{
	return roundf(v * 32) / 32;
}

static struct point first(const struct state *s)
{
	return (struct point){ step(s->at.x - s->corner.x * s->size.x), step(s->at.y - s->corner.y * s->size.y) };
}

static struct rect place(const struct state *s)
{
	struct point p = first(s);

	return (struct rect){ p.x, p.y, step(p.x + s->size.x), step(p.y + s->size.y) };
}

static void put(struct state *s, float x, float y)
{
	s->at = (struct point){ x + s->corner.x * s->size.x, y + s->corner.y * s->size.y };
}

// Into from … until; if it is too long for that, neither end comes inside.
static float within(float at, float length, float from, float until)
{
	float over = fmaxf(length - (until - from), 0);

	return step(fmaxf(fminf(at, until + over - length), from - over));
}

void layers_begin(struct layers *l, struct layer back, struct rect window)
{
	struct state *s = get(l, back);

	if (!s)
		return;
	s->at = (struct point){ window.x0, window.y0 };
	s->size = (struct point){ window.x1 - window.x0, window.y1 - window.y0 };
	s->area = window;
	s->sized = s->now = true;
}

void layers_raise(struct layers *l, struct layer a)
{
	struct state *s = get(l, a);

	if (s)
		s->now = s->raise = true;
}

static float shown(const struct layer_ask *a, double since)
{
	float t;

	if (a->fade <= 0)
		return 1;
	t = ((float)(a->time - since) + a->picture / 2) / a->fade;
	t = fminf(fmaxf(t, 0), 1);
	return t * (2 - t);
}

struct layer_place layers_place(struct layers *l, const struct layer_ask *a)
{
	struct state none = { .layer = a->layer }, *s = get(l, a->layer);
	float wide = a->window.x1 - a->window.x0, high = a->window.y1 - a->window.y0;
	struct layer_place to = { .measures = false };
	struct rect r;
	struct point p;

	if (!s)
		s = &none;
	to.measures = !s->sized;
	s->corner = a->corner;
	s->at = a->stays && s->sized ? (struct point){ s->at.x + a->at.x, s->at.y + a->at.y } : a->at;
	if (!s->sized)
		s->size = (struct point){ fminf(a->size.x, wide), fminf(a->size.y, high) };
	if (!s->before)
		s->since = a->time;
	if (a->middle)
		put(s, a->window.x0 + (wide - s->size.x) / 2 + a->at.x, a->window.y0 + (high - s->size.y) / 2 + a->at.y);
	if (!s->before || a->touched) {
		to.raised = true;
	} else if (a->pressed) {
		struct layer under;

		to.raised = layers_under(l, a->mouse, &under) && under.id == a->layer.id;
	}
	if (to.raised)
		s->now = s->raise = true;
	r = place(s);
	p.x = within(r.x0, r.x1 - r.x0, a->window.x0, a->window.x1);
	p.y = within(r.y0, r.y1 - r.y0, a->window.y0, a->window.y1);
	put(s, p.x, p.y);
	p = first(s);
	put(s, p.x, p.y);
	to.area = place(s);
	to.shows = shown(a, s->since);
	return to;
}

struct rect layers_drawn(struct layers *l, uint64_t id, struct point size)
{
	struct state *s = find(l, id);

	if (!s)
		return (struct rect){ 0, 0, 0, 0 };
	s->size = size;
	s->sized = s->now = true;
	s->area = place(s);
	return s->area;
}

static unsigned long rank(const struct state *s)
{
	return s->layer.kind * 2ul + s->raise;
}

void layers_end(struct layers *l)
{
	// (They are almost in order already, and those of the same rank stay in theirs.)
	for (size_t i = 1; i < l->count; i++) {
		struct state s = l->all[i];
		size_t k = i;

		for (; k > 0 && rank(&l->all[k - 1]) > rank(&s); k--)
			l->all[k] = l->all[k - 1];
		l->all[k] = s;
	}
	for (size_t i = 0; i < l->count; i++) {
		l->all[i].before = l->all[i].now;
		l->all[i].now = l->all[i].raise = false;
	}
}

bool layers_find(const struct layers *l, uint64_t id, struct rect *area)
{
	const struct state *s = find(l, id);

	if (!s || !s->sized)
		return false;
	*area = s->area;
	return true;
}

bool layers_under(const struct layers *l, struct point at, struct layer *found)
{
	for (size_t i = l->count; i-- > 0;) {
		const struct state *s = &l->all[i];

		if (!(s->before || s->now) || !s->sized)
			continue;
		if (at.x >= s->area.x0 && at.x <= s->area.x1 && at.y >= s->area.y0 && at.y <= s->area.y1) {
			*found = s->layer;
			return true;
		}
	}
	return false;
}

bool layers_get(const struct layers *l, size_t n, struct layer *a)
{
	if (n >= l->count)
		return false;
	*a = l->all[n].layer;
	return true;
}
