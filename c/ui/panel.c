#include "panel.h"

// Before something with this picture is drawn.
static struct paint begin(struct panel *p, uint32_t picture)
{
	if (p->part_count == 0 || p->parts[p->part_count - 1].picture != picture) {
		if (p->part_count == PANEL_PARTS)
			p->mesh.failed = true;
		else
			p->parts[p->part_count++] = (struct panel_part){ picture, (uint32_t)p->mesh.index_count };
	}
	return (struct paint){ &p->mesh, p->scale };
}

struct paint panel_paint(struct panel *p)
{
	return begin(p, PANEL_COLORS);
}

struct color panel_color(const struct panel *p, enum theme_color color)
{
	return theme_color(color, p->light);
}

void panel_rect(struct panel *p, struct rect r, struct color fill)
{
	const struct paint paint = begin(p, PANEL_COLORS);

	paint_rect(&paint, r, 0, fill);
}

void panel_outline(struct panel *p, struct rect r, float width, struct color color)
{
	const struct paint paint = begin(p, PANEL_COLORS);

	paint_outline_inside(&paint, r, 0, width, color);
}

void panel_picture(struct panel *p, uint32_t picture, struct rect r, struct color tint)
{
	if (picture != PANEL_COLORS) {
		const struct paint paint = begin(p, picture);

		paint_picture(&paint, r, tint);
	}
}

void panel_photo(struct panel *p, uint32_t picture, struct rect r, struct color tint)
{
	if (picture != PANEL_COLORS) {
		const struct paint paint = begin(p, picture);

		paint_photo(&paint, r, tint);
	}
}

static struct text_style style_of(const struct panel *p, const struct panel_text *t)
{
	return (struct text_style){ .family = p->families[t->font], .size = t->size, .color = t->color };
}

struct rect panel_write(struct panel *p, const struct panel_text *t, struct point at, struct point align, const char *s, size_t length)
{
	const struct text_style style = style_of(p, t);
	const struct point size = text_extent(p->text, p->scale, &style, s, length);
	const struct point from = { at.x - align.x * size.x, at.y - align.y * size.y };
	const struct rect area = { from.x, from.y, from.x + size.x, from.y + size.y };
	const struct paint paint = begin(p, PANEL_LETTERS);

	text_draw(p->text, &paint, &style, from, s, length);
	if (p->host.wrote)
		p->host.wrote(p->host.data, area, t->color, s, length);
	return area;
}

bool panel_write_in(struct panel *p, const struct panel_text *t, struct rect r, const char *s, size_t length)
{
	static const char dots[] = "…";
	const struct text_style style = style_of(p, t);
	const struct text_part part = text_fit(p->text, p->scale, &style, s, length, r.x1 - r.x0, TEXT_KEEP_START);
	const struct point at = { r.x0, (r.y0 + r.y1) / 2 };
	const struct point left = { 0, 0.5f };
	const struct rect area = panel_write(p, t, at, left, s + part.from, part.to - part.from);

	if (part.cut)
		panel_write(p, t, (struct point){ area.x1, at.y }, left, dots, sizeof(dots) - 1);
	return part.cut;
}

struct panel_use panel_react(struct panel *p, uint32_t id, struct rect area, uint32_t senses)
{
	return p->host.react(p->host.data, id, area, senses);
}

void panel_tip(struct panel *p, uint32_t id, const char *s, size_t length)
{
	p->host.tip(p->host.data, id, s, length);
}

void panel_menu_item(struct panel *p, const struct menu_item *item, struct rect r, float hover, float active)
{
	struct paint paint = begin(p, PANEL_COLORS);
	struct rect label;

	menu_item_face(&paint, item, r, hover, active, p->light);
	paint = begin(p, PANEL_LETTERS);
	label = menu_item_text(p->text, &paint, item, r, 0, p->light);
	if (p->host.wrote)
		p->host.wrote(p->host.data, label, color_same(item->color, COLOR_NONE) ? theme_color(THEME_TEXT, p->light) : item->color, item->label, item->label_length);
}

float panel_ease(struct panel *p, uint32_t id, enum panel_ease how, bool on)
{
	return p->host.ease(p->host.data, id, how, on);
}

bool panel_mouse_in(struct panel *p, struct rect r)
{
	return p->host.mouse_in(p->host.data, r);
}

float panel_glide(struct panel *p, uint32_t id, float value, float far)
{
	return p->host.glide(p->host.data, id, value, far);
}

bool panel_slide(struct panel *p, uint32_t id, struct rect area, float from, float to, bool across, float *value)
{
	return p->host.slide(p->host.data, id, area, from, to, across, value);
}
