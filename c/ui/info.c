#include "info.h"

#include "marks.h"
#include "player_parts.h"

static const struct point LEFT = { 0, 0.5f };

// Left of the bar.
static struct rect sheet(struct rect r)
{
	return (struct rect){ r.x0, r.y0, r.x1 - 5, r.y1 };
}

struct rect info_color_row(struct rect r)
{
	return (struct rect){ r.x0, r.y0 + 32, sheet(r).x1, r.y0 + 62 };
}

struct rect info_field(struct rect r)
{
	return (struct rect){ r.x0 + 28, r.y0 + 67, sheet(r).x1 - 8, r.y0 + 87 };
}

static struct point place(const struct player_view *v, float x, float y)
{
	return (struct point){ v->r.x0 + x, v->r.y0 + y };
}

static void lines(const struct player_view *v)
{
	static const struct {
		float y;
		float right;
	} rows[] = { { 31, 179 }, { 62, 179 }, { 110, 170 } };
	const struct rect r = v->r;

	panel_rect(v->p, sheet(r), player_gray(v, 0x0f0f0f));
	// There is no more than fits, so the bar is as long as it can be.
	panel_rect(v->p, (struct rect){ r.x1 - 3, r.y0, r.x1, r.y1 - 25 }, player_gray(v, 0x555555));
	for (int i = 0; i < 3; i++)
		panel_rect(v->p, (struct rect){ r.x0 + 10, r.y0 + rows[i].y, r.x0 + rows[i].right, r.y0 + rows[i].y + 1 }, player_color(v, THEME_BG2));
}

static void rating(struct player_view *v, uint32_t stars)
{
	for (uint32_t n = 0; n < INFO_STARS; n++) {
		const struct point at = place(v, 15.75f + (float)n * 16, 15.75f);
		const bool lit = n < stars;
		const struct paint paint = panel_paint(v->p);

		player_react(v, INFO_STAR + n, player_around(at, 16, 20));
		mark_star(&paint, at, lit, player_color(v, lit ? THEME_WHITE : THEME_DIM));
	}
}

static void color(struct player_view *v, const struct info *i)
{
	const struct panel_text style = { PANEL_FONT, 11, player_color(v, THEME_DIM2) };
	const struct point at = place(v, 10, 41);

	if (panel_mouse_in(v->p, info_color_row(v->r))) {
		for (uint32_t n = 0; n < INFO_COLORS; n++) {
			const struct point corner = place(v, 10 + (float)n * 18, 40);
			const struct rect b = { corner.x, corner.y, corner.x + 14, corner.y + 14 };
			const uint32_t id = INFO_COLOR + n;

			player_react(v, id, b);
			player_fill(v, b, 2, n ? i->colors[n] : player_color(v, THEME_BG2));
			if (n == i->color) {
				const struct paint paint = panel_paint(v->p);

				paint_outline_inside(&paint, b, 2, 1.5f, player_color(v, THEME_WHITE));
			}
			panel_tip(v->p, id, i->names[n].s, i->names[n].length);
		}
	} else if (i->color > 0 && i->color < INFO_COLORS) {
		player_fill(v, (struct rect){ at.x, at.y, at.x + 12, at.y + 12 }, 2, i->colors[i->color]);
		panel_write(v->p, &style, place(v, 28, 47), LEFT, i->names[i->color].s, i->names[i->color].length);
	}
}

uint32_t info_show(struct panel *p, struct rect r, const struct info *i)
{
	struct player_view v = { p, r, true, INFO_NOTHING };
	const struct panel_text plain = { PANEL_FONT, 10.5f, player_color(&v, THEME_DIM2) };
	const struct point tags = place(&v, 10, 126);
	const struct rect line = { tags.x, tags.y - 8, sheet(r).x1 - 4, tags.y + 8 };
	struct paint paint;
	float near;

	lines(&v);
	if (!i->loaded)
		return INFO_NOTHING;
	rating(&v, i->rating);
	color(&v, i);
	paint = panel_paint(p);
	mark_bubble(&paint, place(&v, 10, 72), player_color(&v, THEME_DIM));
	// The simple player is too low for them.
	if (i->tags.length && line.y1 <= r.y1 && panel_write_in(p, &plain, line, i->tags.s, i->tags.length)) {
		panel_react(p, INFO_TAGS, line, 0);
		panel_tip(p, INFO_TAGS, i->tags.s, i->tags.length);
	}
	near = panel_ease(p, INFO_TAGS, PANEL_EASE_NEAR, panel_mouse_in(p, sheet(r)));
	if (near > 0) {
		const struct panel_text small = { PANEL_FONT, 10, color_fade(player_color(&v, THEME_OFF), near) };

		panel_write(p, &small, (struct point){ r.x0 + 10, r.y1 - 12 }, LEFT, i->format.s, i->format.length);
	}
	return v.clicked;
}
