#include "mouse.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

// What is still a click: that far, and that long.
#define CLICK_REACH 6.0f
#define CLICK_TIME 0.8

// Speed is measured over this time, and over at least two places.
#define PATH_TIME 0.1f
#define PATH_LEAST 2
#define PATH_MOST 256

#define LINE 40.0f
#define ZOOM (1.0f / 200.0f)

struct step {
	double time;
	struct point at;
};

struct mouse {
	struct mouse_now now;

	//
	// Clicks
	//
	bool too_far;			// it moved too much for a click since a button went down
	double click_time;
	double move_time;
	double wheel_time;

	//
	// Where it was
	//
	struct step path[PATH_MOST];
	size_t path_first;
	size_t path_count;

	//
	// What the wheel did and did not do yet
	//
	struct point waits;
	float zoom_waits;
};

struct mouse *mouse_new(void)
{
	struct mouse *m = calloc(1, sizeof(*m));

	if (!m)
		return NULL;
	m->click_time = m->move_time = m->wheel_time = -HUGE_VAL;
	m->now.since_click = m->now.since_move = m->now.since_wheel = HUGE_VALF;
	m->now.expected = m->now.steady = m->now.passed = 1.0f / 60.0f;
	m->now.zoom = 1;
	return m;
}

void mouse_free(struct mouse *m)
{
	free(m);
}

static float distance(struct point a, struct point b)
{
	return hypotf(a.x - b.x, a.y - b.y);
}

static bool is_still(struct point p)
{
	return p.x == 0 && p.y == 0;
}

//
// Its path
//

static const struct step *step_at(const struct mouse *m, size_t n)
{
	return &m->path[(m->path_first + n) % PATH_MOST];
}

static void drop_first(struct mouse *m)
{
	m->path_first = (m->path_first + 1) % PATH_MOST;
	m->path_count--;
}

static void add_step(struct mouse *m, struct point at)
{
	if (m->path_count == PATH_MOST)
		drop_first(m);
	m->path[(m->path_first + m->path_count++) % PATH_MOST] = (struct step){ m->now.time, at };
}

static void drop_old(struct mouse *m)
{
	while (m->path_count > PATH_LEAST && step_at(m, 0)->time < m->now.time - (double)PATH_TIME)
		drop_first(m);
}

static void measure(struct mouse *m)
{
	struct point speed = { 0, 0 };
	float took = 0;

	if (m->path_count > 0) {
		const struct step *a = step_at(m, 0), *b = step_at(m, m->path_count - 1);

		took = (float)(b->time - a->time);
		if (took > 0)
			speed = (struct point){ (b->at.x - a->at.x) / took, (b->at.y - a->at.y) / took };
	}
	m->now.heading = (struct point){ 0, 0 };
	if (!is_still(speed)) {
		const float length = hypotf(speed.x, speed.y);

		m->now.heading = (struct point){ speed.x / length, speed.y / length };
	}
	m->now.speed = m->path_count >= 3 && took > 0.01f ? speed : (struct point){ 0, 0 };
	if (!is_still(m->now.speed))
		m->move_time = m->now.time;
}

//
// What happened
//

static void place(struct mouse *m, struct point at)
{
	m->now.here = m->now.known = true;
	m->now.last = m->now.at = at;
}

static bool can_be_click(const struct mouse *m)
{
	return (m->now.down || m->now.released) && !m->too_far && !(m->now.held && m->now.time - m->now.held_since > CLICK_TIME);
}

static void button(struct mouse *m, const struct mouse_event *e)
{
	const uint32_t bit = 1u << e->button;

	place(m, e->at);
	if (e->pressed) {
		m->path_count = 0;
		m->now.held = true;
		m->now.from = e->at;
		m->now.held_since = m->now.time;
		m->too_far = false;
		m->now.pressed |= bit;
		m->now.down |= bit;
		return;
	}
	if (can_be_click(m)) {
		m->now.clicked = true;
		m->click_time = m->now.time;
	}
	m->now.released |= bit;
	m->now.down &= ~bit;
	m->now.held = false;
}

static void wheel(struct mouse *m, const struct mouse_event *e, float page, float *zoom)
{
	const float each = e->unit == MOUSE_LINES ? LINE : e->unit == MOUSE_PAGES ? page : 1;
	struct point by = { e->by.x * each, e->by.y * each };
	bool small;

	if (e->sideways)
		by = (struct point){ by.x + by.y, 0 };
	m->now.turned.x += by.x;
	m->now.turned.y += by.y;
	// What comes from a touch pad is smooth already.
	small = e->unit == MOUSE_POINTS && hypotf(by.x, by.y) < 8;
	if (e->zooms) {
		*(small ? zoom : &m->zoom_waits) += by.y;
	} else {
		struct point *to = small ? &m->now.scroll : &m->waits;

		to->x += by.x;
		to->y += by.y;
	}
}

// Takes its share of what waits.
static float share(float *waits, float part)
{
	const float now = fabsf(*waits) < 1 ? *waits : part * *waits;

	*waits -= now;
	return now;
}

static void event(struct mouse *m, const struct mouse_event *e, float page, float *zoom)
{
	switch (e->kind) {
	case MOUSE_MOVE:
		place(m, e->at);
		if (m->now.held && distance(m->now.from, e->at) > CLICK_REACH)
			m->too_far = true;
		break;
	case MOUSE_BUTTON:
		if (e->button < MOUSE_BUTTONS)
			button(m, e);
		break;
	case MOUSE_LEAVE:
		m->now.here = false;
		m->path_count = 0;
		break;
	case MOUSE_WHEEL:
		wheel(m, e, page, zoom);
		break;
	case MOUSE_ZOOM:
		m->now.zoom *= e->by.x;
		break;
	default:
		break;
	}
}

void mouse_begin(struct mouse *m, const struct mouse_picture *p, const struct mouse_event *events, size_t count)
{
	struct mouse_now *now = &m->now;
	const bool was_here = now->here;
	const struct point was = now->last;
	float zoom = 0, part;

	now->passed = (float)(p->time - now->time);
	now->steady = p->at_once ? now->passed : p->expected;
	now->expected = p->expected;
	now->time = p->time;
	now->known = now->here;
	now->at = now->last;
	now->pressed = now->released = 0;
	now->clicked = false;
	now->turned = now->scroll = (struct point){ 0, 0 };
	now->zoom = 1;
	for (size_t i = 0; i < count; i++)
		event(m, &events[i], p->page, &zoom);

	now->moved = was_here && now->here ? (struct point){ now->last.x - was.x, now->last.y - was.y } : (struct point){ 0, 0 };
	if (now->here)
		add_step(m, now->last);
	drop_old(m);
	measure(m);

	// Nine tenths of it in a tenth of a second.
	part = 1 - powf(1 - 0.9f, fminf(now->steady, 0.1f) / 0.1f);
	now->scroll.x += share(&m->waits.x, part);
	now->scroll.y += share(&m->waits.y, part);
	zoom += share(&m->zoom_waits, part);
	now->zoom *= expf(ZOOM * zoom);
	if (!is_still(now->turned) || !is_still(now->scroll))
		m->wheel_time = now->time;

	now->goes_on = !is_still(now->moved) || fabsf(m->waits.x) > 0.2f || fabsf(m->waits.y) > 0.2f || fabsf(m->zoom_waits) > 0.2f;
	now->since_click = (float)(now->time - m->click_time);
	now->since_move = (float)(now->time - m->move_time);
	now->since_wheel = (float)(now->time - m->wheel_time);
}

const struct mouse_now *mouse_now(const struct mouse *m)
{
	return &m->now;
}
