#include "platter.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

#define FONT(height) ((height) / 1.1172f)	// for a height with that of its longest letters
#define TAU 6.28318531f

static const struct point LEFT = { 0, 0.5f };
static const struct point RIGHT = { 1, 0.5f };

static struct rect box(const struct player_view *v, float x, float y, float w, float h)
{
	return (struct rect){ v->r.x0 + x, v->r.y0 + y, v->r.x0 + x + w, v->r.y0 + y + h };
}

static struct color white(const struct player_view *v)
{
	return player_color(v, THEME_WHITE);
}

// Lights up under the mouse, but not while it is on.
static void face(struct player_view *v, uint32_t id, struct rect r, float radius, bool on, struct color lit)
{
	const struct color rest = player_color(v, THEME_BTN);
	const struct panel_use a = player_react(v, id, r);
	const float hover = panel_ease(v->p, id, PANEL_EASE_HOVER, a.hovered && !on);

	player_fill(v, r, radius, on ? lit : color_mix(rest, player_lighter(rest), hover));
}

static void words(const struct player_view *v, struct rect r, float size, const char *s)
{
	player_write(v, player_middle(r), PANEL_FONT_BOLD, size, white(v), s, strlen(s));
}

// One that stays on.
static void flat(struct player_view *v, uint32_t id, struct rect r, bool on, const char *label, const char *what)
{
	face(v, id, r, 2, on, player_color(v, THEME_BLUE));
	words(v, r, 8.5f, label);
	player_tip(v, id, what);
}

//
// Loops
//

// The big one at the top.
static void loop(struct player_view *v, uint32_t id, const struct loop_box *b, float size, const char *s, size_t length, const char *what)
{
	const struct rect r = box(v, 0, 0, 68, 32);

	face(v, id, r, 0, b->looping, player_color(v, THEME_LOOP));
	player_write(v, player_middle(r), PANEL_FONT_BOLD, size, white(v), s, length);
	player_tip(v, id, what);
}

uint32_t loop_box_show(struct panel *p, struct rect r, const struct loop_box *b)
{
	struct player_view v = { p, r, true, LOOP_BOX_NOTHING };
	const struct rect left = box(&v, 0, 33.5f, 33, 33.5f);
	const struct rect right = box(&v, 35, 33.5f, 33, 33.5f);
	const struct rect manual = box(&v, 35, 69, 33, 18);

	if (b->manual) {
		loop(&v, LOOP_BOX_RELOOP, b, 9, b->looping ? "EXIT" : "RELOOP", b->looping ? 4 : 6, "Reloop/Exit");
		face(&v, LOOP_BOX_IN, left, 0, false, COLOR_NONE);
		words(&v, left, 9, "IN");
		player_tip(&v, LOOP_BOX_IN, "Loop In");
		face(&v, LOOP_BOX_OUT, right, 0, false, COLOR_NONE);
		words(&v, right, 9, "OUT");
		player_tip(&v, LOOP_BOX_OUT, "Loop Out");
	} else {
		struct paint paint;

		loop(&v, LOOP_BOX_SIZE, b, 12, b->beats, b->beats_length, "Auto Beat Loop");
		face(&v, LOOP_BOX_HALVE, left, 0, false, COLOR_NONE);
		face(&v, LOOP_BOX_DOUBLE, right, 0, false, COLOR_NONE);
		paint = panel_paint(p);
		mark_chevron(&paint, player_middle(left), 1.35f, -1, white(&v));
		mark_chevron(&paint, player_middle(right), 1.35f, 1, white(&v));
		player_tip(&v, LOOP_BOX_HALVE, "Loop Halve");
		player_tip(&v, LOOP_BOX_DOUBLE, "Loop Double");
	}

	flat(&v, LOOP_BOX_AUTO, box(&v, 0, 69, 33, 18), !b->manual, "AU", "Loops of a set size");
	if (b->manual) {
		flat(&v, LOOP_BOX_MANUAL, manual, true, "MA", "Loops with IN and OUT");
	} else {
		const struct panel_use a = player_react(&v, LOOP_BOX_MANUAL, manual);
		const struct color rest = player_gray(&v, 0x141414);
		struct paint paint;

		player_fill(&v, manual, 2, color_mix(rest, player_lighter(rest), a.hover));
		paint = panel_paint(p);
		paint_outline_inside(&paint, manual, 2, 1, player_gray(&v, 0x505050));
		words(&v, manual, 8.5f, "MA");
		player_tip(&v, LOOP_BOX_MANUAL, "Loops with IN and OUT");
	}
	return v.clicked;
}

//
// The platter. The numbers are rekordbox's.
//

struct part {
	float x;
	float y;
	float w;
	float h;
};

struct places {
	struct point middle;
	float across;			// the outer ring
	struct point cue;
	struct point play;
	float round;			// how wide these two are
	float buttons;			// the left of SLIP, Q and MT, and
	float tops[3];
	float source;			// the top of INT

	//
	// From the middle
	//
	struct part bpm;
	struct point percent;		// the right of it
	struct part range;
	struct part slower;
	struct part faster;

	float bpm_font;
	float font;
};

static const struct places PLACES[] = {
	[PLATTER_ROWS] = {
		{ 105, 65 }, 110, { 20, 56 }, { 20, 102 }, 36, 170, { 10, 38, 102 }, 10,
		{ -27, -19, 54, 23 }, { -3, 9.5f }, { 1, 3, 32, 13 }, { -17, 20, 13, 13 }, { 4, 20, 13, 13 }, 20, 10.5f,
	},
	[PLATTER_LOW] = {
		{ 99, 56 }, 98, { 20, 48 }, { 20, 84 }, 30, 158, { 7, 35, 87 }, 7,
		{ -26, -18, 54, 23 }, { -2, 8.5f }, { 2, 2, 32, 13 }, { -17, 16, 13, 13 }, { 4, 16, 13, 13 }, 20, 10.5f,
	},
	[PLATTER_COLUMNS] = {
		{ 115, 101 }, 140, { 20, 107 }, { 20, 153 }, 36, 190, { 31, 59, 153 }, 31,
		{ -35, -22, 70, 26 }, { 3, 13.5f }, { 7, 5, 40, 17 }, { -20, 27, 15, 15 }, { 5, 27, 15, 15 }, 26, 15.5f,
	},
};

static struct rect part(struct point middle, const struct part *p)
{
	return (struct rect){ middle.x + p->x, middle.y + p->y, middle.x + p->x + p->w, middle.y + p->y + p->h };
}

struct platter_places platter_find(enum platter_size size)
{
	const struct places *g = &PLACES[size];
	const float x = g->buttons + 15;

	return (struct platter_places){
		.middle = g->middle,
		.radius = g->across / 2,
		.cue = g->cue,
		.play = g->play,
		.range = { g->middle.x + g->range.x + 10, g->middle.y + g->percent.y },
		.slip = { x, g->tops[0] + 9 },
		.quantize = { x, g->tops[1] + 9 },
		.master_tempo = { x, g->tops[2] + 9 },
	};
}

static struct point around(struct point middle, float degrees, float radius)
{
	const float a = degrees / 360 * TAU;

	return (struct point){ middle.x + cosf(a) * radius, middle.y + sinf(a) * radius };
}

// A piece of a ring with hard edges, `half` degrees to each side. In one piece, as between slices the back would show.
static void wedge(const struct paint *paint, struct point middle, float degrees, float half, float from, float to, struct color color)
{
	const int steps = (int)ceilf(2 * half);
	uint32_t last[2] = { 0 };

	for (int i = 0; i <= steps; i++) {
		const float a = degrees - half + 2 * half * (float)i / (float)steps;
		const struct point in = around(middle, a, from);
		const struct point out = around(middle, a, to);
		const uint32_t next[2] = { mesh_vertex(paint->mesh, in.x, in.y, color), mesh_vertex(paint->mesh, out.x, out.y, color) };

		if (i) {
			mesh_triangle(paint->mesh, last[0], last[1], next[0]);
			mesh_triangle(paint->mesh, last[1], next[1], next[0]);
		}
		memcpy(last, next, sizeof(last));
	}
}

// The square that is on the band where the track is.
static void mark(const struct paint *paint, struct point middle, float degrees, float across)
{
	const struct point m = around(middle, degrees, 0.855f * across / 2);
	const float half = 0.027f * across;
	const struct point u = around((struct point){ 0, 0 }, degrees, half);
	const struct point v = { -u.y, u.x };
	const struct point corners[] = {
		{ m.x - u.x - v.x, m.y - u.y - v.y },
		{ m.x + u.x - v.x, m.y + u.y - v.y },
		{ m.x + u.x + v.x, m.y + u.y + v.y },
		{ m.x - u.x + v.x, m.y - u.y + v.y },
	};

	paint_polygon(paint, corners, 4, color_rgb(0xe61e1e));
}

// From the mark on, as far as it is to the next hot cue.
static void countdown(const struct paint *paint, struct point middle, float radius, const struct platter *t)
{
	const float wanted = ceilf(t->next / 6);
	const int steps = wanted < 1 ? 1 : wanted > PAINT_POINTS - 1 ? PAINT_POINTS - 1 : (int)wanted;
	struct point points[PAINT_POINTS];

	for (int i = 0; i <= steps; i++)
		points[i] = around(middle, t->angle + t->next * (float)i / (float)steps, radius - 1.5f);
	paint_line(paint, points, (size_t)steps + 1, 2, t->next_color);
}

static void rings(const struct player_view *v, struct point middle, float across, const struct platter *t)
{
	const struct paint paint = panel_paint(v->p);
	const struct color back = player_color(v, THEME_BG2);
	const float radius = across / 2;

	paint_circle(&paint, middle, radius, t->loaded ? white(v) : player_gray(v, 0x2a2a2a));
	paint_circle(&paint, middle, 0.93636f * radius, back);
	if (t->loaded) {
		// The outer ring has a mark at the cue point, and a gap where the track is.
		wedge(&paint, middle, t->cue_angle, 4, 0.93f * radius, radius + 1, color_rgb(0xeb870f));
		wedge(&paint, middle, t->angle, 7.5f, 0.93f * radius, radius + 1, back);
	}
	paint_circle(&paint, middle, 0.8f * radius, t->loaded ? player_color(v, THEME_BLUE) : color_rgb(0x143c6e));
	paint_circle(&paint, middle, 0.76364f * radius, t->loaded ? player_color(v, THEME_BG) : player_gray(v, 0x0f0f0f));
	if (t->loaded)
		mark(&paint, middle, t->angle, across);
	if (t->next > 0)
		countdown(&paint, middle, radius, t);
}

// The hundredths are smaller.
static void bpm(const struct player_view *v, struct rect r, float size, const struct platter *t)
{
	const struct color color = player_gray(v, t->loaded ? 0xe0e0e0 : 0x3c3c3c);
	const struct panel_text big = { PANEL_FONT_BOLD, FONT(size * 0.94f), color };
	const struct panel_text small = { PANEL_FONT_BOLD, FONT(size * (t->loaded ? 0.68f : 0.94f)), color };
	const struct point at = player_middle(r);
	char s[32] = "00.00";
	struct rect area;
	const char *dot;
	size_t whole;

	if (t->loaded)
		snprintf(s, sizeof(s), "%.2f", t->bpm);
	dot = strchr(s, '.');
	if (!dot)
		dot = s + strlen(s);
	whole = (size_t)(dot - s);
	area.x0 = at.x - (panel_width(v->p, &big, s, whole) + panel_width(v->p, &small, dot, strlen(dot))) / 2;
	area = panel_write(v->p, &big, (struct point){ area.x0, at.y }, LEFT, s, whole);
	panel_write(v->p, &small, (struct point){ area.x1, area.y0 + (area.y1 - area.y0) * 0.82f }, (struct point){ 0, 0.82f }, dot, strlen(dot));
}

// How much faster it plays, and how far that can go.
static void tempo(struct player_view *v, const struct places *g, struct point middle, const struct platter *t)
{
	const struct color off = player_gray(v, 0x3c3c3c);
	const float dim = t->dim ? 0.3f : 1;
	const struct panel_text change = { PANEL_FONT_BOLD, FONT(g->font), t->loaded ? color_dim(player_gray(v, 0x969696), dim) : off };
	const struct panel_text far = { PANEL_FONT_BOLD, FONT(g->font), t->loaded ? color_dim(color_rgb(0xe6461e), dim) : off };
	const struct rect range = part(middle, &g->range);
	const float y = middle.y + g->percent.y;
	char s[48];

	snprintf(s, sizeof(s), "%s%.1f%%", t->percent < -0.05 ? "-" : t->percent > 0.05 ? "+" : "", floor((fabs(t->percent) + 0.005) * 10) / 10);
	panel_write(v->p, &change, (struct point){ middle.x + g->percent.x, y }, RIGHT, s, strlen(s));
	if (!t->loaded)
		snprintf(s, sizeof(s), "± 0");
	else if (t->range >= 100)
		snprintf(s, sizeof(s), "WIDE");
	else
		snprintf(s, sizeof(s), "±%.0f", t->range);
	player_react(v, PLATTER_RANGE, range);
	panel_write(v->p, &far, (struct point){ range.x0 + 1, y }, LEFT, s, strlen(s));
	player_tip(v, PLATTER_RANGE, "Tempo Range");
}

// - and + with RESET between them, while the mouse is in the platter.
static void steps(struct player_view *v, const struct places *g, struct point middle, const struct platter *t, bool hovered)
{
	const struct rect slower = part(middle, &g->slower);
	const struct rect faster = part(middle, &g->faster);
	const struct rect reset = { slower.x1, slower.y0, faster.x0, faster.y1 };
	// (The mouse can also be there while a tip is over it.)
	const bool inside = t->loaded && (hovered || panel_mouse_in(v->p, player_around(middle, 0.8f * g->across, 0.8f * g->across)));
	const float shown = panel_ease(v->p, PLATTER_SLOWER, PANEL_EASE_STATE, inside);
	const struct color color = color_dim(white(v), (t->dim ? 0.3f : 1) * shown);

	if (inside) {
		player_react(v, PLATTER_SLOWER, slower);
		player_react(v, PLATTER_FASTER, faster);
	}
	if (shown > 0) {
		const struct paint paint = panel_paint(v->p);

		mark_tempo(&paint, player_middle(slower), false, color);
		mark_tempo(&paint, player_middle(faster), true, color);
	}
	if (inside) {
		const struct panel_use a = player_react(v, PLATTER_RESET, reset);

		if (a.hover > 0)
			player_write(v, (struct point){ player_middle(reset).x, reset.y1 + 6 }, PANEL_FONT_BOLD, 7, color_fade(white(v), a.hover), "RESET", 5);
		player_tip(v, PLATTER_SLOWER, "Tempo -");
		player_tip(v, PLATTER_FASTER, "Tempo +");
		player_tip(v, PLATTER_RESET, "Tempo Reset");
	}
}

// Where the tempo comes from: there is only one.
static void source(struct player_view *v, float top)
{
	const struct rect r = box(v, 0, top, 40, 20);
	const struct panel_text style = { PANEL_FONT_BOLD, 8.5f, white(v) };
	const float y = player_middle(r).y;
	struct paint paint;

	panel_react(v->p, PLATTER_SOURCE, r, 0);
	player_fill(v, r, 2, player_color(v, THEME_BTN));
	panel_write(v->p, &style, (struct point){ r.x0 + 6, y }, LEFT, "INT", 3);
	paint = panel_paint(v->p);
	mark_arrow_down(&paint, (struct point){ r.x1 - 9, y + 0.5f }, 1, white(v));
	player_tip(v, PLATTER_SOURCE, "INTERNAL: the deck plays from the software. (DVS modes are not built in recordbox.)");
}

struct platter_use platter_show(struct panel *p, struct rect r, enum platter_size size, const struct platter *t)
{
	const struct places *g = &PLACES[size];
	struct player_view v = { p, r, true, PLATTER_NOTHING };
	const struct point middle = { r.x0 + g->middle.x, r.y0 + g->middle.y };
	const struct point cue = { r.x0 + g->cue.x, r.y0 + g->cue.y };
	const struct point play = { r.x0 + g->play.x, r.y0 + g->play.y };
	const struct rect number = part(middle, &g->bpm);
	struct panel_use a;
	struct panel_use b;
	struct panel_use disc;

	source(&v, g->source);
	a = panel_react(p, PLATTER_CUE, player_around(cue, g->round + 2, g->round + 2), REACT_CLICK | REACT_DRAG);
	player_cue(&v, cue, g->round, t->cue_lit, t->loaded, panel_ease(p, PLATTER_CUE, PANEL_EASE_HOVER, a.hovered), a.press);
	player_tip(&v, PLATTER_CUE, "Set a Cue point if you click during pause.\nMove to the Cue point if you click during playback.");
	b = player_react(&v, PLATTER_PLAY, player_around(play, g->round + 2, g->round + 2));
	player_play(&v, play, g->round, t->playing, b.hover, b.press);
	player_tip(&v, PLATTER_PLAY, "Play/Pause");

	rings(&v, middle, g->across, t);
	if (t->ready)
		panel_react(p, PLATTER_JOG, player_around(middle, g->across, g->across), REACT_DRAG);
	disc = panel_react(p, PLATTER_DISC, player_around(middle, 0.76f * g->across, 0.76f * g->across), 0);
	bpm(&v, number, g->bpm_font, t);
	if (t->loaded && !t->follows)
		panel_react(p, PLATTER_BPM, number, REACT_DRAG);
	tempo(&v, g, middle, t);
	steps(&v, g, middle, t, disc.hovered);

	flat(&v, PLATTER_SLIP, box(&v, g->buttons, g->tops[0], 30, 18), t->slip, "SLIP", "Slip");
	flat(&v, PLATTER_QUANTIZE, box(&v, g->buttons, g->tops[1], 30, 18), t->quantize, "Q", "Quantize");
	flat(&v, PLATTER_MASTER_TEMPO, box(&v, g->buttons, g->tops[2], 30, 18), t->master_tempo, "MT", "Master Tempo");
	return (struct platter_use){ v.clicked, a.pressed, a.held };
}
