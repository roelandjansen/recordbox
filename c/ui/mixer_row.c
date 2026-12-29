#include "mixer_row.h"

#include <math.h>
#include <string.h>

#include "marks.h"
#include "player_parts.h"

#define LETTERS (10 / 1.1172f)

// `x` as in a window of 1512 points, where the middle is 756; `y` from the line of the knobs.
static struct point place(const struct player_view *v, const struct mixer_row *m, float x, float y)
{
	return (struct point){ m->middle + (x - 756), v->r.y0 + 21 + y };
}

static void headphones(struct player_view *v, struct mixer_row *m)
{
	const struct color white = player_color(v, THEME_WHITE);
	const struct color gray = player_gray(v, 0x8c8c8c);
	const float dashes[] = { 466, 530 };
	const struct paint paint = panel_paint(v->p);
	struct rect all = { place(v, m, 440, 0).x, v->r.y0, place(v, m, 600, 0).x, v->r.y1 };

	mark_headphones(&paint, place(v, m, 450, 0), white);
	for (int i = 0; i < 2; i++) {
		const struct point at = place(v, m, dashes[i], -0.5f);

		panel_rect(v->p, (struct rect){ at.x, at.y, at.x + 8, at.y + 1 }, player_gray(v, 0x646464));
	}
	player_knob(v, MIXER_ROW_MIX, place(v, m, 491, 0), 0.5f, COLOR_NONE, white, &m->mix);
	player_knob(v, MIXER_ROW_LEVEL, place(v, m, 554.5f, 0), 0.5f, player_color(v, THEME_BLUE), white, &m->level);
	player_write(v, place(v, m, 513.5f, -0.25f), PANEL_FONT_BOLD, LETTERS, gray, "MIX", 3);
	player_write(v, place(v, m, 584.25f, -0.25f), PANEL_FONT_BOLD, LETTERS, gray, "LEVEL", 5);
	panel_react(v->p, MIXER_ROW_HEADPHONES, all, 0);
	player_tip(v, MIXER_ROW_HEADPHONES, m->headphones ?
		"Headphones: MIX balances the cued decks (left) and the master (right); LEVEL is the headphones volume." :
		"Headphones.\nNo headphones output is set: choose one in Preferences > Audio > Input/Output (it needs a device with four or more outputs).");
}

// A button that is lit puts its deck back on both sides.
static bool sides(struct player_view *v, struct mixer_row *m, uint32_t side)
{
	const uint32_t first = side == MIXER_LEFT ? MIXER_ROW_LEFT : MIXER_ROW_RIGHT;
	const struct point corner = place(v, m, side == MIXER_LEFT ? 629 : 821, -16);
	const struct color rest = player_color(v, THEME_BTN);
	bool changed = false;

	for (uint32_t i = 0; i < MIXER_ROW_DECKS; i++) {
		const float x = corner.x + 32 * (float)(i % 2);
		const float y = corner.y + 16 * (float)(i / 2);
		const struct rect r = { x, y, x + 30, y + 13.5f };
		const bool there = i < m->decks;
		// As rekordbox, it also shows a side for decks that are not there.
		const bool lit = there ? m->sides[i] == side : i % 2 + 1 == side;
		const struct panel_use a = panel_react(v->p, first + i, r, REACT_CLICK);
		const char number = (char)('1' + i);

		player_fill(v, r, 1, lit ? player_color(v, THEME_BLUE) : color_mix(rest, player_lighter(rest), there ? a.hover : 0));
		player_write(v, player_middle(r), PANEL_FONT_BOLD, LETTERS, player_color(v, THEME_WHITE), &number, 1);
		if (a.clicked && there) {
			m->sides[i] = lit ? MIXER_BOTH : side;
			changed = true;
		}
	}
	return changed;
}

// A double click, or a click while a key is held, puts it in the middle.
static bool fader(struct player_view *v, struct mixer_row *m)
{
	const struct point left = place(v, m, 711, 1);
	const float right = left.x + 90;
	const float y = left.y;
	const struct rect area = { left.x - 6, y - 12, right + 6, y + 12 };
	const struct panel_use a = panel_react(v->p, MIXER_ROW_FADER, area, m->locked ? 0 : REACT_CLICK | REACT_DRAG);
	const struct color rail = player_gray(v, 0x323232);
	const struct color handle = player_gray(v, 0x646464);
	const bool jumps = a.double_clicked || (a.pressed && !a.clicked);
	bool changed = true;
	float x;

	if (a.double_clicked || (a.clicked && a.with_key))
		m->fader = 0.5f;
	else
		changed = panel_slide(v->p, MIXER_ROW_FADER, area, left.x, right, true, &m->fader);
	x = left.x + panel_glide(v->p, MIXER_ROW_FADER, m->fader, jumps ? 0 : a.dragged ? INFINITY : 0.12f) * (right - left.x);
	m->fader_at = x;
	panel_rect(v->p, (struct rect){ left.x, y - 0.5f, right, y + 0.5f }, rail);
	panel_rect(v->p, (struct rect){ left.x, y - 10, left.x + 1, y + 10 }, rail);
	panel_rect(v->p, (struct rect){ right - 1, y - 10, right, y + 10 }, rail);
	panel_rect(v->p, player_around((struct point){ x, y }, 2, 24),
		m->locked ? color_dim(handle, 0.3f) : color_mix(handle, player_color(v, THEME_WHITE), a.hover));
	return changed;
}

bool mixer_row_show(struct panel *p, struct rect r, struct mixer_row *m)
{
	struct player_view v = { p, r, true, MIXER_ROW_NOTHING };
	bool changed;

	panel_rect(p, r, player_color(&v, THEME_BG2));
	headphones(&v, m);
	changed = sides(&v, m, MIXER_LEFT);
	changed |= sides(&v, m, MIXER_RIGHT);
	changed |= fader(&v, m);
	return changed;
}
