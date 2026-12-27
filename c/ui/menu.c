#include "menu.h"

#include <math.h>
#include <string.h>

#include "theme.h"

static bool holds(struct rect r, struct point p)
{
	return r.x0 <= p.x && p.x <= r.x1 && r.y0 <= p.y && p.y <= r.y1;
}

// The mouse is over the panel at `level`, or over one that it opened.
static bool over_panels(const struct menu *m, uint32_t level, struct point p)
{
	for (uint32_t i = level; i < m->count; i++) {
		if (holds(m->panels[i].area, p))
			return true;
	}
	return false;
}

static void open_panel(struct menu *m, uint32_t level, uint64_t id, struct point at)
{
	m->panels[level] = (struct menu_panel){ .id = id, .area = { at.x, at.y, at.x, at.y } };
	m->count = level + 1;
	if (level == 0)
		m->chosen = false;
}

void menu_title(struct menu *m, uint64_t id, struct rect title, bool clicked, bool hovered, float margin, float gap,
	const struct menu_mouse *mouse)
{
	const bool open = m->count > 0 && m->panels[0].id == id;

	if ((clicked && open) || mouse->escape) {
		m->count = 0;
	} else if (clicked || (hovered && m->count > 0)) {
		// Its first item is right under the title.
		struct point at = { title.x0 - margin, title.y1 + gap };

		if (m->count > 0) {
			const struct rect a = m->panels[0].area;

			if (at.y + (a.y1 - a.y0) > mouse->screen.y1)
				at.y = mouse->screen.y1 - (a.y1 - a.y0) - (title.y1 - title.y0);
			if (at.x + (a.x1 - a.x0) > mouse->screen.x1)
				at.x = mouse->screen.x1 - (a.x1 - a.x0);
		}
		open_panel(m, 0, id, at);
	} else if (open && mouse->pressed && mouse->left_down && mouse->has_at && !over_panels(m, 0, mouse->at)) {
		m->count = 0;
	}
}

void menu_right(struct menu *m, uint64_t id, bool hovered, bool right_clicked, const struct menu_mouse *mouse)
{
	if (!mouse->has_at || over_panels(m, 0, mouse->at))
		return;
	if (hovered && right_clicked)
		open_panel(m, 0, id, mouse->at);
	else if ((m->count > 0 && mouse->pressed && m->panels[0].id == id) || (hovered && mouse->left_down))
		m->count = 0;
}

// Whether the mouse gets to the area if it goes on this way.
static bool on_its_way(struct rect r, struct point from, struct point way)
{
	float first = -HUGE_VALF;
	float last = HUGE_VALF;

	if (way.x != 0) {
		const float a = (r.x0 - from.x) / way.x;
		const float b = (r.x1 - from.x) / way.x;

		first = fmaxf(first, fminf(a, b));
		last = fminf(last, fmaxf(a, b));
	}
	if (way.y != 0) {
		const float a = (r.y0 - from.y) / way.y;
		const float b = (r.y1 - from.y) / way.y;

		first = fmaxf(first, fminf(a, b));
		last = fminf(last, fmaxf(a, b));
	}
	return last >= 0 && first <= last;
}

bool menu_item_opens(struct menu *m, uint32_t level, uint64_t id, struct rect item, bool hovered, bool inside, float margin, float gap,
	const struct menu_mouse *mouse)
{
	const uint32_t beside = level + 1;
	const bool any = beside < m->count;
	const bool open = any && m->panels[beside].id == id;

	if (level >= m->count || beside >= MENU_PANELS)
		return false;
	if (any && mouse->moving && mouse->over && on_its_way(m->panels[beside].area, mouse->at, mouse->direction))
		return true;
	if (!open && hovered)
		open_panel(m, beside, id, (struct point){ m->panels[level].area.x1 + gap, item.y0 - margin });
	else if (open && inside && !hovered && !(mouse->over && over_panels(m, beside, mouse->at)))
		m->count = beside;
	return false;
}

const struct menu_panel *menu_panel(const struct menu *m, uint32_t level, uint64_t id)
{
	return level < m->count && m->panels[level].id == id ? &m->panels[level] : NULL;
}

void menu_drawn(struct menu *m, uint32_t level, struct rect area)
{
	if (level < m->count)
		m->panels[level].area = area;
}

void menu_end(struct menu *m, const struct menu_mouse *mouse)
{
	if (m->chosen || mouse->escape)
		m->count = 0;
	m->chosen = false;
}

//
// Items
//

static const char ARROW[] = "\u23f5";

struct texts {
	struct text_style label;
	struct text_style end;		// what is at the right: the arrow or the key
	const char *end_text;
	size_t end_length;
	struct point label_size;
	struct point end_size;
};

static struct texts measure(struct text *t, float scale, const struct menu_item *item, float room, bool light)
{
	struct texts x = { 0 };

	x.end = (struct text_style){ .family = item->family, .size = theme_size(THEME_TEXT_BODY), .color = theme_color(THEME_TEXT, light) };
	x.label = x.end;
	if (!color_same(item->color, COLOR_NONE))
		x.label.color = item->color;
	x.end_text = item->arrow ? ARROW : item->key;
	x.end_length = item->arrow ? sizeof(ARROW) - 1 : item->key_length;
	if (x.end_length > 0)
		x.end_size = text_extent(t, scale, &x.end, x.end_text, x.end_length);
	if (room > 0) {
		x.label.wrap = room - 2 * item->pad.x;
		// (No room is kept for an arrow, as in egui.)
		if (!item->arrow && x.end_length > 0)
			x.label.wrap -= item->gap + x.end_size.x;
		x.label.wrap = fmaxf(x.label.wrap, 1);
	}
	x.label_size = text_extent(t, scale, &x.label, item->label, item->label_length);
	return x;
}

struct point menu_item_size(struct text *t, float scale, const struct menu_item *item, float room)
{
	const struct texts x = measure(t, scale, item, room, false);
	const float end = x.end_length > 0 ? item->gap + x.end_size.x : 0;

	return (struct point){
		x.label_size.x + end + 2 * item->pad.x,
		fmaxf(fmaxf(x.label_size.y, x.end_size.y) + 2 * item->pad.y, item->min_height),
	};
}

void menu_item_face(const struct paint *p, const struct menu_item *item, struct rect r, float hovered, float pressed, bool light)
{
	const struct color blue = theme_color(THEME_BLUE, light);
	// It grows a little under the mouse.
	const float more = hovered + (1 - hovered) * pressed;
	const struct rect grown = { r.x0 - more, r.y0 - more, r.x1 + more, r.y1 + more };
	struct color fill = item->open ? theme_color(THEME_MENU_OPEN, light) : COLOR_NONE;

	fill = color_mix(color_mix(fill, theme_color(THEME_HOVER, light), hovered), blue, pressed);
	if (item->selected)
		fill = blue;
	if (!color_same(fill, COLOR_NONE))
		paint_rect(p, grown, hovered * (1 - pressed) >= 0.5f ? 3 : 2, fill);
}

struct rect menu_item_text(struct text *t, const struct paint *p, const struct menu_item *item, struct rect r, float room, bool light)
{
	const struct texts x = measure(t, p->scale, item, room, light);
	const float middle = (r.y0 + r.y1) / 2;
	const struct point label = { r.x0 + item->pad.x, middle - x.label_size.y / 2 };

	text_draw(t, p, &x.label, label, item->label, item->label_length);
	if (x.end_length > 0)
		text_draw(t, p, &x.end, (struct point){ r.x1 - item->pad.x - x.end_size.x, middle - x.end_size.y / 2 }, x.end_text, x.end_length);
	return (struct rect){ label.x, label.y, label.x + x.label_size.x, label.y + x.label_size.y };
}
