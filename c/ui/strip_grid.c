#include "strip_grid.h"

#include "grid_icons.h"
#include "marks.h"
#include "strip_parts.h"

static struct player_view view(struct panel *p, struct rect r, const struct strip_grid *g)
{
	return (struct player_view){ p, r, g->tips, 0 };
}

struct icon_button {
	uint32_t id;
	float x;			// its left
	enum grid_icon icon;
	uint32_t state;
	bool dark;			// it is not for now
	const char *tip;
};

static void icon(struct player_view *v, const struct strip_grid *g, const struct icon_button *b)
{
	const struct point at = strip_place(v, b->x);
	const struct rect r = { at.x, at.y - 12, at.x + 24, at.y + 12 };

	player_sign(v, b->id, r, b->dark ? player_gray(v, 0x212121) : player_color(v, THEME_BTN), b->tip);
	grid_icon_draw(v->p, player_middle(r), 0.8f, b->icon, b->state, g->loaded && !b->dark);
}

// `x`: where it begins.
static void heading(const struct player_view *v, float x, struct color c, const char *s)
{
	player_caption(v, (struct point){ strip_place(v, x).x, v->r.y0 + 6 }, 0, c, s);
}

//
// The first part
//

struct rect strip_grid_bpm(struct rect r)
{
	const struct player_view v = { .r = r };
	const struct point left = strip_place(&v, 207);

	return (struct rect){ left.x, left.y - 12, strip_place(&v, 257).x, left.y + 12 };
}

uint32_t strip_grid_begin(struct panel *p, struct rect r, const struct strip_grid *g)
{
	const bool dark = g->partial || g->locked;
	struct player_view v = view(p, r, g);

	heading(&v, 173, player_color(&v, THEME_WHITE), "GRID EDIT");
	icon(&v, g, &(struct icon_button){ STRIP_GRID_FIRST_BEAT, 173, GRID_ICON_FIRST_BEAT, 0, dark, "Set the first beat of a bar to the current position." });
	player_fill(&v, strip_grid_bpm(r), 2, player_gray(&v, 0x0f0f0f));
	return dark ? 0 : v.clicked;
}

//
// The rest
//

static void tap(struct player_view *v, bool loaded)
{
	const struct point at = strip_place(v, 262);
	const struct rect r = { at.x, at.y - 12, at.x + 24, at.y + 12 };

	player_button(v, STRIP_GRID_TAP, r, player_gray(v, 0x212121));
	player_write(v, player_middle(r), PANEL_FONT, 8.5f, player_gray(v, loaded ? 0x969696 : 0x505050), "TAP", 3);
	player_tip(v, STRIP_GRID_TAP, "Set BPM with the tapping interval");
}

static void beats(struct player_view *v, const struct strip_grid *g)
{
	const bool fixed = g->partial || g->locked || !g->loaded;
	const struct icon_button buttons[] = {
		{ STRIP_GRID_LEFT, 296, GRID_ICON_LEFT, 0, fixed, "Shift the whole Beatgrid left" },
		{ STRIP_GRID_RIGHT, 325, GRID_ICON_RIGHT, 0, fixed, "Shift the whole Beatgrid right" },
		{ STRIP_GRID_EXPAND, 359, GRID_ICON_EXPAND, 0, g->locked, "Expand beat intervals" },
		{ STRIP_GRID_SHRINK, 388, GRID_ICON_SHRINK, 0, g->locked, "Shrink beat intervals" },
		{ STRIP_GRID_DOUBLE, 422, GRID_ICON_DOUBLE, 0, false, "Double the BPM value" },
		{ STRIP_GRID_HALVE, 451, GRID_ICON_HALVE, 0, false, "Halve the BPM value" },
		// What changes are for: the one that is used is not dark.
		{ STRIP_GRID_WHOLE, 485, GRID_ICON_WHOLE, 0, g->partial, "Adjust whole Beatgrid" },
		{ STRIP_GRID_PARTIAL, 514, GRID_ICON_PARTIAL, 0, !g->partial, "Adjust partial Beatgrid" },
		{ STRIP_GRID_UNDO, 548, GRID_ICON_UNDO, 0, !g->can_undo, "Undo" },
		{ STRIP_GRID_REDO, 577, GRID_ICON_REDO, 0, !g->can_redo, "Redo" },
		{ STRIP_GRID_METRONOME, 605, GRID_ICON_METRONOME, g->metronome, false, "Metronome On/Off" },
		{ STRIP_GRID_VOLUME, 634, GRID_ICON_VOLUME, g->volume, false, "Metronome Volume" },
		{ STRIP_GRID_LOCK, 663, GRID_ICON_LOCK, g->locked, false,
			g->locked ? "Track Analysis, Key Analysis, and Beatgrid Adjustment are locked."
				: "Enable/Disable Track Analysis, Key Analysis, and Beatgrid Adjustment." },
	};

	for (size_t i = 0; i < sizeof(buttons) / sizeof(buttons[0]); i++)
		icon(v, g, &buttons[i]);
}

// They are less high than the others.
static struct rect phrase_box(const struct player_view *v, float x0, float x1)
{
	const struct point at = strip_place(v, x0);

	return (struct rect){ at.x, at.y - 8.5f, strip_place(v, x1).x, at.y + 8.5f };
}

static void phrase_button(struct player_view *v, uint32_t id, struct rect r, bool enabled, const char *label, const char *what)
{
	const uint32_t before = v->clicked;
	const struct color rest = player_gray(v, 0x212121);
	const struct panel_use a = player_react(v, id, r);

	if (!enabled)
		v->clicked = before;
	player_fill(v, r, 2, color_mix(rest, player_lighter(rest), enabled ? a.hover : 0));
	player_caption(v, player_middle(r), 0.5f, enabled ? player_color(v, THEME_WHITE) : player_gray(v, 0x505050), label);
	player_tip(v, id, what);
}

static void phrases(struct player_view *v, const struct strip_grid *g)
{
	const struct color white = player_color(v, THEME_WHITE);
	const struct panel_text style = { PANEL_FONT, 11, white };
	const struct rect list = phrase_box(v, 940, 1020);
	struct paint paint;

	heading(v, 880, g->phrase ? white : player_gray(v, 0x787878), "PHRASE EDIT");
	phrase_button(v, STRIP_GRID_CUT, phrase_box(v, 880, 930.5f), g->phrase, "CUT", "Cut the phrase at the current position.");

	player_react(v, STRIP_GRID_PHRASE, list);
	player_fill(v, list, 2, player_gray(v, 0x212121));
	if (g->phrase)
		panel_write_in(v->p, &style, (struct rect){ list.x0 + 8, list.y0, list.x1 - 16, list.y1 }, g->phrase, g->phrase_length);
	paint = panel_paint(v->p);
	mark_arrow_down(&paint, (struct point){ list.x1 - 10, (list.y0 + list.y1) / 2 }, 1, g->phrase ? white : player_gray(v, 0x505050));
	player_tip(v, STRIP_GRID_PHRASE, "Select the phrase type.");

	phrase_button(v, STRIP_GRID_CLEAR, phrase_box(v, 1030, 1080.5f), g->phrases_edited, "CLEAR", "Clear the edited phrases.");
}

uint32_t strip_grid_show(struct panel *p, struct rect r, const struct strip_grid *g)
{
	struct player_view v = view(p, r, g);

	tap(&v, g->loaded);
	beats(&v, g);
	phrases(&v, g);
	strip_quantize_and_menu(&v, g->quantize);
	return v.clicked;
}
