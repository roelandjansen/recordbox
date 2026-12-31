#include "filter.h"

#include "marks.h"

uint32_t filter_stars_show(struct panel *p, struct rect r, uint32_t rating)
{
	uint32_t clicked = 0, under = 0;
	float lit = 0;

	for (uint32_t i = 1; i <= FILTER_STARS; i++) {
		const float x = r.x0 + 0.5f + 13 * (float)(i - 1);
		const struct panel_use use = panel_react(p, i, (struct rect){ x, r.y0, x + 13, r.y1 }, REACT_CLICK);

		if (use.clicked)
			clicked = i;
		if (use.hovered)
			under = i;
		lit = use.hover > lit ? use.hover : lit;
	}

	const struct paint paint = panel_paint(p);
	const struct color white = panel_color(p, THEME_WHITE), dim = panel_color(p, THEME_DIM);

	// Those that a click would give light up.
	for (uint32_t i = 1; i <= FILTER_STARS; i++)
		mark_star(&paint, (struct point){ r.x0 + 7 + 13 * (float)(i - 1), (r.y0 + r.y1) / 2 }, i <= rating, i <= rating ? white : color_mix(dim, white, i <= under ? lit : 0));
	return clicked;
}

uint32_t filter_colors_show(struct panel *p, struct rect r, const struct filter_colors *f)
{
	const float y = (r.y0 + r.y1) / 2;
	uint32_t clicked = 0;
	bool all = true;

	for (uint32_t i = 0; i < FILTER_COLORS; i++)
		all = all && !f->chosen[i];
	for (uint32_t i = 0; i < FILTER_COLORS; i++) {
		const float x = r.x0 + 19 * (float)i;
		const struct rect a = { x, y - 7, x + 14, y + 7 };
		const struct panel_use use = panel_react(p, i + 1, a, REACT_CLICK);
		const float strong = all || f->chosen[i] ? 1 : 0.35f + 0.4f * use.hover;
		const struct paint paint = panel_paint(p);

		paint_rect(&paint, (struct rect){ a.x0 + 2, a.y0 + 2, a.x1 - 2, a.y1 - 2 }, 1, color_dim(f->colors[i], strong));
		if (f->chosen[i] || use.hover > 0)
			paint_outline_inside(&paint, a, 2, 1.2f, color_dim(panel_color(p, THEME_WHITE), f->chosen[i] ? 1 : 0.5f * use.hover));
		if (f->names[i].length)
			panel_tip(p, i + 1, f->names[i].text, f->names[i].length);
		if (use.clicked)
			clicked = i + 1;
	}
	return clicked;
}
