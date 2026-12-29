#include "perf_pads.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

// How wide the place of the scroll bar is.
#define BAR 5.0f

#define GAP 2.0f

static const struct point LEFT = { 0, 0.5f };

// As the eye sees it, `t` of the way from a to b.
static uint8_t between(uint8_t a, uint8_t b, float t)
{
	return (uint8_t)roundf((float)a + ((float)b - (float)a) * t);
}

static struct color blend(struct color a, struct color b, float t)
{
	return (struct color){ between(a.r, b.r, t), between(a.g, b.g, t), between(a.b, b.b, t), 255 };
}

static struct color hovered(struct color c)
{
	return blend(c, color_rgb(0xffffff), 0.1f);
}

bool pads_mode_show(struct panel *p, struct rect r, const char *mode, size_t length, bool tips)
{
	struct player_view v = { p, r, tips, PADS_NOTHING };
	const struct color rest = player_gray(&v, 0x282828);
	const struct panel_use a = player_react(&v, PADS_MODE, r);
	const float y = player_middle(r).y;
	struct panel_text style = { PANEL_FONT_BOLD, 8.7f, player_color(&v, THEME_WHITE) };
	const float room = r.x1 - r.x0 - 25;
	const float width = panel_width(p, &style, mode, length);
	struct paint paint;

	player_fill(&v, r, 2, color_mix(rest, hovered(rest), a.hover));
	// A long name is in smaller letters.
	style.size *= fminf(fmaxf(room / fmaxf(width, 1), 0.7f), 1);
	panel_write(p, &style, (struct point){ r.x0 + 7.5f, y }, LEFT, mode, length);
	paint = panel_paint(p);
	mark_arrow_down(&paint, (struct point){ r.x1 - 8.5f, y + 0.5f }, 1.35f, style.color);
	player_tip(&v, PADS_MODE, "Displays the PAD mode.");
	return a.clicked;
}

//
// Pads that scroll
//

struct cells {
	enum pads_form form;
	struct rect view;		// where they show
	struct point first;		// the corner of the first one
	float w;
	float h;
};

// The bar: dragged, or clicked beside its thumb, which moves it by one view. The wheel works anywhere on the pads.
// `length` is that of all pads, and `shown` how much of it shows. Returns how far they are moved, in whole points.
static float scroll(const struct player_view *v, bool down, float length, float shown, float *scrolled)
{
	const struct rect r = v->r;
	const float over = length - shown;
	const float full = down ? r.y1 - r.y0 : r.x1 - r.x0;
	const float start = down ? r.y0 : r.x0;
	const float thumb = fmaxf(full * shown / length, 12);
	const struct rect bar = down ? (struct rect){ r.x1 - BAR - 2, r.y0 - 2, r.x1 + 2, r.y1 + 2 } : (struct rect){ r.x0 - 2, r.y1 - BAR - 2, r.x1 + 2, r.y1 + 2 };
	const struct point wheel = v->p->wheel;
	struct panel_use a;
	float at = *scrolled;
	float from;

	if (over <= 0.5f) {
		*scrolled = 0;
		return 0;
	}
	a = panel_react(v->p, PADS_BAR, bar, REACT_CLICK | REACT_DRAG);
	from = at * (full - thumb);
	if (a.dragged) {
		at += (down ? a.moved.y : a.moved.x) / fmaxf(full - thumb, 1);
	} else if (a.clicked && a.has_at) {
		const float mouse = (down ? a.at.y : a.at.x) - start;

		if (mouse < from)
			at -= shown / over;
		else if (mouse > from + thumb)
			at += shown / over;
	}
	if (panel_mouse_in(v->p, r))
		at -= (fabsf(wheel.x) > fabsf(wheel.y) ? wheel.x : wheel.y) / over;
	at = fminf(fmaxf(at, 0), 1);
	*scrolled = at;

	from = start + at * (full - thumb);
	panel_rect(v->p, down ? (struct rect){ r.x1 - 2, r.y0, r.x1, r.y1 } : (struct rect){ r.x0, r.y1 - 2, r.x1, r.y1 }, player_gray(v, 0x323232));
	panel_rect(v->p, down ? (struct rect){ r.x1 - 3, from, r.x1, from + thumb } : (struct rect){ from, r.y1 - 3, from + thumb, r.y1 }, player_gray(v, 0x555555));
	return roundf(at * over);
}

// For `count` pads; two columns of a list show at once, and a bit more than two rows of a grid. What is drawn after this is
// cut off at the edge of the view.
static struct cells cells(const struct player_view *v, enum pads_form form, uint32_t count, float *scrolled)
{
	const struct rect r = v->r;
	const bool down = form != PADS_LIST;
	struct cells c = { form, { r.x0, r.y0, r.x1 - (down ? BAR : 0), r.y1 - (down ? 0 : BAR) }, { r.x0, r.y0 }, 0, 0 };
	const float w = c.view.x1 - c.view.x0;
	const float h = c.view.y1 - c.view.y0;

	if (form == PADS_COLUMN) {
		c.w = floorf(w);
		c.h = 19;
		c.first.y -= scroll(v, true, (float)count * (c.h + GAP) - GAP, h, scrolled);
	} else if (form == PADS_GRID) {
		c.w = floorf((w - 3 * GAP) / 4);
		c.h = floorf((2 * h + 1 - 3 * GAP) / 4);
		c.first.y -= scroll(v, true, (float)((count + 3) / 4) * (c.h + GAP) - GAP, h, scrolled);
	} else {
		c.w = floorf((2 * w + 1 - 3 * GAP) / 4);
		c.h = floorf((h - 3 * GAP) / 4);
		c.first.x -= scroll(v, false, (float)((count + 3) / 4) * (c.w + GAP) - GAP, w, scrolled);
	}
	panel_cut(v->p, &c.view);
	return c;
}

static struct rect cell(const struct cells *c, uint32_t n)
{
	const uint32_t column = c->form == PADS_COLUMN ? 0 : c->form == PADS_GRID ? n % 4 : n / 4;
	const uint32_t row = c->form == PADS_COLUMN ? n : c->form == PADS_GRID ? n / 4 : n % 4;
	const float x = c->first.x + (float)column * (c->w + GAP);
	const float y = c->first.y + (float)row * (c->h + GAP);

	return (struct rect){ x, y, x + c->w, y + c->h };
}

static bool can_see(const struct cells *c, struct rect r)
{
	return r.x1 > c->view.x0 && r.x0 < c->view.x1 && r.y1 > c->view.y0 && r.y0 < c->view.y1;
}

// The control of a pad, and its face.
static struct panel_use pad(const struct player_view *v, uint32_t id, struct rect r, float radius, bool enabled, bool lit)
{
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK);
	const struct color rest = player_color(v, THEME_BG1);
	const struct color face = color_mix(rest, hovered(rest), enabled ? a.hover : 0);

	player_fill(v, r, radius, color_mix(face, blend(player_color(v, THEME_BG2), face, 0.7f), enabled ? a.press : 0));
	if (lit) {
		const struct paint paint = panel_paint(v->p);

		paint_outline_inside(&paint, r, radius, 1, color_rgb(0x1473eb));
	}
	return a;
}

//
// HOT CUE
//

// Its time, its comment and the sign of a loop, all left of `right`. Returns whether the comment is too long.
static bool about(const struct player_view *v, const struct hot_pad *c, struct rect r, float right)
{
	const struct panel_text style = { PANEL_FONT, 10.7f, player_gray(v, 0xf4f4f4) };
	const long long seconds = c->start > 0 ? (long long)floor(c->start) : 0;
	const float y = player_middle(r).y;
	const float end = right - (c->loop ? 15 : 0);
	char time[48];
	float x;
	bool cut = false;

	snprintf(time, sizeof(time), "%02lld:%02lld", seconds / 60, seconds % 60);
	x = fmaxf(panel_write(v->p, &style, (struct point){ r.x0 + 31, y }, LEFT, time, strlen(time)).x1, r.x0 + 60) + 7;
	if (c->comment_length) {
		const float width = panel_width(v->p, &style, c->comment, c->comment_length);

		cut = x + width > end;
		if (cut)
			panel_write_in(v->p, &style, (struct rect){ x, y - 7, end, y + 7 }, c->comment, c->comment_length);
		else
			panel_write(v->p, &style, (struct point){ x, y }, LEFT, c->comment, c->comment_length);
		x = cut ? right - 11 : x + width + 4;
	}
	if (c->loop) {
		const struct paint paint = panel_paint(v->p);

		paint_outline_inside(&paint, (struct rect){ x, y - 3.3f, x + 11, y + 3.3f }, 3, 1.4f, player_color(v, THEME_LOOP));
	}
	return cut;
}

// Its cross. Returns whether the mouse is at it.
static bool delete(struct player_view *v, uint32_t n, struct rect r)
{
	const struct point at = { r.x1 - 17, player_middle(r).y };
	const struct panel_use a = player_react(v, PADS_DELETE + n, player_around(at, 14, 14));
	const struct paint paint = panel_paint(v->p);

	mark_cross(&paint, at, 4 - 0.354f, 1, color_mix(player_gray(v, 0x969696), player_color(v, THEME_WHITE), a.hover));
	player_tip(v, PADS_DELETE + n, "Clear a Hot Cue.");
	return a.hovered || a.held;
}

// Returns whether it was pressed.
static bool hot_pad(struct player_view *v, const struct hot_pads *h, uint32_t n, struct rect r)
{
	const struct hot_pad *c = &h->pads[n];
	const bool grid = h->form == PADS_GRID;
	const float size = grid ? 13.05f : 10.44f;
	const struct point middle = player_middle(r);
	const char letter = (char)('A' + n);
	const struct panel_use a = pad(v, PADS_PAD + n, r, 2, h->loaded, h->choose && c->set && h->chosen == n + 1);
	bool other = false;

	if (!c->set) {
		player_write(v, grid ? middle : (struct point){ r.x0 + 15.5f, middle.y }, PANEL_FONT, size, player_gray(v, 0x646464), &letter, 1);
	} else if (grid) {
		panel_rect(v->p, player_around(middle, 15, 15), c->color);
		player_write(v, middle, PANEL_FONT, size, color_rgb(0), &letter, 1);
	} else {
		const float y = roundf(middle.y - 5.5f);
		const struct rect chip = { r.x0 + 10, y, r.x0 + 21, y + 11 };

		panel_rect(v->p, chip, c->color);
		player_write(v, player_middle(chip), PANEL_FONT, 9.135f, color_rgb(0), &letter, 1);
		if (about(v, c, r, r.x1 - 26))
			panel_tip(v->p, PADS_PAD + n, c->comment, c->comment_length);
		other = !h->choose && delete(v, n, r);
	}
	return a.pressed && h->loaded && !other;
}

uint32_t hot_pads_show(struct panel *p, struct rect r, const struct hot_pads *h, float *scrolled)
{
	struct player_view v = { p, r, true, PADS_NOTHING };
	const struct cells c = cells(&v, h->form, HOT_PADS, scrolled);
	uint32_t pressed = PADS_NOTHING;

	for (uint32_t i = 0; i < HOT_PADS; i++) {
		const struct rect at = cell(&c, i);

		if (can_see(&c, at) && hot_pad(&v, h, i, at))
			pressed = PADS_PAD + i;
	}
	panel_cut(p, NULL);
	return v.clicked ? v.clicked : pressed;
}
