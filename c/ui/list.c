#include "list.h"

// How many of the open lists stay when one that is in `around` opens or closes.
static uint32_t level_in(const struct list *l, uint64_t around)
{
	for (uint32_t i = 0; around != 0 && i < l->count; i++) {
		if (l->open[i] == around)
			return i + 1;
	}
	return 0;
}

void list_open(struct list *l, uint64_t around, uint64_t id)
{
	const uint32_t level = level_in(l, around);

	if (level >= LIST_LEVELS)
		return;
	l->open[level] = id;
	l->count = level + 1;
}

void list_toggle(struct list *l, uint64_t around, uint64_t id)
{
	if (list_is_open(l, id))
		list_close(l, id);
	else
		list_open(l, around, id);
}

void list_close(struct list *l, uint64_t id)
{
	const uint32_t level = level_in(l, id);

	if (level > 0)
		l->count = level - 1;
}

void list_close_all(struct list *l)
{
	l->count = 0;
}

bool list_is_open(const struct list *l, uint64_t id)
{
	return level_in(l, id) > 0;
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

void list_end(struct list *l, uint64_t id, const struct list_input *in)
{
	const bool beside = clicked_elsewhere(in, &in->list);
	const bool elsewhere = clicked_elsewhere(in, &in->field) && (!in->stays || beside);
	const bool kept = l->keep;

	// The one around this one, if there is one, ends after it.
	l->keep = level_in(l, id) > 1 && (kept || in->escape || (in->clicked && !beside));
	if (!kept && (in->escape || elsewhere))
		list_close(l, id);
}
