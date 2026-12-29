#include "loops.h"

#include <string.h>

#include "marks.h"

static struct color loop_face(const struct player_view *v, bool on)
{
	return on ? color_dim(player_color(v, THEME_LOOP), 0.7f) : player_color(v, THEME_BTN);
}

// `way`: -1 for half the length, 1 for double.
static void arrow(struct player_view *v, uint32_t id, struct rect r, float way, struct color down, const char *what)
{
	const struct panel_use a = player_react(v, id, r);
	struct paint paint;

	player_face(v, r, 2, &a, player_color(v, THEME_BTN), down);
	paint = panel_paint(v->p);
	mark_chevron(&paint, player_middle(r), 1.25f, way, player_color(v, THEME_WHITE));
	player_tip(v, id, what);
}

static void automatic(struct player_view *v, uint32_t first, const struct loops_look *look, const struct loops *l)
{
	const uint32_t sizes = first + LOOPS_SIZES;
	const struct color white = player_color(v, THEME_WHITE);
	const struct rect field = look->field;
	const struct point middle = player_middle(field);
	const struct rect list = { field.x1 - 14, field.y0, field.x1, field.y1 };
	struct panel_use a;
	float shown;

	arrow(v, first + LOOPS_SHORTER, look->shorter, -1, look->down, "Auto Beat Loop:\nMake Loop length shorter.");

	player_button(v, first + LOOPS_LOOP, field, loop_face(v, l->looping));
	player_write(v, (struct point){ middle.x, middle.y - look->rise }, PANEL_FONT, 11, white, l->beats, l->beats_length);
	player_tip(v, first + LOOPS_LOOP, "Auto Beat Loop:\nSet/Reset Loop of displayed beat length.");

	// The list of lengths. rekordbox shows no arrow; this one is only there under the mouse.
	a = player_react(v, sizes, list);
	shown = panel_ease(v->p, sizes, PANEL_EASE_NEAR, panel_mouse_in(v->p, field));
	if (shown > 0) {
		const struct paint paint = panel_paint(v->p);

		mark_arrow_down(&paint, player_middle(list), 0.9f, color_fade(color_mix(player_color(v, THEME_DIM), white, a.hover), shown));
	}
	player_tip(v, sizes, "Beat Loop");

	arrow(v, first + LOOPS_LONGER, look->longer, 1, look->down, "Auto Beat Loop:\nMake Loop length longer.");
}

// The button of an end that moves blinks.
static struct color end_face(const struct player_view *v, bool on, bool moves, bool blink)
{
	if (moves)
		return blink ? player_color(v, THEME_LOOP) : color_dim(player_color(v, THEME_LOOP), 0.4f);
	return loop_face(v, on);
}

static void manual(struct player_view *v, uint32_t first, const struct loops_look *look, const struct loops *l)
{
	const struct {
		struct rect r;
		struct color face;
		enum theme_color text;
		const char *label;
		const char *tip;
	} buttons[] = {
		{ look->in, end_face(v, l->looping || l->loop_start, l->moves == 1, l->blink), THEME_WHITE, "IN", "Manual Loop:\nSet a Loop In point." },
		{ look->out, end_face(v, l->looping, l->moves == 2, l->blink), THEME_WHITE, "OUT", "Manual Loop:\nSet a Loop Out point." },
		{ look->reloop, player_color(v, THEME_BTN), l->looping || l->can_reloop ? THEME_WHITE : THEME_OFF, "RELOOP/EXIT",
			"Back to Loop playback (Reloop), or cancel Loop playback (Loop Exit)." },
	};

	for (uint32_t i = 0; i < 3; i++) {
		const struct rect r = buttons[i].r;

		player_button(v, first + LOOPS_IN + i, r, buttons[i].face);
		player_write(v, player_middle(r), PANEL_FONT, look->size, player_color(v, buttons[i].text), buttons[i].label, strlen(buttons[i].label));
		player_tip(v, first + LOOPS_IN + i, buttons[i].tip);
	}
}

void loops_show(struct player_view *v, uint32_t first, const struct loops_look *look, const struct loops *l)
{
	(l->automatic ? automatic : manual)(v, first, look, l);
}
