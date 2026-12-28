#include "transport.h"

#include "marks.h"
#include "player_parts.h"

#define ROUND 40.0f

// The places are from the left top, measured from rekordbox's.
static struct point place(const struct player_view *v, float x, float y)
{
	return (struct point){ v->r.x0 + x, v->r.y0 + y };
}

static struct rect tile(const struct player_view *v, float x, float y, float w)
{
	return (struct rect){ v->r.x0 + x, v->r.y0 + y, v->r.x0 + x + w, v->r.y0 + y + 26 };
}

static void tiles(struct player_view *v)
{
	static const struct {
		uint32_t id;
		float x;
		float y;
		const char *tip;
	} buttons[] = {
		{ TRANSPORT_PREVIOUS, 12, 22, "Previous Track" },
		{ TRANSPORT_NEXT, 42, 22, "Next Track" },
		{ TRANSPORT_BACK, 12, 68, "Jump Reverse" },
		{ TRANSPORT_FORWARD, 42, 68, "Jump Forward" },
	};

	for (int i = 0; i < 4; i++) {
		const struct rect r = tile(v, buttons[i].x, buttons[i].y, 26);
		const struct paint paint = player_sign(v, buttons[i].id, r, player_color(v, THEME_BTN), buttons[i].tip);

		(i < 2 ? mark_track : mark_chevron)(&paint, player_middle(r), 1.5f, i % 2 ? 1 : -1, player_color(v, THEME_WHITE));
	}
}

static void jump_length(struct player_view *v, const struct transport *t)
{
	const struct rect r = tile(v, 12, 98, 56);
	const struct color rest = player_color(v, THEME_BTN);
	const struct color white = player_color(v, THEME_WHITE);
	const struct panel_use a = player_react(v, TRANSPORT_LENGTH, r);
	struct paint paint;

	panel_rect(v->p, r, color_mix(rest, player_lighter(rest), a.hover));
	player_write(v, place(v, 40, 106.2f), PANEL_FONT_BOLD, 9, white, t->jump, t->jump_length);
	paint = panel_paint(v->p);
	mark_arrow_down(&paint, place(v, 40.75f, 118), 1, white);
	player_tip(v, TRANSPORT_LENGTH, "Select the beat/bar length jumping from the current position.");
}

struct transport_use transport_show(struct panel *p, struct rect r, const struct transport *t)
{
	struct player_view v = { p, r, t->tips, TRANSPORT_NOTHING };
	const struct point cue = place(&v, 40, 164);
	const struct point play = place(&v, 40, 214);
	struct panel_use a;
	struct panel_use b;

	// (The line above it stays black.)
	panel_rect(p, (struct rect){ r.x0, r.y0 + 1, r.x1, r.y1 }, panel_color(p, THEME_BG2));
	tiles(&v);
	jump_length(&v, t);

	a = panel_react(p, TRANSPORT_CUE, player_around(cue, ROUND + 2, ROUND + 2), REACT_CLICK | REACT_DRAG);
	player_cue(&v, cue, ROUND, t->cue_lit, t->loaded, panel_ease(p, TRANSPORT_CUE, PANEL_EASE_HOVER, a.hovered), a.press);
	b = player_react(&v, TRANSPORT_PLAY, player_around(play, ROUND + 2, ROUND + 2));
	player_play(&v, play, ROUND, t->playing, b.hover, b.press);
	player_tip(&v, TRANSPORT_PLAY, "Play/Pause");
	return (struct transport_use){ v.clicked, a.pressed, a.held };
}
