#include "focus.h"

#include <math.h>
#include <stdlib.h>

struct place {
	uint64_t id;
	struct rect r;
	bool reached;
};

struct focus {
	uint64_t now;
	uint32_t keep;			// FOCUS_KEEP_…, of that one
	uint64_t before;
	uint64_t next;			// gets it in the next picture
	bool to_next;			// the control after this one gets it
	uint64_t last;			// the last control that was shown
	uint32_t key;			// enum focus_key; FOCUS_NONE: nothing to do

	//
	// Those of this picture
	//
	struct place *places;
	size_t count;
	size_t room;
};

struct focus *focus_new(void)
{
	struct focus *f = calloc(1, sizeof(*f));

	if (f)
		f->key = FOCUS_NONE;
	return f;
}

void focus_free(struct focus *f)
{
	if (f)
		free(f->places);
	free(f);
}

static void give(struct focus *f, uint64_t id)
{
	f->now = id;
	f->keep = 0;
}

static bool kept(uint32_t keep, uint32_t key)
{
	switch (key) {
	case FOCUS_NEXT:
	case FOCUS_BACK:
		return keep & FOCUS_KEEP_TAB;
	case FOCUS_UP:
	case FOCUS_DOWN:
		return keep & FOCUS_KEEP_UPRIGHT;
	case FOCUS_LEFT:
	case FOCUS_RIGHT:
		return keep & FOCUS_KEEP_SIDEWAYS;
	default:
		return keep & FOCUS_KEEP_ESCAPE;
	}
}

void focus_begin(struct focus *f, const uint32_t *keys, size_t count)
{
	uint32_t keep;

	f->before = f->now;
	if (f->next)
		give(f, f->next);
	f->next = 0;
	f->count = 0;
	f->key = FOCUS_NONE;
	keep = f->keep;
	for (size_t i = 0; i < count; i++) {
		if (kept(keep, keys[i]))
			continue;
		f->key = keys[i];
		if (keys[i] == FOCUS_NONE)
			give(f, 0);
	}
}

static void remember(struct focus *f, struct place p)
{
	if (f->count > 0 && f->places[f->count - 1].id == p.id) {
		f->places[f->count - 1] = p;
		return;
	}
	if (f->count == f->room) {
		size_t room = f->room ? f->room * 2 : 64;
		struct place *places = realloc(f->places, room * sizeof(*places));

		// (Then the arrow keys do not find it.)
		if (!places)
			return;
		f->places = places;
		f->room = room;
	}
	f->places[f->count++] = p;
}

void focus_wants(struct focus *f, uint64_t id, struct rect r, bool reached)
{
	remember(f, (struct place){ id, r, reached });
	if (reached && f->to_next && f->before != id) {
		give(f, id);
		f->to_next = false;
	} else if (f->now == id) {
		if (f->key == FOCUS_NEXT) {
			give(f, 0);
			f->to_next = true;
			f->key = FOCUS_NONE;
		} else if (f->key == FOCUS_BACK) {
			// (In the next picture, so that it sees that it got it.)
			f->next = f->last;
			f->key = FOCUS_NONE;
		}
	} else if (reached && !f->now && !f->to_next && f->key == FOCUS_NEXT) {
		// Nothing had it: the first one gets it, or with Shift the last one, of the picture before.
		give(f, id);
		f->key = FOCUS_NONE;
	} else if (reached && !f->now && !f->to_next && f->key == FOCUS_BACK) {
		give(f, f->last);
		f->key = FOCUS_NONE;
	}
	if (reached)
		f->last = id;
}

// How far a is from b in one direction; not at all if they are for the most part beside each other.
static float apart(float a0, float a1, float b0, float b1)
{
	float both = fminf(a1, b1) - fmaxf(a0, b0);

	if (both >= 0.5f * fminf(a1 - a0, b1 - b0))
		return 0;
	return (a0 + a1) / 2 - (b0 + b1) / 2;
}

static uint64_t nearest(const struct focus *f)
{
	const struct place *from = NULL;
	float best = INFINITY;
	uint64_t found = 0;

	for (size_t i = 0; i < f->count; i++) {
		if (f->places[i].id == f->now)
			from = &f->places[i];
	}
	if (!from)
		return 0;
	for (size_t i = 0; i < f->count; i++) {
		const struct place *p = &f->places[i];
		float x = apart(p->r.x0, p->r.x1, from->r.x0, from->r.x1);
		float y = apart(p->r.y0, p->r.y1, from->r.y0, from->r.y1);
		float far = hypotf(x, y), along;

		if (p->id == f->now || !p->reached || far == 0)
			continue;
		switch (f->key) {
		case FOCUS_UP:
			along = -y;
			break;
		case FOCUS_DOWN:
			along = y;
			break;
		case FOCUS_LEFT:
			along = -x;
			break;
		default:
			along = x;
			break;
		}
		// Not more than 45 degrees off; straight ahead is better than near.
		along /= far;
		if (along >= sqrtf(0.5f) && far / (along * along) < best) {
			best = far / (along * along);
			found = p->id;
		}
	}
	return found;
}

void focus_end(struct focus *f)
{
	bool shows = false;

	if (f->now && f->key != FOCUS_NONE && f->key != FOCUS_NEXT && f->key != FOCUS_BACK) {
		uint64_t to = nearest(f);

		if (to)
			give(f, to);
	}
	for (size_t i = 0; i < f->count && !shows; i++)
		shows = f->places[i].id == f->now;
	// (One that just got it may show in the next picture only.)
	if (f->now == f->before && !shows)
		give(f, 0);
}

uint64_t focus_now(const struct focus *f)
{
	return f->now;
}

uint64_t focus_before(const struct focus *f)
{
	return f->before;
}

void focus_ask(struct focus *f, uint64_t id)
{
	give(f, id);
}

void focus_leave(struct focus *f, uint64_t id)
{
	if (f->now == id)
		give(f, 0);
}

void focus_keep(struct focus *f, uint64_t id, uint32_t keep)
{
	if (f->now == id && f->before == id)
		f->keep = keep;
}
