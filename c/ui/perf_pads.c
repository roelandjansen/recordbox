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
	// A long name is in smaller letters. (How wide they are goes in steps, so one time may not be enough.)
	style.size *= fminf(fmaxf(room / fmaxf(width, 1), 0.7f), 1);
	while (style.size > 6.3f && panel_width(p, &style, mode, length) > room)
		style.size -= 0.2f;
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

// One of two that share this length.
static float half(float length)
{
	return floorf((length - GAP) / 2);
}

// For `count` pads; two columns of a list show at once, and a bit more than two rows of a grid. What is drawn after this is
// cut off at the edge of the view. Those of HOT CUE (`hot`) are up to a point smaller.
static struct cells cells(const struct player_view *v, enum pads_form form, uint32_t count, bool hot, float *scrolled)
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
		c.h = hot ? floorf((2 * h + 1 - 3 * GAP) / 4) : half(h);
		c.first.y -= scroll(v, true, (float)((count + 3) / 4) * (c.h + GAP) - GAP, h, scrolled);
	} else {
		c.w = hot ? floorf((2 * w + 1 - 3 * GAP) / 4) : half(w);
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

// The control of a pad, and its face, which has the colour `rest`.
static struct panel_use pad_of(const struct player_view *v, uint32_t id, struct rect r, float radius, bool enabled, bool lit, struct color rest)
{
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK);
	const struct color face = color_mix(rest, hovered(rest), enabled ? a.hover : 0);

	player_fill(v, r, radius, color_mix(face, blend(player_color(v, THEME_BG2), face, 0.7f), enabled ? a.press : 0));
	if (lit) {
		const struct paint paint = panel_paint(v->p);

		paint_outline_inside(&paint, r, radius, 1, color_rgb(0x1473eb));
	}
	return a;
}

static struct panel_use pad(const struct player_view *v, uint32_t id, struct rect r, float radius, bool enabled, bool lit)
{
	return pad_of(v, id, r, radius, enabled, lit, player_color(v, THEME_BG1));
}

//
// HOT CUE
//

// It points to the right; `w` below 0: to the left.
static void triangle(const struct player_view *v, struct point at, float w, float h, struct color color)
{
	const struct point points[] = { { at.x + w / 2, at.y }, { at.x - w / 2, at.y - h / 2 }, { at.x - w / 2, at.y + h / 2 } };
	const struct paint paint = panel_paint(v->p);

	paint_polygon(&paint, points, 3, color);
}

// Its time, its comment and the sign of a loop, all left of `right`; `writing`: only its time. Returns whether the comment is too long.
static bool about(const struct player_view *v, const struct hot_pad *c, struct rect r, float right, bool writing)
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
	if (writing)
		return false;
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

// Its cross. `what`: its tip, or NULL. Returns whether the mouse is at it.
static bool delete(struct player_view *v, uint32_t n, struct rect r, const char *what)
{
	const struct point at = { r.x1 - 17, player_middle(r).y };
	const struct panel_use a = player_react(v, PADS_DELETE + n, player_around(at, 14, 14));
	const struct paint paint = panel_paint(v->p);

	mark_cross(&paint, at, 4 - 0.354f, 1, color_mix(player_gray(v, 0x969696), player_color(v, THEME_WHITE), a.hover));
	if (what)
		player_tip(v, PADS_DELETE + n, what);
	return a.hovered || a.held;
}

// The letter of a set one, on its colour.
static void chip(const struct player_view *v, struct rect r, char letter, struct color color)
{
	const float y = roundf(player_middle(r).y - 5.5f);
	const struct rect at = { r.x0 + 10, y, r.x0 + 21, y + 11 };

	panel_rect(v->p, at, color);
	player_write(v, player_middle(at), PANEL_FONT, 9.135f, color_rgb(0), &letter, 1);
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
		chip(v, r, letter, c->color);
		if (about(v, c, r, r.x1 - 26, h->writing == n + 1))
			panel_tip(v->p, PADS_PAD + n, c->comment, c->comment_length);
		other = !h->choose && delete(v, n, r, "Clear a Hot Cue.");
	}
	return a.pressed && h->loaded && !other;
}

struct rect hot_pads_field(struct rect pad, enum pads_form form)
{
	const float y = player_middle(pad).y;
	const struct rect beside = { pad.x0 + 66, y - 8, pad.x1 - 26, y + 8 };

	// Over all of it if comments do not show there, or if the pad is cut off.
	if (form == PADS_GRID || beside.x1 - beside.x0 < 60)
		return (struct rect){ pad.x0 + 2, y - 8, pad.x1 - 2, y + 8 };
	return beside;
}

uint32_t hot_pads_show(struct panel *p, struct rect r, const struct hot_pads *h, float *scrolled)
{
	struct player_view v = { p, r, true, PADS_NOTHING };
	const struct cells c = cells(&v, h->form, HOT_PADS, true, scrolled);
	uint32_t pressed = PADS_NOTHING;

	for (uint32_t i = 0; i < HOT_PADS; i++) {
		const struct rect at = cell(&c, i);

		if (can_see(&c, at) && hot_pad(&v, h, i, at))
			pressed = PADS_PAD + i;
	}
	panel_cut(p, NULL);
	return v.clicked ? v.clicked : pressed;
}

//
// Pads with a text
//

// Eight that do not scroll and fill the place, or as many as there are.
static struct cells label_cells(const struct player_view *v, const struct label_pads *l, float *scrolled)
{
	const struct rect r = v->r;
	struct cells c;

	if (l->page) {
		const float w = r.x1 - r.x0;
		const float h = r.y1 - r.y0;

		c = (struct cells){ l->form, r, { r.x0, r.y0 }, floorf(w), floorf((h - 7 * GAP) / 8) };
		if (l->form == PADS_GRID) {
			c.w = floorf((w - 3 * GAP) / 4);
			c.h = half(h);
		} else if (l->form == PADS_LIST) {
			c.w = half(w);
			c.h = floorf((h - 3 * GAP) / 4);
		}
		panel_cut(v->p, &c.view);
		return c;
	}
	return cells(v, l->form, l->count, false, scrolled);
}

static void label(const struct player_view *v, const struct label_pad *l, float size, struct point at, struct color color)
{
	const char *second = memchr(l->label, '\n', l->length);
	const size_t first = second ? (size_t)(second - l->label) : l->length;

	if (second) {
		at.y -= size * 0.55f;
		player_write(v, (struct point){ at.x, at.y + size * 1.1f }, PANEL_FONT, size, color, second + 1, l->length - first - 1);
	}
	player_write(v, at, PANEL_FONT, size, color, l->label, first);
}

// For a hot cue: as it shows for HOT CUE, but for what is known of it.
static void label_cue(const struct player_view *v, const struct label_pad *l, float size, struct rect r, bool enabled)
{
	const float y = player_middle(r).y;
	const struct panel_text style = { PANEL_FONT, 10.7f, player_gray(v, 0xf4f4f4) };

	if (l->set) {
		chip(v, r, l->cue, l->color);
		panel_write(v->p, &style, (struct point){ r.x0 + 31, y }, LEFT, l->label, l->length);
	} else {
		player_write(v, (struct point){ r.x0 + 15.5f, y }, PANEL_FONT, size, player_gray(v, enabled ? 0x646464 : 0x323232), &l->cue, 1);
	}
}

uint32_t label_pads_show(struct panel *p, struct rect r, const struct label_pads *l, float *scrolled)
{
	const struct player_view v = { p, r, false, PADS_NOTHING };
	const struct cells c = label_cells(&v, l, scrolled);
	uint32_t pressed = PADS_NOTHING;

	for (uint32_t i = 0; i < l->count; i++) {
		const struct label_pad *one = &l->pads[i];
		const struct rect at = cell(&c, i);
		const bool enabled = l->loaded && !one->off;
		const struct point middle = player_middle(at);
		const struct color rest = player_color(&v, THEME_BG1);
		const struct color color = enabled ? player_color(&v, THEME_WHITE) : player_gray(&v, 0x323232);

		if (!can_see(&c, at))
			continue;
		if (!one->label) {
			panel_rect(p, at, rest);
			continue;
		}
		if (pad_of(&v, PADS_PAD + i, at, 0, enabled, one->lit, one->held ? blend(player_color(&v, THEME_BG2), rest, 0.7f) : rest).pressed && enabled)
			pressed = PADS_PAD + i;
		if (one->edge && !one->lit)
			panel_outline(p, at, 1, player_gray(&v, 0x4b4b4b));
		if (one->cue) {
			label_cue(&v, one, l->size, at, enabled);
			continue;
		}
		if (one->arrow) {
			const float side = one->arrow > 0 ? 1 : -1;

			triangle(&v, (struct point){ middle.x + side * 22, middle.y }, side * 6.4f, 7.2f, enabled ? color_rgb(0xe62828) : player_gray(&v, 0x323232));
		}
		label(&v, one, l->size, middle, color);
		if (one->corner) {
			const struct panel_text style = { PANEL_FONT, l->size, color };

			panel_write(p, &style, (struct point){ at.x1 - 5, at.y1 - 7 }, (struct point){ 1, 0.5f }, one->corner, one->corner_length);
		}
	}
	panel_cut(p, NULL);
	return pressed;
}

//
// BEAT JUMP
//

// The arrows are red, or orange while a loop runs, and blue while they are pressed. Returns whether it was.
static bool arrow(const struct player_view *v, const struct jump_pads *j, uint32_t n, struct rect r, float x)
{
	const struct color blue = color_rgb(0x0178d7);
	const struct panel_use a = pad(v, PADS_PAD + n, r, 0, j->loaded, false);
	const struct color rest = color_rgb(j->looping ? 0xe0641b : 0xe62828);
	const struct color color = !j->loaded ? player_gray(v, 0x323232) : j->held == n + 1 ? blue : color_mix(rest, blue, a.press);
	const struct point at = { r.x0 + x, player_middle(r).y };

	triangle(v, at, n % 2 ? 6.4f : -6.4f, 7.2f, color);
	return a.pressed && j->loaded;
}

// The length is over the gap between its arrows.
static uint32_t jump(const struct player_view *v, const struct jump_pads *j, uint32_t n, struct rect r)
{
	static const char *const labels[JUMP_PADS] = { "FINE", "1/8", "1/4", "1/2", "1", "2", "4", "8", "16", "32", "64", "128" };
	const bool grid = j->form == PADS_GRID;
	const float w = r.x1 - r.x0;
	const float one = half(w);
	const struct panel_text style = { PANEL_FONT, 10.44f, j->loaded ? player_color(v, THEME_WHITE) : player_gray(v, 0x323232) };
	const char *text = labels[n];
	const float width = panel_width(v->p, &style, text, strlen(text)) + (grid ? 6 : 2);
	const struct point middle = { roundf(player_middle(r).x), player_middle(r).y };
	uint32_t pressed = PADS_NOTHING;

	for (uint32_t i = 0; i < 2; i++) {
		const float x = r.x0 + (float)i * (one + GAP);

		if (arrow(v, j, 2 * n + i, (struct rect){ x, r.y0, x + one, r.y1 }, floorf(w / 4)))
			pressed = PADS_PAD + 2 * n + i;
	}
	panel_rect(v->p, player_around(middle, width, grid ? 16 : 10), player_color(v, THEME_BG1));
	player_write(v, middle, style.font, style.size, style.color, text, strlen(text));
	return pressed;
}

uint32_t jump_pads_show(struct panel *p, struct rect r, const struct jump_pads *j, float *scrolled)
{
	const struct player_view v = { p, r, false, PADS_NOTHING };
	const bool grid = j->form == PADS_GRID;
	const struct cells c = grid ? (struct cells){ PADS_GRID, r, { r.x0, r.y0 }, half(r.x1 - r.x0), half(r.y1 - r.y0) } :
		cells(&v, j->form, JUMP_PADS, false, scrolled);
	uint32_t pressed = PADS_NOTHING;

	panel_cut(p, &c.view);
	for (uint32_t i = 0; i < (grid ? 4 : JUMP_PADS); i++) {
		const uint32_t n = grid ? j->first + i : i;
		const float x = r.x0 + (float)(i % 2) * (c.w + GAP);
		const float y = r.y0 + (float)(i / 2) * (c.h + GAP);
		const struct rect at = grid ? (struct rect){ x, y, x + c.w, y + c.h } : cell(&c, i);
		uint32_t used;

		if (n >= JUMP_PADS || !can_see(&c, at))
			continue;
		used = jump(&v, j, n, at);
		if (used)
			pressed = used;
	}
	panel_cut(p, NULL);
	return pressed;
}

//
// MEMORY CUE
//

// Its time and its comment. Returns whether the comment is too long.
static bool memory_text(const struct player_view *v, const struct hot_pad *c, struct rect r)
{
	const struct panel_text style = { PANEL_FONT, 10.7f, player_gray(v, 0xf4f4f4) };
	const long long ms = c->start > 0 ? llround(c->start * 1000) : 0;
	const float y = player_middle(r).y;
	char time[48];
	float x;

	snprintf(time, sizeof(time), "%02lld:%02lld:%03lld", ms / 60000, ms / 1000 % 60, ms % 1000);
	x = panel_write(v->p, &style, (struct point){ r.x0 + 26, y }, LEFT, time, strlen(time)).x1 + 8;
	return c->comment_length && panel_write_in(v->p, &style, (struct rect){ x, y - 7, r.x1 - 26, y + 7 }, c->comment, c->comment_length);
}

uint32_t memory_pads_show(struct panel *p, struct rect r, const struct memory_pads *m, float *scrolled)
{
	struct player_view v = { p, r, true, PADS_NOTHING };
	const struct cells c = cells(&v, m->form, m->count, false, scrolled);
	uint32_t pressed = PADS_NOTHING;

	for (uint32_t i = 0; i < m->count; i++) {
		const struct hot_pad *one = &m->pads[i];
		const struct rect at = cell(&c, i);
		struct panel_use a;

		if (!can_see(&c, at))
			continue;
		if (!one->set) {
			player_fill(&v, at, 2, player_color(&v, THEME_BG1));
			continue;
		}
		a = pad(&v, PADS_PAD + i, at, 2, true, false);
		triangle(&v, (struct point){ at.x0 + 14, player_middle(at).y }, 7, 8, one->loop ? player_color(&v, THEME_LOOP) : one->color);
		if (memory_text(&v, one, at))
			panel_tip(p, PADS_PAD + i, one->comment, one->comment_length);
		if (!delete(&v, i, at, NULL) && a.pressed)
			pressed = PADS_PAD + i;
	}
	panel_cut(p, NULL);
	return v.clicked ? v.clicked : pressed;
}

//
// Below the pads
//

uint32_t pads_pages_show(struct panel *p, struct rect r, bool back, bool on, const char *what, size_t length, bool tips)
{
	struct player_view v = { p, r, tips, PADS_NOTHING };
	const struct color rest = player_color(&v, THEME_BG1);

	for (uint32_t i = 0; i < 2; i++) {
		const bool enabled = i ? on : back;
		const float x = r.x0 + (float)i * 26;
		const struct rect at = { x, r.y0, x + 24, r.y0 + 18 };
		const struct panel_use a = panel_react(p, PADS_BACK + i, at, REACT_CLICK);
		struct paint paint;

		panel_rect(p, at, color_mix(rest, hovered(rest), enabled ? a.hover : 0));
		paint = panel_paint(p);
		mark_chevron(&paint, player_middle(at), 1.1f, i ? 1 : -1, player_gray(&v, enabled ? 0x646464 : 0x323232));
		if (tips)
			panel_tip(p, PADS_BACK + i, what, length);
		if (a.clicked && enabled)
			v.clicked = PADS_BACK + i;
	}
	return v.clicked;
}

static void cog(const struct player_view *v, struct point at, struct color color)
{
	const struct paint paint = panel_paint(v->p);

	paint_disc(&paint, at, 4.2f, COLOR_NONE, 2.2f, color);
	for (int i = 0; i < 8; i++) {
		const float turn = (float)i * 0.785398163f;
		const struct point d = { cosf(turn), sinf(turn) };

		paint_straight(&paint, (struct point){ at.x + d.x * 4.6f, at.y + d.y * 4.6f }, (struct point){ at.x + d.x * 7, at.y + d.y * 7 }, 2, color);
	}
}

uint32_t pads_keys_show(struct panel *p, struct rect r, bool right, bool editing, char cue, bool tips)
{
	struct player_view v = { p, r, tips, PADS_NOTHING };
	const struct rect edit = right ? (struct rect){ r.x1 - 20, r.y0, r.x1, r.y1 } : (struct rect){ r.x0, r.y0, r.x0 + 20, r.y1 };
	const struct rect list = right ? (struct rect){ r.x0, r.y0, r.x0 + 35, r.y1 } : (struct rect){ r.x1 - 35, r.y0, r.x1, r.y1 };
	const float y = player_middle(r).y;
	const struct panel_text style = { PANEL_FONT_BOLD, 10, player_color(&v, THEME_WHITE) };
	const struct color rest = player_gray(&v, 0x282828);
	struct panel_use a;
	struct paint paint;

	player_react(&v, PADS_EDIT, edit);
	cog(&v, player_middle(edit), editing ? color_rgb(0x007de1) : style.color);
	player_tip(&v, PADS_EDIT, "KEYBOARD Edit button:\nSet or select a Hot Cue to use in a KEYBOARD function.\n"
		"If you click a Hot Cue already set, you can use it in a KEYBOARD function.");

	a = player_react(&v, PADS_CUE, list);
	player_fill(&v, list, 2, color_mix(rest, hovered(rest), a.hover));
	panel_write(p, &style, (struct point){ list.x0 + 5, y }, LEFT, cue ? &cue : "---", cue ? 1 : 3);
	paint = panel_paint(p);
	mark_arrow_down(&paint, (struct point){ list.x1 - 8, y + 0.5f }, 0.8f, style.color);
	player_tip(&v, PADS_CUE, "Select a Hot Cue used in a KEYBOARD function.\n"
		"If no Hot Cues are displayed, click a KEYBOARD Edit button to set a Hot Cue.");
	return v.clicked;
}

// A sign without a face, lighter under the mouse. Its colour, when it can be clicked.
static struct color sign(struct player_view *v, uint32_t id, struct rect r, const char *what)
{
	const struct panel_use a = player_react(v, id, r);

	player_tip(v, id, what);
	return color_mix(player_gray(v, 0x969696), player_color(v, THEME_WHITE), a.hover);
}

static void shift(struct player_view *v, uint32_t id, struct rect r, float way, const char *what)
{
	const struct color color = sign(v, id, r, what);

	triangle(v, player_middle(r), way * 6, 8, color);
}

// Its two controls are `first` and the one after it. `what`: their tips.
static void value(struct player_view *v, uint32_t first, struct rect r, const struct pads_value *l, const char *const what[2])
{
	const struct color gray = player_gray(v, 0x969696);

	r.y0 += 1;
	r.y1 = r.y0 + 16;
	panel_rect(v->p, r, player_gray(v, 0x282828));
	player_write(v, player_middle(r), PANEL_FONT, 10.44f, gray, l->text, l->length);
	for (uint32_t i = 0; i < 2; i++) {
		const struct rect at = { i ? r.x1 - 21 : r.x0, r.y0, i ? r.x1 : r.x0 + 21, r.y1 };
		const bool enabled = i ? l->more : l->less;
		const uint32_t before = v->clicked;
		const struct color color = sign(v, first + i, at, what[i]);
		const struct paint paint = panel_paint(v->p);

		mark_chevron(&paint, player_middle(at), 0.9f, i ? 1 : -1, enabled ? color : player_gray(v, 0x424242));
		if (!enabled)
			v->clicked = before;
	}
}

uint32_t slicer_row_show(struct panel *p, struct rect r, const struct slicer_row *s, bool tips)
{
	static const char *const lengths[] = { "Shrink the Slicer range (beat length).", "Expand the Slicer range (beat length)." };
	static const char *const rolls[] = { "Shorten the roll.", "Lengthen the roll." };
	struct player_view v = { p, r, tips, PADS_NOTHING };
	const struct rect loop = { r.x0, r.y0, r.x0 + 24, r.y1 };
	const struct point at = { player_middle(loop).x + 1, player_middle(loop).y };
	const struct color color = s->looping ? color_rgb(0x007de1) : player_gray(&v, 0x969696);
	const float left = at.x - 5.5f;
	const struct paint paint = panel_paint(p);

	player_react(&v, PADS_LOOP, loop);
	// A ring with an arrow in a gap.
	paint_outline(&paint, player_around(at, 11, 7), 2.5f, 1.8f, color);
	panel_rect(p, player_around((struct point){ left, at.y + 0.5f }, 4, 4), player_color(&v, THEME_BG2));
	triangle(&v, (struct point){ left, at.y - 0.5f }, 5, 6, color);
	player_tip(&v, PADS_LOOP, "Slicer Loop:\nFix the position of Slicer for Loop playback.");

	shift(&v, PADS_SHIFT_BACK, (struct rect){ r.x0 + 29, r.y0, r.x0 + 45, r.y1 }, -1, "Shift range of the Slicer backward.");
	shift(&v, PADS_SHIFT_ON, (struct rect){ r.x0 + 50, r.y0, r.x0 + 66, r.y1 }, 1, "Shift range of the Slicer forward.");
	value(&v, PADS_SHORTER, (struct rect){ r.x0 + 71, r.y0, r.x0 + 132, r.y1 }, &s->length, lengths);
	value(&v, PADS_ROLL_SHORTER, (struct rect){ r.x0 + 133, r.y0, r.x0 + 194, r.y1 }, &s->roll, rolls);
	return v.clicked;
}

uint32_t censor_row_show(struct panel *p, struct rect r, bool tips)
{
	struct player_view v = { p, r, tips, PADS_NOTHING };

	shift(&v, PADS_BACK, (struct rect){ r.x0, r.y0, r.x0 + 30, r.y1 }, -1, "To the start of the region before.");
	shift(&v, PADS_ON, (struct rect){ r.x0 + 35, r.y0, r.x0 + 65, r.y1 }, 1, "To the start of the next region.");
	for (uint32_t i = 0; i < 2; i++) {
		const float x = r.x0 + (i ? 95 : 70);
		const struct rect at = { x, r.y0, x + 24, r.y1 };
		const struct color color = sign(&v, PADS_SHORTER + i, at, i ? "Lengthen the beat of TRANS or V.BRAKE in this region." : "Shorten the beat of TRANS or V.BRAKE in this region.");
		const struct paint paint = panel_paint(p);

		mark_chevron(&paint, player_middle(at), 0.9f, i ? 1 : -1, color);
	}
	return v.clicked;
}
