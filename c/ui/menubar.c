#include "menubar.h"

#include <math.h>

// The first title starts where the text of the row below does.
#define LEFT 9.0f
#define GAP 2.0f
#define PAD 7.0f
#define HEIGHT 18.0f

static struct menu_item item_of(const struct panel *p, const struct menubar_title *title)
{
	return (struct menu_item){
		.label = title->s,
		.label_length = title->length,
		.family = p->families[PANEL_FONT],
		.size = theme_size(THEME_TEXT_BODY),
		.pad = { PAD, 0 },
		.min_height = HEIGHT,
	};
}

// As egui, which places things at 1/32 of a point.
static struct point size_of(struct panel *p, const struct menu_item *item)
{
	const struct point size = menu_item_size(p->text, p->scale, item, 0);

	return (struct point){ roundf(size.x * 32) / 32, roundf(size.y * 32) / 32 };
}

void menubar_show(struct panel *p, struct rect r, const struct menubar_title *titles, uint32_t n)
{
	const struct menu_item item = item_of(p, &titles[n]);
	const struct point size = size_of(p, &item);
	float x = r.x0 + LEFT;
	struct rect area;
	struct panel_use a;

	for (uint32_t i = 0; i < n; i++) {
		const struct menu_item before = item_of(p, &titles[i]);

		x += size_of(p, &before).x + GAP;
	}
	area = (struct rect){ x, r.y0, x + size.x, r.y0 + size.y };
	a = panel_react(p, n + 1, area, REACT_CLICK);
	panel_menu_item(p, &item, area, a.hover, a.active);
}
