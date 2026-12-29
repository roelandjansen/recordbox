// The tab GRID of a deck in PERFORMANCE. See perf_grid.h.

#include "perf_grid.h"

#include <math.h>
#include <string.h>

#include "grid_icons.h"
#include "marks.h"
#include "player_parts.h"

#define FONT(height) ((height) / 1.1172f)	// for a height with that of its longest letters

// The columns and the rows of buttons.
enum { COLUMN = 55, ROW = 31, TOP = 25, WIDE = 50, NARROW = 24, HIGH = 26 };

struct view {
	struct player_view v;
	const struct perf_grid *g;
	bool enabled;			// the beats can be changed
};

static struct view view(struct panel *p, struct rect r, const struct perf_grid *g)
{
	return (struct view){ { p, r, g->tips, PERF_GRID_NOTHING }, g, g->loaded && !g->locked };
}

// Where a column begins, in points of rekordbox's panel, and how wide something is. In a narrow deck all is closer
// together and less wide, so that nothing is cut off.
static float across(struct rect r, const struct perf_grid *g, float x)
{
	const float needed = g->below ? 389 : 476;
	const float width = r.x1 - r.x0;
	const float left = fminf(fmaxf(width - needed, 0), fmaxf(g->from.x, 0));

	return r.x0 + left + x * fminf((width - left) / needed, 1);
}

static struct rect place(struct rect r, const struct perf_grid *g, float x, float y, float w)
{
	y += r.y0 + g->from.y;
	return (struct rect){ across(r, g, x), y, across(r, g, x + w), y + HIGH };
}

static struct color gray(const struct view *s, bool enabled)
{
	return player_gray(&s->v, enabled ? 0x969696 : 0x505050);
}

// One that does nothing now only has its tip.
static void face(struct view *s, uint32_t id, struct rect r, bool enabled, const char *what)
{
	const struct color rest = player_gray(&s->v, 0x191919);
	const struct panel_use a = panel_react(s->v.p, id, r, enabled ? REACT_CLICK : 0);

	if (enabled && a.clicked)
		s->v.clicked = id;
	player_face(&s->v, r, 2, &a, rest, color_dim(rest, 0.7f));
	player_tip(&s->v, id, what);
}

static void text_button(struct view *s, uint32_t id, struct rect r, bool enabled, const char *label, const char *what)
{
	face(s, id, r, enabled, what);
	player_write(&s->v, player_middle(r), PANEL_FONT, FONT(12.18f), gray(s, enabled), label, strlen(label));
}

static void heading(const struct view *s, float x, float y, const char *label)
{
	const struct panel_text style = { PANEL_FONT, FONT(10.44f), gray(s, true) };

	panel_write(s->v.p, &style, (struct point){ x, y }, (struct point){ 0, 0.5f }, label, strlen(label));
}

//
// The first part
//

struct rect perf_grid_bpm(struct rect r, const struct perf_grid *g)
{
	return place(r, g, 5 + COLUMN, TOP + ROW, WIDE);
}

static struct perf_grid_use level(struct view *s)
{
	const struct rect r = place(s->v.r, s->g, 5, TOP + ROW, WIDE);
	const struct point at = { (r.x0 + r.x1) / 2, r.y0 + 14 };
	struct perf_grid_use used = { .gain = s->g->gain };

	used.turned = player_knob(&s->v, PERF_GRID_GAIN, at, s->g->gain_rest, COLOR_NONE, color_rgb(0xffa300), &used.gain);
	used.turned = used.turned && s->g->loaded;
	player_write(&s->v, (struct point){ at.x, r.y0 + 26.5f }, PANEL_FONT, FONT(7.83f), gray(s, true), "A-GAIN", 6);
	player_tip(&s->v, PERF_GRID_GAIN, "Auto Gain");
	return used;
}

static void play(struct view *s)
{
	const struct rect column = place(s->v.r, s->g, 5, TOP + 2 * ROW, WIDE);
	const struct point at = player_middle(column);
	const struct panel_use a = player_react(&s->v, PERF_GRID_PLAY, player_around(at, HIGH, HIGH));

	player_play(&s->v, at, 24, s->g->playing, a.hover, a.press);
	player_tip(&s->v, PERF_GRID_PLAY, "Play/Pause");
}

struct perf_grid_use perf_grid_begin(struct panel *p, struct rect r, const struct perf_grid *g)
{
	struct view s = view(p, r, g);
	struct perf_grid_use used;
	struct rect at;

	panel_cut(p, &r);
	panel_rect(p, r, player_gray(&s.v, 0x1e1e1e));
	heading(&s, across(r, g, 3), r.y0 + g->from.y + 13.5f, "GRID EDIT");
	text_button(&s, PERF_GRID_FIRST_BAR, place(r, g, 5, TOP, WIDE), s.enabled && g->beats, "Set", "Set the 1.1 Bars position to the current position.");
	used = level(&s);
	play(&s);
	at = place(r, g, 5 + COLUMN, TOP, WIDE);
	face(&s, PERF_GRID_CENTER, at, s.enabled, "Set a beat to the current position.");
	grid_icon_draw(p, player_middle(at), 0.8f, GRID_ICON_CENTER, 0, s.enabled);
	player_fill(&s.v, perf_grid_bpm(r, g), 2, player_gray(&s.v, 0x0f0f0f));
	panel_cut(p, NULL);
	used.clicked = s.v.clicked;
	return used;
}

//
// The rest
//

struct icon_button {
	uint32_t id;
	float x;
	int row;
	float w;
	enum grid_icon icon;
	uint32_t state;
	bool enabled;
	const char *tip;
};

static void beats(struct view *s)
{
	const struct perf_grid *g = s->g;
	const bool on = s->enabled;
	const struct icon_button buttons[] = {
		{ PERF_GRID_LEFT_FAST, 115, 0, WIDE, GRID_ICON_LEFT, 1, on, "Shift Beatgrid left (fast)" },
		{ PERF_GRID_LEFT, 170, 0, WIDE, GRID_ICON_LEFT, 0, on, "Shift Beatgrid left" },
		{ PERF_GRID_RIGHT, 225, 0, WIDE, GRID_ICON_RIGHT, 0, on, "Shift Beatgrid right" },
		{ PERF_GRID_RIGHT_FAST, 280, 0, WIDE, GRID_ICON_RIGHT, 1, on, "Shift Beatgrid right (fast)" },
		{ PERF_GRID_SHRINK_FAST, 115, 1, WIDE, GRID_ICON_SHRINK, 1, on, "Shrink beat intervals (fast)" },
		{ PERF_GRID_SHRINK, 170, 1, WIDE, GRID_ICON_SHRINK, 0, on, "Shrink beat intervals" },
		{ PERF_GRID_EXPAND, 225, 1, WIDE, GRID_ICON_EXPAND, 0, on, "Expand beat intervals" },
		{ PERF_GRID_EXPAND_FAST, 280, 1, WIDE, GRID_ICON_EXPAND, 1, on, "Expand beat intervals (fast)" },
		{ PERF_GRID_DOUBLE, 115, 2, WIDE, GRID_ICON_DOUBLE, 0, on, "Double the BPM value" },
		{ PERF_GRID_HALVE, 170, 2, WIDE, GRID_ICON_HALVE, 0, on, "Halve the BPM value" },
		// Each is for going to the other way of changing the beats.
		{ PERF_GRID_WHOLE, 225, 2, WIDE, GRID_ICON_WHOLE, 0, on && g->partial, "Adjust whole Beatgrid" },
		{ PERF_GRID_PARTIAL, 280, 2, WIDE, GRID_ICON_PARTIAL, 0, on && !g->partial, "Adjust partial Beatgrid" },
		{ PERF_GRID_UNDO, 336, 0, NARROW, GRID_ICON_UNDO, 0, g->loaded && g->can_undo, "Undo" },
		{ PERF_GRID_REDO, 362, 0, NARROW, GRID_ICON_REDO, 0, g->loaded && g->can_redo, "Redo" },
		{ PERF_GRID_LOCK, 336, 1, WIDE, GRID_ICON_LOCK, g->locked, g->loaded,
			g->locked ? "Track Analysis, Key Analysis, and Beatgrid Adjustment are locked."
				: "Enable/Disable Track Analysis, Key Analysis, and Beatgrid Adjustment." },
		{ PERF_GRID_METRONOME, 336, 2, NARROW, GRID_ICON_METRONOME, g->metronome, g->loaded, "Metronome On/Off" },
		{ PERF_GRID_VOLUME, 362, 2, NARROW, GRID_ICON_VOLUME, g->volume, true, "Metronome Volume" },
	};

	for (size_t i = 0; i < sizeof(buttons) / sizeof(buttons[0]); i++) {
		const struct icon_button *b = &buttons[i];
		const struct rect at = place(s->v.r, g, b->x, TOP + (float)b->row * ROW, b->w);

		face(s, b->id, at, b->enabled, b->tip);
		grid_icon_draw(s->v.p, player_middle(at), 0.8f, b->icon, b->state, b->enabled);
	}
}

static void phrases(struct view *s)
{
	const struct perf_grid *g = s->g;
	const struct panel_text style = { PANEL_FONT, FONT(10.44f), gray(s, true) };
	const float y = g->below ? 155 : TOP;
	const float down = g->below ? 0 : ROW;
	const float next = g->below ? 1 : 0;
	const float x = g->below ? 5 : 409;
	const struct rect list = place(s->v.r, g, x + next * COLUMN, y + down, 64);
	struct paint paint;

	heading(s, across(s->v.r, g, x - 2), s->v.r.y0 + g->from.y + y - 11.5f, "PHRASE EDIT");
	text_button(s, PERF_GRID_CUT, place(s->v.r, g, x, y, WIDE), g->phrase, "CUT", "Cut phrases.");
	face(s, PERF_GRID_PHRASE, list, g->phrase, "Select the phrase type.");
	if (g->phrase)
		panel_write_in(s->v.p, &style, (struct rect){ list.x0 + 5, list.y0, list.x1 - 15, list.y1 }, g->phrase, g->phrase_length);
	paint = panel_paint(s->v.p);
	mark_arrow_down(&paint, (struct point){ list.x1 - 9, (list.y0 + list.y1) / 2 }, 0.8f, gray(s, g->phrase));
	text_button(s, PERF_GRID_CLEAR, place(s->v.r, g, x + next * 124, y + 2 * down, WIDE), g->phrases_edited, "CLEAR", "Clear all the analyzed phrases.");
}

struct perf_grid_use perf_grid_show(struct panel *p, struct rect r, const struct perf_grid *g)
{
	struct view s = view(p, r, g);

	panel_cut(p, &r);
	text_button(&s, PERF_GRID_TAP, place(r, g, 5 + COLUMN, TOP + 2 * ROW, WIDE), s.enabled, "TAP", "Set BPM with the tapping interval");
	beats(&s);
	phrases(&s);
	panel_cut(p, NULL);
	return (struct perf_grid_use){ .clicked = s.v.clicked };
}
