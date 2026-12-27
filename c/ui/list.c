#include "list.h"

void list_open(struct list *l, uint64_t id)
{
	l->open = id;
}

void list_toggle(struct list *l, uint64_t id)
{
	l->open = l->open == id ? 0 : id;
}

void list_close(struct list *l)
{
	l->open = 0;
}

bool list_is_open(const struct list *l, uint64_t id)
{
	return id != 0 && l->open == id;
}

bool list_fits_below(float top, float field_height, float height, struct rect screen)
{
	return top + field_height + height < screen.y1;
}

static bool clicked_elsewhere(const struct list_input *in, const struct list_part *part)
{
	const struct rect r = part->area;
	const struct point p = in->at;

	if (!in->clicked || !in->has_at || part->under_mouse)
		return false;
	return !(r.x0 <= p.x && p.x <= r.x1 && r.y0 <= p.y && p.y <= r.y1);
}

void list_end(struct list *l, const struct list_input *in)
{
	const bool elsewhere = clicked_elsewhere(in, &in->field) && (!in->stays || clicked_elsewhere(in, &in->list));

	if (in->escape || elsewhere)
		list_close(l);
}
