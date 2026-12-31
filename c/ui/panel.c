#include "panel.h"

#include <math.h>

static bool same_place(struct rect a, struct rect b)
{
	return a.x0 == b.x0 && a.y0 == b.y0 && a.x1 == b.x1 && a.y1 == b.y1;
}

// Whether what is drawn now goes on with the last part.
static bool goes_on(const struct panel *p, uint32_t picture)
{
	const struct panel_part *last = p->part_count ? &p->parts[p->part_count - 1] : NULL;

	return last && last->picture == picture && last->cut == p->cut && (!p->cut || same_place(last->inside, p->inside));
}

// Before something with this picture is drawn.
static struct paint begin(struct panel *p, uint32_t picture)
{
	if (!goes_on(p, picture)) {
		if (p->part_count == PANEL_PARTS)
			p->mesh.failed = true;
		else
			p->parts[p->part_count++] = (struct panel_part){ picture, (uint32_t)p->mesh.index_count, p->cut, p->inside };
	}
	return (struct paint){ &p->mesh, p->scale };
}

void panel_cut(struct panel *p, const struct rect *r)
{
	p->cut = r;
	p->inside = r ? *r : (struct rect){ 0 };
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

void panel_photo_part(struct panel *p, uint32_t picture, struct rect r, struct rect whole, struct color tint)
{
	if (picture != PANEL_COLORS) {
		const struct paint paint = begin(p, picture);

		paint_photo_part(&paint, r, whole, tint);
	}
}

void panel_photo(struct panel *p, uint32_t picture, struct rect r, struct color tint)
{
	panel_photo_part(p, picture, r, r, tint);
}

static struct text_style style_of(const struct panel *p, const struct panel_text *t)
{
	return (struct text_style){ .family = p->families[t->font], .size = t->size, .color = t->color };
}

struct rect panel_write_spaced(struct panel *p, const struct panel_text *t, float spacing, struct point at, struct point align, const char *s, size_t length)
{
	struct text_style style = style_of(p, t);
	struct point size;
	struct point from;
	struct rect area;
	struct paint paint;

	style.spacing = spacing;
	size = text_extent(p->text, p->scale, &style, s, length);
	from = (struct point){ at.x - align.x * size.x, at.y - align.y * size.y };
	area = (struct rect){ from.x, from.y, from.x + size.x, from.y + size.y };
	paint = begin(p, PANEL_LETTERS);
	text_draw(p->text, &paint, &style, from, s, length);
	if (p->host.wrote)
		p->host.wrote(p->host.data, area, t->color, s, length);
	return area;
}

struct rect panel_write(struct panel *p, const struct panel_text *t, struct point at, struct point align, const char *s, size_t length)
{
	return panel_write_spaced(p, t, 0, at, align, s, length);
}

float panel_width(struct panel *p, const struct panel_text *t, const char *s, size_t length)
{
	const struct text_style style = style_of(p, t);

	return text_extent(p->text, p->scale, &style, s, length).x;
}

struct point panel_size(struct panel *p, const struct panel_text *t, const char *s, size_t length)
{
	const struct text_style style = style_of(p, t);

	return text_extent(p->text, p->scale, &style, s, length);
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

bool panel_write_lines(struct panel *p, const struct panel_text *t, struct rect r, const char *s, size_t length)
{
	struct text_style style = style_of(p, t);
	struct point size;
	struct point from;
	struct paint paint;

	style.wrap = r.x1 - r.x0;
	size = text_extent(p->text, p->scale, &style, s, length);
	if (size.y > r.y1 - r.y0)
		return panel_write_in(p, t, r, s, length);
	from = (struct point){ r.x0, (r.y0 + r.y1) / 2 - size.y / 2 };
	paint = begin(p, PANEL_LETTERS);
	text_draw(p->text, &paint, &style, from, s, length);
	if (p->host.wrote)
		p->host.wrote(p->host.data, (struct rect){ from.x, from.y, from.x + size.x, from.y + size.y }, t->color, s, length);
	return false;
}

struct panel_use panel_react(struct panel *p, uint32_t id, struct rect area, uint32_t senses)
{
	if (p->cut) {
		area.x0 = fmaxf(area.x0, p->inside.x0);
		area.y0 = fmaxf(area.y0, p->inside.y0);
		area.x1 = fminf(area.x1, p->inside.x1);
		area.y1 = fminf(area.y1, p->inside.y1);
		if (area.x0 >= area.x1 || area.y0 >= area.y1)
			return (struct panel_use){ 0 };
	}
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

static struct label_style label_of(const struct panel *p, bool bold, float height, struct color color)
{
	return (struct label_style){ .family = p->families[bold ? PANEL_FONT_BOLD : PANEL_FONT], .height = height, .bold = bold, .color = color };
}

struct point panel_label_size(struct panel *p, bool bold, float height, const char *s, size_t length)
{
	const struct label_style style = label_of(p, bold, height, COLOR_NONE);

	return label_extent(p->text, p->scale, &style, s, length);
}

struct rect panel_label(struct panel *p, bool bold, float height, struct color color, struct rect box, enum label_place place, const char *s, size_t length)
{
	const struct label_style style = label_of(p, bold, height, color);
	const struct paint paint = begin(p, PANEL_LETTERS);
	const struct rect area = label_draw(p->text, &paint, &style, box, place, s, length);

	if (p->host.wrote)
		p->host.wrote(p->host.data, area, color, s, length);
	return area;
}
