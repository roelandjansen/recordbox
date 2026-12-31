#include "area.h"

#include <math.h>

#define LEAST_SPEED 20.0f		// below it, it stops
#define FRICTION 1000.0f		// how much slower it gets in a second
#define PER_SECOND 1000.0f		// how fast it goes to somewhere else,
#define LEAST_TIME 0.1f			// but not in less than this
#define MOST_TIME 0.3f			// or more
#define THIN 2.0f			// the width of a bar that floats, until the mouse is on it

//
// Before the content is shown
//

// Slow, fast and slow again.
static float eased(float t)
{
	t = fminf(fmaxf(t, 0), 1);
	return t * t * (3 - 2 * t);
}

// How much of what is left of the way goes in this picture.
static float part_of_way(const struct area *a, double now, float passed)
{
	if (a->ends <= a->starts)
		return 1;

	const double before = (now - (double)passed - a->starts) / (a->ends - a->starts);
	const double after = (now - a->starts) / (a->ends - a->starts);
	const float done = eased((float)before);

	return done >= 1 ? 1 : (eased((float)after) - done) / (1 - done);
}

static bool roll(struct area *a, float passed)
{
	const float slower = FRICTION * passed;

	if (slower > fabsf(a->speed) || fabsf(a->speed) < LEAST_SPEED) {
		a->speed = 0;
		return false;
	}
	a->speed -= copysignf(slower, a->speed);
	a->at -= a->speed * passed;
	return true;
}

bool area_go(struct area *a, const struct area_hand *h)
{
	bool on = false;

	if (h->dragged) {
		a->at -= h->moved;
		a->moving = false;
	} else if (a->large) {
		if (h->let_go)
			a->speed = h->speed;
		on = roll(a, h->passed);
	}
	if (!a->moving)
		return on;
	a->speed = 0;

	const float part = fabsf(a->at - a->to) < 1 ? 1 : part_of_way(a, h->now, h->passed);

	if (part >= 1) {
		a->at = a->to;
		a->moving = false;
		return on;
	}
	a->at = (1 - part) * a->at + part * a->to;
	return true;
}

struct area_rows area_rows_shown(float at, float shown, float height, float gap, uint32_t count)
{
	const float pitch = height + gap;

	if (!(pitch > 0))
		return (struct area_rows){ 0, count };

	const float first = floorf(fmaxf(at, 0) / pitch), end = ceilf(fmaxf(at + shown, 0) / pitch) + 1;

	if (end <= (float)count)
		return (struct area_rows){ (uint32_t)first, (uint32_t)end };
	return (struct area_rows){ end - first >= (float)count ? 0 : count - (uint32_t)(end - first), count };
}

//
// After it
//

bool area_reveal(struct area *a, float start, float end, float from, float until, float gap, double now)
{
	float way = 0;

	if (start < from && end < until)
		way = -fminf(from - start + gap, until - end - gap);
	else if (end > until && start > from)
		way = fminf(end - until + gap, start - from - gap);
	if (way == 0)
		return false;
	if (!a->moving) {
		a->moving = true;
		a->starts = now;
		a->ends = now + (double)fminf(fmaxf(fabsf(way) / PER_SECOND, LEAST_TIME), MOST_TIME);
	}
	a->to = a->at + way;
	return true;
}

bool area_wheel(struct area *a, float turned, float room)
{
	if (!((turned > 0 && a->at > 0) || (turned < 0 && a->at < room)))
		return false;
	a->at -= turned;
	a->moving = false;
	return true;
}

//
// Its bar
//

static float on_bar(const struct area_bar *b, float at)
{
	const float part = at <= 0 ? 0 : at >= b->all ? 1 : at / b->all;

	return b->from + (b->until - b->from) * part;
}

struct area_handle area_handle_place(const struct area *a, const struct area_bar *b)
{
	const struct area_handle h = { on_bar(b, a->at), on_bar(b, a->at + b->shown) };
	const float middle = (h.from + h.until) / 2;

	if (h.until - h.from >= b->least)
		return h;
	return (struct area_handle){ middle - b->least / 2, middle + b->least / 2 };
}

void area_pull(struct area *a, const struct area_bar *b, float mouse)
{
	const float from = on_bar(b, a->at), length = on_bar(b, a->at + b->shown) - from;
	const struct area_handle seen = area_handle_place(a, b);

	if (!a->holding) {
		a->holding = true;
		// A press on the handle as it is seen doesn't move it.
		a->held = mouse - (mouse >= seen.from && mouse <= seen.until ? from : fmaxf(fminf(mouse - length / 2, b->until - length), b->from));
	}
	a->moving = false;
	if (b->until > b->from)
		a->at = (mouse - a->held - b->from) / (b->until - b->from) * b->all;
}

void area_release(struct area *a)
{
	a->holding = false;
}

void area_limit(struct area *a, float room)
{
	const float at = fminf(fmaxf(a->at, 0), fmaxf(room, 0));

	if (at != a->at)
		a->speed = 0;
	a->at = at;
}

void area_bar_draw(const struct paint *p, struct rect r, struct rect handle, float radius, struct color ground, struct color color)
{
	paint_rect(p, r, radius, ground);
	paint_rect(p, handle, radius, color);
}

//
// Where it lies and how strong it is
//

float area_bar_use(const struct area_look *k)
{
	return k->floats ? 0 : k->before + k->width + k->after;
}

struct area_across area_bar_across(const struct area_look *k, const struct area_place *l)
{
	const float after = l->there * k->after;
	struct area_across a = { l->content + l->there * k->before, l->edge - after };

	if (k->floats)
		a.from = a.until - l->there * (THIN + (k->width - THIN) * l->wide);

	const float over = a.until + after - l->visible;

	if (over > 0) {
		a.from -= over;
		a.until -= over;
	}
	return a;
}

struct area_bar_colors area_bar_shown(const struct area_look *k, struct area_bar_colors c, bool used, bool under, float near)
{
	if (!k->floats)
		return c;
	return (struct area_bar_colors){
		.ground = color_dim(c.ground, used ? 0.7f : under ? 0.4f : 0),
		.handle = color_dim(c.handle, used ? 1 : 0.6f * near),
	};
}
