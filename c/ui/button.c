#include "button.h"

#include <math.h>

static struct text_style style_of(const struct caption *c, float room)
{
	return (struct text_style){ .family = c->family, .size = c->size, .wrap = room, .color = c->color, .raised = c->raised };
}

static struct point extent(struct text *t, float scale, const struct caption *c, float room)
{
	const struct text_style style = style_of(c, room);

	return text_extent(t, scale, &style, c->s, c->length);
}

static struct rect draw(struct text *t, const struct paint *p, const struct caption *c, struct point at, struct point size, float room)
{
	const struct text_style style = style_of(c, room);

	text_draw(t, p, &style, at, c->s, c->length);
	return (struct rect){ at.x, at.y, at.x + size.x, at.y + size.y };
}

// The room for the caption when `taken` of all is for other things.
static float room_beside(float room, float taken)
{
	return room > 0 ? fmaxf(room - taken, 1) : 0;
}

//
// Buttons
//

struct point button_size(struct text *t, float scale, const struct button *b, float room)
{
	const struct point size = extent(t, scale, &b->caption, room_beside(room, 2 * b->pad.x));

	return (struct point){ fmaxf(size.x + 2 * b->pad.x, b->least.x), fmaxf(size.y + 2 * b->pad.y, b->least.y) };
}

// Where something of this size starts between a and b: k is 0 at a, 0.5 in the middle and 1 at b. It is rounded as by
// egui, which matters when a text is half way between two pixels.
static float place(float a, float b, float size, float k)
{
	return roundf(((1 - k) * a + k * b - k * size) * 32.0f) / 32.0f;
}

struct rect button_caption(struct text *t, const struct paint *p, const struct button *b, struct rect r, float room)
{
	const float left = room_beside(room, 2 * b->pad.x);
	const struct point size = extent(t, p->scale, &b->caption, left);
	const struct point at = {
		place(r.x0 + b->pad.x, r.x1 - b->pad.x, size.x, b->align.x),
		place(r.y0 + b->pad.y, r.y1 - b->pad.y, size.y, b->align.y),
	};

	return draw(t, p, &b->caption, at, size, left);
}

//
// To tick
//

struct point tick_size(struct text *t, float scale, const struct tick *k, float room)
{
	struct point size = { k->box, k->box };

	if (k->caption.length > 0) {
		const struct point words = extent(t, scale, &k->caption, room_beside(room, k->box + k->gap));

		size.x = fmaxf(k->box + k->gap + words.x, k->least.x);
		size.y = fmaxf(k->box, words.y);
	}
	// (Without a caption it is as wide as high.)
	return (struct point){ fmaxf(size.x, k->least.y), fmaxf(size.y, k->least.y) };
}

static struct mark mark_mix(struct mark a, struct mark b, float k)
{
	if (k <= 0)
		return a;
	if (k >= 1)
		return b;
	return (struct mark){ a.width + k * (b.width - a.width), color_mix(a.color, b.color, k) };
}

void tick_face(const struct paint *p, const struct tick *k, struct rect r, const struct faces *f, const struct marks *m)
{
	const struct point middle = { r.x0 + k->box / 2, (r.y0 + r.y1) / 2 };
	const struct mark mark = mark_mix(mark_mix(m->rest, m->over, f->hovered), m->down, f->pressed);
	const float half = k->mark / 2;
	const struct rect in = { middle.x - half, middle.y - half, middle.x + half, middle.y + half };
	const struct rect box = { middle.x - k->box / 2, middle.y - k->box / 2, middle.x + k->box / 2, middle.y + k->box / 2 };

	if (k->round) {
		const struct face face = control_face_now(f);

		paint_disc(p, middle, k->box / 2 + face.grow, face.fill, face.edge_width, face.edge);
		if (k->state == TICK_ON)
			paint_circle(p, middle, k->mark / 3, mark.color);
		return;
	}
	control_face(p, box, f);
	if (k->state == TICK_ON) {
		const struct point hook[3] = { { in.x0, middle.y }, { middle.x, in.y1 }, { in.x1, in.y0 } };

		paint_line(p, hook, 3, mark.width, mark.color);
	} else if (k->state == TICK_PARTLY) {
		paint_straight(p, (struct point){ in.x0, middle.y }, (struct point){ in.x1, middle.y }, mark.width, mark.color);
	}
}

struct rect tick_caption(struct text *t, const struct paint *p, const struct tick *k, struct rect r, float room)
{
	const float left = room_beside(room, k->box + k->gap);
	const struct point size = extent(t, p->scale, &k->caption, left);
	const struct point at = { r.x0 + k->box + k->gap, (r.y0 + r.y1) / 2 - size.y / 2 };

	if (k->caption.length == 0)
		return (struct rect){ 0, 0, 0, 0 };
	return draw(t, p, &k->caption, at, size, left);
}
