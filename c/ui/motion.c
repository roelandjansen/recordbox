#include "motion.h"

#include <math.h>
#include <stdlib.h>

#define SCREEN_60 (1.0f / 60.0f)

static float bounded(float v, float least, float most)
{
	return v < least ? least : v > most ? most : v;
}

//
// The values, in a table with room to spare
//

// Its place, or the free one where it can be.
static struct motion_item *find(struct motion_item *items, size_t size, uint64_t id)
{
	size_t i = (size_t)((id ^ id >> 32) * UINT64_C(0x9e3779b97f4a7c15) >> 20) & (size - 1);

	while (items[i].used && items[i].id != id)
		i = (i + 1) & (size - 1);
	return &items[i];
}

// Makes the table again, without values that were not seen for a while when `old` is not 0. False without memory.
static bool make_table(struct motion *m, size_t size, uint64_t old)
{
	struct motion_item *const items = calloc(size, sizeof(*items));
	size_t count = 0;

	if (!items)
		return false;
	for (size_t i = 0; i < m->size; i++) {
		const struct motion_item *const a = &m->items[i];

		if (!a->used || (old && m->picture - a->seen >= old))
			continue;
		*find(items, size, a->id) = *a;
		count++;
	}
	free(m->items);
	m->items = items;
	m->size = size;
	m->count = count;
	return true;
}

// A new one is at its target. NULL without memory.
static struct motion_item *item_of(struct motion *m, uint64_t id, float target)
{
	struct motion_item *a = m->size ? find(m->items, m->size, id) : NULL;

	if (a && a->used)
		return a;
	if (m->count + 1 > m->size / 2) {
		if (!make_table(m, m->size ? m->size * 2 : 4096, 0))
			return NULL;
		a = find(m->items, m->size, id);
	}
	*a = (struct motion_item){ .id = id, .seen = m->picture, .start = m->now, .from = target, .to = target, .used = true };
	m->count++;
	return a;
}

void motion_free(struct motion *m)
{
	free(m->items);
	*m = (struct motion){ 0 };
}

//
// Time
//

// Pictures are started unevenly (of those at 120 in a second a third comes after 0 to 4 ms, a third after 8 and a third
// after 12 to 15), but the screen shows them evenly. So this goes by one period for each picture, and by more only when
// it is so late that one was missed. Back to the real time when it is too far from it.
static void step_shown(struct motion *m, double gap)
{
	double next;
	double late;

	m->period += (fmin(gap, 1.0 / 24) - m->period) * 0.02;
	next = m->shown + m->period;
	late = m->now - next;
	if (late > 1.4 * m->period)
		next += round(late / m->period) * m->period;
	if (fabs(next - m->now) > 2.5 * m->period)
		next = m->now;
	m->shown_step = next - m->shown;
	m->shown = next;
}

void motion_begin(struct motion *m, double now, float usual)
{
	const float gap = (float)(now - m->now);
	const bool follows = gap > 0 && gap <= 0.1f;

	if (m->period <= 0)
		m->period = 1.0 / 120;
	m->now = now;
	m->step = follows ? gap : bounded(usual, 0, SCREEN_60);
	m->lead = fminf(m->step, SCREEN_60);
	m->picture++;
	m->active = 0;
	if (follows) {
		step_shown(m, (double)gap);
	} else {
		m->shown = now;
		m->shown_step = 0;
	}
	if (m->count && m->picture % 240 == 0)
		make_table(m, m->size, 1200);
}

//
// Values
//

static float time_of(float time, enum motion_kind kind, enum motion_level level)
{
	if (level == MOTION_FULL)
		return fminf(time, MOTION_MAX);
	return level == MOTION_REDUCED && kind == MOTION_FADE ? fminf(time * 0.7f, MOTION_MAX) : 0;
}

// How it is in this picture: fast at first, slow at the end.
static float value_of(const struct motion_item *a, double now, bool *done)
{
	const float part = a->time > 0 ? bounded((float)(now - a->start) / a->time, 0, 1) : 1;
	const float left = 1 - part;

	*done = part >= 1;
	return *done ? a->to : a->from + (a->to - a->from) * (1 - left * left * left);
}

static void go(struct motion *m, struct motion_item *a, float from, float to, float time)
{
	a->from = from;
	a->to = to;
	a->start = m->now - (double)m->lead;
	a->time = time;
}

static float show(struct motion *m, const struct motion_item *a)
{
	bool done;
	const float v = value_of(a, m->now, &done);

	if (!done)
		m->active++;
	return v;
}

float motion_toward(struct motion *m, uint64_t id, float target, float rise, float fall, enum motion_kind kind, enum motion_level level)
{
	struct motion_item *const a = item_of(m, id, target);

	if (!a)
		return target;
	a->seen = m->picture;
	if (a->to != target) {
		bool done;
		const float at = value_of(a, m->now, &done);

		go(m, a, at, target, time_of(target > at ? rise : fall, kind, level) * fminf(fabsf(target - at), 1));
	} else if (level == MOTION_OFF) {
		a->time = 0;
	}
	return show(m, a);
}

float motion_tween(struct motion *m, uint64_t id, float target, float time, enum motion_kind kind, enum motion_level level)
{
	return motion_glide(m, id, target, 0, time, kind, level);
}

float motion_glide(struct motion *m, uint64_t id, float target, float jump, float time, enum motion_kind kind, enum motion_level level)
{
	struct motion_item *const a = item_of(m, id, target);

	if (!a)
		return target;
	a->seen = m->picture;
	if (a->to != target) {
		bool done;
		const float at = value_of(a, m->now, &done);

		if (fabsf(target - a->to) >= jump)
			go(m, a, at, target, time_of(time, kind, level));
		else if (done)
			go(m, a, target, target, 0);
		else
			a->to = target;		// it goes on, to the new place
	} else if (level == MOTION_OFF) {
		a->time = 0;
	}
	return show(m, a);
}

float motion_follow(struct motion *m, uint64_t id, float target, float time, float near, enum motion_kind kind, enum motion_level level)
{
	struct motion_item *const a = item_of(m, id, target);
	uint64_t since;

	if (!a)
		return target;
	time = time_of(time, kind, level);
	since = m->picture - a->seen;
	a->seen = m->picture;
	if (time <= 0 || since > 2) {
		a->from = target;
	} else {
		a->from += (target - a->from) * (1 - expf(-m->step / time));
		if (fabsf(target - a->from) <= near)
			a->from = target;
	}
	a->to = target;
	if (a->from != target)
		m->active++;
	return a->from;
}

void motion_set(struct motion *m, uint64_t id, float value)
{
	struct motion_item *const a = item_of(m, id, value);

	if (!a)
		return;
	a->seen = m->picture;
	a->from = a->to = value;
	a->start = m->now;
	a->time = 0;
}

float motion_ease(float part)
{
	float left;

	part = bounded(part, 0, 1);
	if (part < 0.5f)
		return 4 * part * part * part;
	left = -2 * part + 2;
	return 1 - left * left * left / 2;
}
