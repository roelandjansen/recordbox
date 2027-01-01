#include "layout.h"

#include <math.h>

// All places are at 1/32 of a point, so that sums of them are exact.
#define STEP (1.0f / 32.0f)

static float rounded(float x)
{
	return roundf(x / STEP) * STEP;
}

static struct rect rounded_rect(struct rect r)
{
	return (struct rect){ rounded(r.x0), rounded(r.y0), rounded(r.x1), rounded(r.y1) };
}

static struct rect both(struct rect a, struct rect b)
{
	return (struct rect){ fminf(a.x0, b.x0), fminf(a.y0, b.y0), fmaxf(a.x1, b.x1), fmaxf(a.y1, b.y1) };
}

static float width(struct rect r)
{
	return r.x1 - r.x0;
}

static float height(struct rect r)
{
	return r.y1 - r.y0;
}

static void align_range(uint32_t align, float size, float *from, float *until)
{
	if (isinf(*until - *from) && isinf(size))
		return;
	switch (align) {
	case LAYOUT_MIDDLE:
		if (isinf(size)) {
			*from = -HUGE_VALF;
			*until = HUGE_VALF;
			return;
		}
		*from = (*from + *until) / 2 - size / 2;
		*until = *from + size;
		return;
	case LAYOUT_END:
		*from = *until - size;
		return;
	default:
		*until = *from + size;
	}
}

static struct rect align_in(uint32_t x, uint32_t y, struct point size, struct rect r)
{
	align_range(x, size.x, &r.x0, &r.x1);
	align_range(y, size.y, &r.y0, &r.y1);
	return r;
}

struct rect layout_align_in(const struct layout_way *way, struct rect r, struct point size)
{
	return rounded_rect(way->across ? align_in(LAYOUT_MIDDLE, way->align, size, r) : align_in(way->align, LAYOUT_MIDDLE, size, r));
}

struct rect layout_in(const struct layout_way *way, struct rect frame, struct point size)
{
	if (way->across ? way->fills : way->whole)
		size.y = fmaxf(size.y, height(frame));
	if (way->across ? way->whole : way->fills)
		size.x = fmaxf(size.x, width(frame));
	return layout_align_in(way, frame, size);
}

static struct rect left(const struct layout *p, struct rect next)
{
	struct rect r = p->room;

	if (p->way.across) {
		r.x0 = next.x0;
		r.x1 = fmaxf(r.x1, next.x0);
	} else {
		r.y0 = next.y0;
		r.y1 = fmaxf(r.y1, next.y0);
	}
	r.x1 = fmaxf(r.x1, r.x0);
	r.y1 = fmaxf(r.y1, r.y0);
	r = (struct rect){ fmaxf(r.x0, next.x0), fmaxf(r.y0, next.y0), fminf(r.x1, next.x1), fminf(r.y1, next.y1) };
	if (r.x1 < r.x0)
		r.x0 = r.x1 = 0.5f * (r.x0 + r.x1);
	if (r.y1 < r.y0)
		r.y0 = r.y1 = 0.5f * (r.y0 + r.y1);
	return r;
}

struct rect layout_left(const struct layout *p)
{
	return left(p, p->next);
}

struct point layout_left_size(const struct layout *p)
{
	const struct rect r = layout_left(p);

	if (p->way.wraps)
		return (struct point){ width(p->room), height(p->next) };
	return (struct point){ width(r), height(r) };
}

static struct rect frame_at(const struct layout *p, struct rect next, struct point size)
{
	const bool all = p->way.fills || p->way.align == LAYOUT_MIDDLE;
	const struct rect r = left(p, next);
	struct rect f;

	if (p->way.across ? all : p->way.whole)
		size.y = fmaxf(size.y, height(r));
	if (p->way.across ? p->way.whole : all)
		size.x = fmaxf(size.x, width(r));
	f = p->way.across ? align_in(LAYOUT_START, p->way.align, size, r) : align_in(p->way.align, LAYOUT_START, size, r);
	if (p->way.across && f.y0 < next.y0) {
		// Not above the row.
		const float by = next.y0 - f.y0;

		f.y0 += by;
		f.y1 += by;
	}
	return rounded_rect(f);
}

struct rect layout_frame(const struct layout *p, struct point size, struct point gap)
{
	struct rect next = p->next;

	if (p->way.wraps && width(layout_left(p)) < size.x && p->room.x0 < next.x0) {
		const float top = p->used.y1 + gap.y;
		struct layout q = *p;

		next = (struct rect){ p->room.x0, top, HUGE_VALF, top + fmaxf(height(next), size.y) };
		q.room.y1 = fmaxf(q.room.y1, next.y1);
		return frame_at(&q, next, size);
	}
	return frame_at(p, next, size);
}

// For a size that is not that of a control: in the frame that it would have.
static struct rect space_for(const struct layout *p, struct point size)
{
	return layout_align_in(&p->way, frame_at(p, p->next, size), size);
}

struct point layout_at(const struct layout *p)
{
	const struct rect r = space_for(p, (struct point){ 0, 0 });

	return (struct point){ (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2 };
}

struct layout layout_new(struct rect room, struct layout_way way)
{
	struct layout p = { .way = way, .room = room, .next = room };
	struct point at;

	if (way.across)
		p.next.x1 = HUGE_VALF;
	else
		p.next.y1 = HUGE_VALF;
	at = layout_at(&p);
	p.used = (struct rect){ at.x, at.y, at.x, at.y };
	return p;
}

void layout_include(struct layout *p, struct rect r)
{
	p->used = both(p->used, r);
	p->room = both(p->room, r);
}

void layout_took(struct layout *p, struct rect frame, struct rect control, struct point gap)
{
	struct rect *n = &p->next;

	if (p->way.wraps) {
		const struct rect f = { frame.x0 + 1, frame.y0 + 1, frame.x1 - 1, frame.y1 - 1 };

		if (n->x0 <= f.x1 && f.x0 <= n->x1 && n->y0 <= f.y1 && f.y0 <= n->y1) {
			*n = both(*n, frame);
		} else {
			// It went to a new row.
			n->y0 = frame.y0;
			n->x1 = HUGE_VALF;
			n->y1 = frame.y1;
		}
	} else if (p->way.across) {
		n->y0 = fminf(n->y0, frame.y0);
		n->y1 = fmaxf(n->y1, frame.y1);
	} else {
		n->x0 = fminf(n->x0, frame.x0);
		n->x1 = fmaxf(n->x1, frame.x1);
	}
	if (p->way.across)
		n->x0 = control.x1 + gap.x;
	else
		n->y0 = control.y1 + gap.y;
	layout_include(p, frame);
}

static void include_x(struct layout *p, float x)
{
	p->used.x0 = fminf(p->used.x0, x);
	p->used.x1 = fmaxf(p->used.x1, x);
	p->room.x0 = fminf(p->room.x0, x);
	p->room.x1 = fmaxf(p->room.x1, x);
	p->next.x0 = fminf(p->next.x0, x);
	p->next.x1 = fmaxf(p->next.x1, x);
}

static void include_y(struct layout *p, float y)
{
	p->used.y0 = fminf(p->used.y0, y);
	p->used.y1 = fmaxf(p->used.y1, y);
	p->room.y0 = fminf(p->room.y0, y);
	p->room.y1 = fmaxf(p->room.y1, y);
	p->next.y0 = fminf(p->next.y0, y);
	p->next.y1 = fmaxf(p->next.y1, y);
}

void layout_skip(struct layout *p, float amount)
{
	amount = rounded(amount);
	if (p->way.across) {
		p->next.x0 += amount;
		include_x(p, p->next.x0);
	} else {
		p->next.y0 += amount;
		include_y(p, p->next.y0);
	}
}

void layout_set_most(struct layout *p, bool is_width, float size)
{
	const struct rect r = space_for(p, is_width ? (struct point){ size, 0 } : (struct point){ 0, size });

	if (is_width) {
		p->room.x0 = r.x0;
		p->room.x1 = r.x1;
	} else {
		p->room.y0 = r.y0;
		p->room.y1 = r.y1;
	}
	// Not less than what is taken already.
	p->room = both(p->room, p->used);
	if (is_width) {
		p->next.x0 = p->room.x0;
		p->next.x1 = p->room.x1;
	} else {
		p->next.y0 = p->room.y0;
		p->next.y1 = p->room.y1;
	}
}

void layout_set_least(struct layout *p, bool is_width, float size)
{
	struct rect r;

	if (size <= 0)
		return;
	r = space_for(p, is_width ? (struct point){ size, 0 } : (struct point){ 0, size });
	if (is_width) {
		include_x(p, r.x0);
		include_x(p, r.x1);
	} else {
		include_y(p, r.y0);
		include_y(p, r.y1);
	}
}
