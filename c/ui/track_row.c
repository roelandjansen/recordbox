#include "track_row.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

#define FULL_TURN 6.28318530718f
#define STATUS 30			// the width of each half of the status
#define STAR 16				// from one to the next one
#define FIRST_STAR 14
#define EDGE 3				// of a cell, where nothing shows

static struct point from(struct point at, float x, float y)
{
	return (struct point){ at.x + x, at.y + y };
}

static struct rect box(struct point at, float x0, float y0, float x1, float y1)
{
	return (struct rect){ at.x + x0, at.y + y0, at.x + x1, at.y + y1 };
}

//
// The signs of the attributes. `o` is their left top.
//

// Of EDIT, 14 x 12: two bars and a pen.
static void sign_edited(const struct paint *p, struct point o, struct color c)
{
	static const struct point parts[4][4] = {
		{ { 13, 15 }, { 9, 11 }, { 15, 5 }, { 19, 9 } },
		{ { 12, 3 }, { 14, 3 }, { 14, 4.029f }, { 12, 5.979f } },
		{ { 8, 1 }, { 10, 1 }, { 10, 8 }, { 8, 10 } },
		{ { 12, 16 }, { 8, 16 }, { 8, 12 } },
	};
	const float k = 0.75f;

	paint_rect(p, box(o, 0, 0, 2 * k, 16 * k), 0, c);
	paint_rect(p, box(o, 4 * k, 4 * k, 6 * k, 12 * k), 0, c);
	for (int i = 0; i < 4; i++) {
		struct point points[4];
		const size_t count = i < 3 ? 4 : 3;

		for (size_t n = 0; n < count; n++)
			points[n] = from(o, parts[i][n].x * k, parts[i][n].y * k);
		paint_polygon(p, points, count, c);
	}
}

// An arrow, 10 x 9.
static void sign_once(const struct paint *p, struct point o, struct color c)
{
	paint_polygon(p, (struct point[]){ from(o, 5.195f, 0), from(o, 9.996f, 4.5f), from(o, 5.195f, 8.996f) }, 3, c);
	paint_rect(p, box(o, 0, 4, 5.2f, 5), 0, c);
}

// A loop with an arrow, 12 x 8.
static void sign_loop(const struct paint *p, struct point o, struct color c)
{
	paint_outline(p, box(o, 3, 1.5f, 10.8f, 6.4f), 1.4f, 1.4f, c);
	paint_polygon(p, (struct point[]){ from(o, 3.05f, 0.87f), from(o, 5.7f, 4.93f), from(o, 0.4f, 4.93f) }, 3, c);
}

//
// The signs of the state. `at` is their middle.
//

static void sign_unsupported(const struct paint *p, struct point at)
{
	const struct color c = theme_color(THEME_CAUTION_TX, false);

	paint_disc(p, at, 5, COLOR_NONE, 1.5f, c);
	paint_straight(p, from(at, -3.5f, 3.5f), from(at, 3.5f, -3.5f), 1.5f, c);
}

static void sign_missing(const struct paint *p, struct point at, struct color white)
{
	paint_polygon(p, (struct point[]){ from(at, 0, -5.5f), from(at, 6, 5), from(at, -6, 5) }, 3, theme_color(THEME_CAUTION_TX, false));
	paint_straight(p, from(at, 0, -2.2f), from(at, 0, 1.6f), 1.5f, white);
	paint_circle(p, from(at, 0, 3.4f), 0.9f, white);
}

// A sheet with a tick over its corner, 13 across.
static void sign_tagged(const struct paint *p, struct point at, struct color c, struct color lines)
{
	paint_rect(p, box(at, -6, -6, 3, 4), 0, c);
	for (int i = 0; i < 3; i++) {
		const float y = -3.5f + 2.2f * (float)i;

		paint_straight(p, from(at, -4.2f, y), from(at, 1.2f, y), 1, lines);
	}
	paint_line(p, (struct point[]){ from(at, -1.5f, 2), from(at, 1.2f, 5), from(at, 6.5f, -1) }, 3, 1.8f, c);
}

static void sign_lock(const struct paint *p, struct point at, struct color c, struct color back)
{
	const struct point o = from(at, -4, -5);

	paint_rect(p, box(o, 1.5f, 0, 6.5f, 6), 2.5f, c);
	paint_rect(p, box(o, 2.7f, 1.2f, 5.3f, 6), 1.3f, back);
	paint_rect(p, box(o, 0, 4, 8, 10), 0, c);
	paint_rect(p, box(o, 3.5f, 6, 4.5f, 8), 0, back);
}

// A part of a ring. Both angles go around as a clock does, from the right.
static void arc(const struct paint *p, struct point at, float start, float sweep, float width, struct color c)
{
	struct point points[25];

	for (int i = 0; i < 25; i++) {
		const float angle = start + sweep * (float)i / 24;

		points[i] = from(at, cosf(angle) * 4.6f, sinf(angle) * 4.6f);
	}
	paint_line(p, points, 25, width, c);
}

//
// The status: the attributes at the left, the state at the right
//

struct tips {
	char text[256];
	size_t length;
};

// Each has its own line.
static void tell(struct tips *t, const char *what)
{
	const size_t length = strlen(what), first = t->length ? 1 : 0;

	if (t->length + first + length > sizeof(t->text))
		return;
	if (first)
		t->text[t->length++] = '\n';
	memcpy(t->text + t->length, what, length);
	t->length += length;
}

static void attributes_show(struct panel *p, struct rect r, const struct track_status *s, struct tips *tips)
{
	const struct color c = color_rgb(0x959595);
	const float middle = (r.x0 + r.x1) / 2;
	const struct paint paint = panel_paint(p);
	struct point at = { middle - 5.5f, (r.y0 + r.y1) / 2 };

	if (s->edited) {
		at.x = s->sampler ? r.x0 + 0.5f : middle - 7;
		sign_edited(&paint, from(at, 0, -6), c);
		tell(tips, s->stem ? "Stem track exported from another track." : "Tracks created in EDIT mode.");
		at.x += 16;
	}
	if (s->sampler == TRACK_ONCE) {
		sign_once(&paint, from(at, 0, -4.5f), c);
		tell(tips, "Sampler (Oneshot)");
	} else if (s->sampler == TRACK_LOOP) {
		sign_loop(&paint, from(at, 0, -4), c);
		tell(tips, "Sampler (Loop)");
	}
}

static void analyzing_show(struct panel *p, struct rect r, const struct track_status *s)
{
	const struct panel_text style = { PANEL_FONT, 8, panel_color(p, THEME_DIM2) };
	const struct point at = { r.x0 + 7, (r.y0 + r.y1) / 2 };
	const struct paint paint = panel_paint(p);
	char text[16];

	arc(&paint, at, 0, FULL_TURN, 1.4f, theme_gray(0x4a4a4a, p->light));
	arc(&paint, at, s->turn, FULL_TURN * (0.15f + 0.85f * s->progress), 1.6f, panel_color(p, THEME_BLUE));
	snprintf(text, sizeof(text), "%d%%", (int)(s->progress * 100));
	panel_write(p, &style, from(at, 6, 0), (struct point){ 0, 0.5f }, text, strlen(text));
}

static void state_show(struct panel *p, struct rect r, const struct track_status *s, struct tips *tips)
{
	static const char *const what[] = {
		[TRACK_UNSUPPORTED] = "File format not supported", [TRACK_MISSING] = "File is missing", [TRACK_LOADED] = "Track loaded",
		[TRACK_LOADED_DECK] = "Track loaded", [TRACK_ANALYZING] = "Now Analyzing", [TRACK_TAGGED] = "Track exists in the Tag List",
		[TRACK_CUED] = "Track has Hot Cue/Memory Cue",
	};
	const struct color white = panel_color(p, THEME_WHITE);
	const bool paired = s->analysis == TRACK_LOCKED || s->analysis == TRACK_ANALYZED;
	const struct point at = { r.x0 + (paired ? 21.5f : 14.5f), (r.y0 + r.y1) / 2 };
	const struct paint paint = panel_paint(p);

	switch (s->state) {
	case TRACK_AT_REST:
		return;
	case TRACK_UNSUPPORTED:
		sign_unsupported(&paint, at);
		break;
	case TRACK_MISSING:
		sign_missing(&paint, at, white);
		break;
	case TRACK_LOADED:
		paint_polygon(&paint, (struct point[]){ from(at, -3.5f, -4), from(at, -3.5f, 4), from(at, 3.5f, 0) }, 3, white);
		break;
	case TRACK_LOADED_DECK: {
		const struct panel_text style = { PANEL_FONT_BOLD, 10.5f, white };
		const char digit = (char)('0' + s->deck % 10);

		panel_write(p, &style, at, (struct point){ 0.5f, 0.5f }, &digit, 1);
		break;
	}
	case TRACK_ANALYZING:
		analyzing_show(p, r, s);
		break;
	case TRACK_TAGGED:
		sign_tagged(&paint, at, theme_gray(0xa0a0a0, p->light), theme_gray(0x000000, p->light));
		break;
	case TRACK_CUED: {
		// Smaller beside another sign: at full size its end would not fit.
		const struct panel_text style = { PANEL_FONT, paired ? 7.8f : 10.2f, panel_color(p, THEME_DIM) };

		panel_write(p, &style, (struct point){ r.x0 + (paired ? 13 : 4), at.y + 0.6f }, (struct point){ 0, 0.5f }, "CUE", 3);
	}
	}
	tell(tips, what[s->state]);
}

static void analysis_show(struct panel *p, struct rect r, const struct track_status *s, struct tips *tips)
{
	const struct point at = { r.x0 + (s->state ? 7.5f : 14.5f), (r.y0 + r.y1) / 2 - 0.5f };
	const struct color gray = theme_gray(0x787878, p->light);
	const struct paint paint = panel_paint(p);

	// The ring of the progress is there.
	if (s->state == TRACK_ANALYZING)
		return;
	if (s->analysis == TRACK_LOCKED) {
		sign_lock(&paint, at, panel_color(p, THEME_DIM), panel_color(p, THEME_BG));
		tell(tips, "Analysis locked");
	} else if (s->analysis == TRACK_ANALYZED) {
		mark_star(&paint, at, true, panel_color(p, THEME_WHITE));
	} else if (s->analysis == TRACK_NOT_ANALYZED && !s->state) {
		paint_disc(&paint, at, 4.6f, COLOR_NONE, 1.3f, gray);
		paint_circle(&paint, at, 1.2f, gray);
		tell(tips, "Track is not analyzed");
	}
}

static void status_show(struct panel *p, struct rect r, const struct track_status *s, struct tips *tips)
{
	const struct rect left = { r.x0, r.y0, r.x0 + STATUS, r.y1 };
	const struct rect right = { fmaxf(r.x1 - STATUS, left.x1), r.y0, r.x1, r.y1 };
	const struct color line = panel_color(p, THEME_BG);

	panel_cut(p, &r);
	panel_rect(p, (struct rect){ left.x1 - 1, r.y0, left.x1, r.y1 }, line);
	panel_rect(p, (struct rect){ right.x0 - 1, r.y0, right.x0, r.y1 }, line);
	panel_cut(p, &left);
	attributes_show(p, left, s, tips);
	panel_cut(p, &right);
	state_show(p, right, s, tips);
	analysis_show(p, right, s, tips);
	panel_cut(p, NULL);
}

//
// The other cells
//

static struct point button_place(struct rect cell)
{
	return (struct point){ cell.x0 + 10, (cell.y0 + cell.y1) / 2 };
}

static void button_show(struct panel *p, struct rect cell, uint32_t id, const struct track_row *t)
{
	const struct point at = button_place(cell);
	const struct rect r = player_around(at, 13, 13);
	const float shows = panel_ease(p, id, PANEL_EASE_NEAR, t->plays || panel_mouse_in(p, cell));
	const struct color c = color_fade(panel_color(p, THEME_WHITE), shows);
	struct paint paint;

	if (shows <= 0)
		return;
	paint = panel_paint(p);
	paint_circle(&paint, at, 6.5f, color_fade((struct color){ .a = 190 }, shows));
	paint_disc(&paint, at, 5.8f, COLOR_NONE, 1, c);
	if (t->plays)
		paint_rect(&paint, player_around(at, 4.2f, 4.2f), 0, c);
	else
		paint_polygon(&paint, (struct point[]){ from(at, -1.8f, -3), from(at, 3.2f, 0), from(at, -1.8f, 3) }, 3, c);
	if (t->tips && panel_mouse_in(p, r)) {
		static const char what[] = "Preview : Play/Stop";

		panel_react(p, id, r, 0);
		panel_tip(p, id, what, sizeof(what) - 1);
	}
}

static void artwork_show(struct panel *p, struct rect r, const struct track_row *t)
{
	const struct rect in = { r.x0, r.y0 + 0.5f, r.x1, r.y1 - 0.5f };
	const float w = in.x1 - in.x0, h = in.y1 - in.y0;

	if (t->no_artwork) {
		// The top of a disc of 49.
		const struct rect inside = { r.x0, r.y0, r.x1 - 1, r.y1 };
		struct paint paint;

		panel_cut(p, &inside);
		paint = panel_paint(p);
		paint_circle(&paint, (struct point){ (r.x0 + r.x1) / 2 - 0.5f, r.y0 + 26.5f }, 24.5f, theme_gray(t->odd ? 0x242424 : 0x1e1e1e, p->light));
	}
	if (t->picture != PANEL_COLORS) {
		const struct rect inside = { r.x0 + EDGE, r.y0, r.x1 - EDGE, r.y1 };

		panel_cut(p, &inside);
		if (t->whole)
			panel_photo(p, t->picture, player_around(player_middle(in), fminf(w, h), fminf(w, h)), t->tint);
		else
			panel_photo_part(p, t->picture, in, (struct rect){ in.x0, in.y0, in.x1, in.y0 + fmaxf(w, h) }, t->tint);
	}
	panel_cut(p, NULL);
}

static void stars_show(struct panel *p, struct rect r, uint32_t count)
{
	const struct rect inside = { r.x0 + EDGE, r.y0, r.x1 - EDGE, r.y1 };
	struct paint paint;

	panel_cut(p, &inside);
	paint = panel_paint(p);
	for (uint32_t i = 0; i < 5; i++)
		mark_star(&paint, (struct point){ r.x0 + FIRST_STAR + STAR * (float)i, (r.y0 + r.y1) / 2 }, i < count, panel_color(p, THEME_TEXT));
	panel_cut(p, NULL);
}

static void color_show(struct panel *p, struct rect r, struct color c)
{
	const struct rect inside = { r.x0 + EDGE, r.y0, r.x1 - EDGE, r.y1 };
	struct paint paint;

	if (!c.a)
		return;
	panel_cut(p, &inside);
	paint = panel_paint(p);
	paint_rect(&paint, player_around(player_middle(r), 12, 8), 1, c);
	panel_cut(p, NULL);
}

static void text_show(struct panel *p, struct rect r, const struct track_cell *cell, const struct panel_text *style)
{
	const struct fx_text s = cell->text;
	const float left = r.x0 + (cell->kind == TRACK_ORDER ? 5.5f : 5), right = r.x1 - EDGE;

	if (!s.length || right <= left)
		return;
	// Numbers can use all of their column.
	if (cell->kind == TRACK_NUMBER && panel_width(p, style, s.text, s.length) <= r.x1 - 4.5f - r.x0)
		panel_write(p, style, (struct point){ r.x1 - 4.5f, (r.y0 + r.y1) / 2 }, (struct point){ 1, 0.5f }, s.text, s.length);
	else
		panel_write_in(p, style, (struct rect){ left, r.y0, right, r.y1 }, s.text, s.length);
}

//
// All of it: the grounds, signs and lines first, and then the texts, since each change between them is a part of the panel
//

static void sign_cell_show(struct panel *p, struct rect r, uint32_t i, const struct track_row *t)
{
	const struct track_cell *cell = &t->cells[i];
	struct tips tips = { .length = 0 };
	struct fx_text tip = cell->tip;

	switch (cell->kind) {
	case TRACK_FITS:
		panel_rect(p, (struct rect){ r.x0, r.y0 + 1, r.x1 - 1, r.y1 - 1 }, color_rgb(0x00ff00));
		break;
	case TRACK_STATUS:
		status_show(p, r, &t->status, &tips);
		tip = (struct fx_text){ tips.text, tips.length };
		break;
	case TRACK_ARTWORK:
		artwork_show(p, r, t);
		break;
	case TRACK_STARS:
		stars_show(p, r, t->stars);
		break;
	case TRACK_COLOR:
		color_show(p, r, t->color);
		break;
	default:
		break;
	}
	if (t->tips && tip.length && panel_mouse_in(p, r)) {
		panel_react(p, i + 1, r, 0);
		panel_tip(p, i + 1, tip.text, tip.length);
	}
}

void track_row_show(struct panel *p, struct rect r, const struct track_row *t)
{
	const struct panel_text style = { t->font, t->size, t->missing ? theme_color(THEME_CAUTION_TX, false) : panel_color(p, THEME_TEXT) };
	const struct panel_text black = { t->font, t->size, color_rgb(0x000000) };
	float x = r.x0;

	panel_rect(p, r, t->ground);
	if (t->edge)
		panel_outline(p, r, 1, color_rgb(0x27567a));
	for (uint32_t i = 0; i < t->count; i++) {
		const struct rect cell = { x, r.y0, x + t->cells[i].width, r.y1 };

		sign_cell_show(p, cell, i, t);
		x = cell.x1;
		if (t->lines)
			panel_rect(p, (struct rect){ x - 1, r.y0, x, r.y1 }, panel_color(p, THEME_SCROLL));
	}
	x = r.x0;
	for (uint32_t i = 0; i < t->count; i++) {
		const struct rect cell = { x, r.y0, x + t->cells[i].width, r.y1 };

		if (t->cells[i].kind == TRACK_ARTWORK && t->button)
			button_show(p, cell, i + 1, t);
		text_show(p, cell, &t->cells[i], t->cells[i].kind == TRACK_FITS ? &black : &style);
		x = cell.x1;
	}
}

uint32_t track_stars_at(struct rect cell, float x)
{
	return (uint32_t)fminf(fmaxf(floorf((x - cell.x0 - 6) / STAR) + 1, 0), 5);
}

bool track_button_at(struct rect cell, struct point at)
{
	const struct point middle = button_place(cell);

	return fabsf(at.x - middle.x) <= 8.5f && fabsf(at.y - middle.y) <= 8.5f;
}
