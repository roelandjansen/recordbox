#include "deck_row.h"

#include <stdio.h>
#include <string.h>

#include "marks.h"

// Of a button; `x` is from the left.
static struct rect box(struct rect r, float x, float w)
{
	return (struct rect){ r.x0 + x, r.y0 + 4, r.x0 + x + w, r.y0 + 22 };
}

// The same from the right.
static struct rect right_box(struct rect r, float x, float w)
{
	return box((struct rect){ r.x1, r.y0, r.x1, r.y1 }, -x, w);
}

struct rect deck_row_field(struct rect r)
{
	return box(r, 507, 65);
}

// One with a sign, which is drawn with what this returns. Without a track some lie flat.
static struct paint sign(struct player_view *v, uint32_t id, struct rect r, bool on, const char *what)
{
	const struct panel_use a = player_react(v, id, r);

	if (on)
		player_face(v, r, 2, &a, player_color(v, THEME_BTN), player_color(v, THEME_BG2));
	else
		player_fill(v, r, 2, player_gray(v, 0x212121));
	player_tip(v, id, what);
	return panel_paint(v->p);
}

static void grid(struct player_view *v, bool loaded)
{
	const struct color ink = loaded ? player_color(v, THEME_WHITE) : player_gray(v, 0x404040);
	struct rect r = box(v->r, 5, 40);
	struct paint paint = sign(v, DECK_ROW_GRID_LEFT, r, loaded, "Shift Beatgrid left");

	mark_grid_move(&paint, player_middle(r), -1, ink);
	r = box(v->r, 49, 30);
	paint = sign(v, DECK_ROW_GRID_HERE, r, loaded, "Shift Beatgrid to the center");
	mark_grid_here(&paint, player_middle(r), ink, loaded ? player_color(v, THEME_BAR_RED) : color_rgb(0x631818));
	r = box(v->r, 83, 40);
	paint = sign(v, DECK_ROW_GRID_RIGHT, r, loaded, "Shift Beatgrid right");
	mark_grid_move(&paint, player_middle(r), 1, ink);
}

static void loops(struct player_view *v, const struct loops *l)
{
	const struct loops_look look = {
		.shorter = box(v->r, 335, 20), .field = box(v->r, 359, 66), .longer = box(v->r, 429, 20),
		.in = box(v->r, 335, 20), .out = box(v->r, 357, 26), .reloop = box(v->r, 385, 64),
		.rise = 1, .down = player_color(v, THEME_BG2), .size = 8.7f,
	};

	player_toggle(v, DECK_ROW_AUTO, box(v->r, 241, 40), l->automatic, "AU", "Auto Beat Loop");
	player_toggle(v, DECK_ROW_MANUAL, box(v->r, 285, 40), !l->automatic, "MA", "Manual Loop");
	loops_show(v, DECK_ROW_LOOPS, &look, l);
}

static void tempo(struct player_view *v, const struct deck_row *d)
{
	const struct color white = player_color(v, THEME_WHITE);
	const struct color ink = d->loaded ? white : player_gray(v, 0x626262);
	const struct rect field = deck_row_field(v->r);
	struct rect r = box(v->r, 473, 30);
	struct paint paint = sign(v, DECK_ROW_SLOWER, r, d->loaded, "Decrease Tempo");

	mark_tempo(&paint, player_middle(r), false, ink);
	player_fill(v, field, 2, player_color(v, THEME_BTN));
	if (!d->typing) {
		if (d->loaded && d->bpm > 0) {
			const struct point at = player_middle(field);
			char s[32];

			snprintf(s, sizeof(s), "%.2f", d->bpm);
			player_write(v, (struct point){ at.x - 2, at.y - 1 }, PANEL_FONT, 11, d->follows ? color_rgb(0x6fa8f5) : white, s, strlen(s));
		}
		player_react(v, DECK_ROW_TEMPO, field);
		player_tip(v, DECK_ROW_TEMPO, "Display the BPM of the track currently playing.\nClick here to enter a BPM value (within the Tempo Range) directly.");
	}
	r = box(v->r, 576, 30);
	paint = sign(v, DECK_ROW_FASTER, r, d->loaded, "Increase Tempo");
	mark_tempo(&paint, player_middle(r), true, ink);
}

static void bends(struct player_view *v)
{
	for (uint32_t i = 0; i < 2; i++) {
		const struct rect r = box(v->r, i ? 675 : 630, 40);
		const struct paint paint = sign(v, DECK_ROW_BEND_DOWN + i, r, true, "Pitch bend :\nIncrease or decrease the playing speed.");

		mark_bend(&paint, player_middle(r), 1.5f, i ? 1 : -1, player_color(v, THEME_WHITE));
	}
}

uint32_t deck_row_show(struct panel *p, struct rect r, const struct deck_row *d)
{
	struct player_view v = { p, r, d->tips, DECK_ROW_NOTHING };

	panel_rect(p, r, panel_color(p, THEME_BG2));
	grid(&v, d->loaded);
	player_lamp(&v, DECK_ROW_MEMORY, box(r, 147, 70), false, "MEMORY", "Set Memory Cue(Loop)");
	loops(&v, &d->loops);
	tempo(&v, d);
	bends(&v);
	player_lamp(&v, DECK_ROW_MASTER_TEMPO, right_box(r, 193, 60), d->master_tempo, "MT", "On/Off Master Tempo (adjusting playback speed without changing the pitch)");
	player_lamp(&v, DECK_ROW_RESET, right_box(r, 129, 60), false, "RST", "Tempo Reset");
	player_toggle(&v, DECK_ROW_QUANTIZE, right_box(r, 45, 40), d->quantize, "Q", "Quantize ON/OFF");
	return v.clicked;
}
