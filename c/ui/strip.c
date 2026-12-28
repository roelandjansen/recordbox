#include "strip.h"

#include <stdio.h>
#include <string.h>

#include "marks.h"
#include "strip_parts.h"

static void tab(struct player_view *v, uint32_t id, struct rect r, bool open, const char *label)
{
	const struct point at = player_middle(r);

	player_react(v, id, r);
	panel_rect(v->p, r, player_color(v, open ? THEME_BG2 : THEME_BG));
	player_caption(v, (struct point){ at.x, at.y - 0.25f }, 0.5f, player_color(v, THEME_WHITE), label);
}

//
// Hot cues
//

// The cross in the corner of a pad, while the mouse is over the pad.
static void clear(struct player_view *v, uint32_t slot, struct rect r)
{
	const uint32_t id = STRIP_CLEAR + slot;
	const struct point at = { r.x1 - 4.5f, r.y0 + 4.5f };
	const struct rect b = player_around(at, 10, 10);
	const struct panel_use a = player_react(v, id, b);
	const struct rect near = { r.x0 - 2, r.y0 - 2, r.x1 + 2, r.y1 + 2 };
	const float shown = panel_ease(v->p, id, PANEL_EASE_NEAR, panel_mouse_in(v->p, near));
	char s[32];

	if (shown > 0) {
		const struct paint paint = panel_paint(v->p);
		const struct color c = color_fade(player_color(v, THEME_WHITE), shown);

		paint_rect(&paint, b, 2, color_fade(color_mix(player_gray(v, 0x323232), player_gray(v, 0x505050), a.hover), shown));
		mark_cross(&paint, at, 2.5f, 1.5f, c);
	}
	snprintf(s, sizeof(s), "Clear Hot Cue(Loop) %c", (char)('A' + slot));
	player_tip(v, id, s);
}

// Returns whether it was pressed.
static bool pad(struct player_view *v, const struct strip_pad *cue, uint32_t slot)
{
	const uint32_t id = STRIP_PAD + slot;
	const struct point at = strip_place(v, 421 + 33 * (float)slot);
	const struct rect r = player_around(at, 28, 28);
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK | REACT_DRAG);
	const char letter = (char)('A' + slot);
	char s[32];

	// (Not a.hover: it is dark again when the mouse leaves it with the button down.)
	player_fill(v, r, 1, color_mix(player_gray(v, 0x0f0f0f), player_gray(v, 0x1a1a1a), panel_ease(v->p, id, PANEL_EASE_HOVER, a.hovered)));
	if (cue->set)
		panel_rect(v->p, player_around((struct point){ at.x - 0.5f, at.y - 0.5f }, 15, 15), cue->color);
	player_write(v, (struct point){ at.x - 0.3f, at.y - 1.1f }, PANEL_FONT, 13, cue->set ? color_rgb(0) : player_color(v, THEME_OFF), &letter, 1);
	snprintf(s, sizeof(s), "Set/Play Hot Cue(Loop) %c", letter);
	player_tip(v, id, s);
	if (cue->set)
		clear(v, slot, r);
	return a.pressed;
}

//
// Memory cues
//

static void memory(struct player_view *v)
{
	const struct color white = player_color(v, THEME_WHITE);
	struct rect r = strip_box(v, 726, 60);
	const struct panel_use a = player_react(v, STRIP_MEMORY, r);
	struct paint paint;
	struct point at;

	player_face(v, r, 2, &a, player_color(v, THEME_BTN), player_color(v, THEME_BG2));
	player_caption(v, player_middle(r), 0.5f, player_color(v, THEME_WHITE), "MEMORY");
	player_tip(v, STRIP_MEMORY, "Set Memory Cue(Loop)");

	r = strip_box(v, 771, 20);
	at = player_middle(r);
	paint = player_sign(v, STRIP_MEMORY_PREVIOUS, r, player_color(v, THEME_BTN), "Call Previous Memory Cue");
	mark_triangle(&paint, (struct point){ at.x - 5, at.y }, -1, white);
	r = strip_box(v, 796, 20);
	at = player_middle(r);
	paint = player_sign(v, STRIP_MEMORY_NEXT, r, player_color(v, THEME_BTN), "Call Next Memory Cue");
	mark_triangle(&paint, (struct point){ at.x + 5, at.y }, 1, white);
	r = strip_box(v, 821, 20);
	paint = player_sign(v, STRIP_MEMORY_DELETE, r, player_color(v, THEME_BTN), "Delete Memory Cue(Loop)");
	mark_cross(&paint, player_middle(r), 5 - 1.3f * 0.354f, 1.3f, white);
}

//
// Loops
//

static struct color loop_face(const struct player_view *v, bool on)
{
	return on ? color_dim(player_color(v, THEME_LOOP), 0.7f) : player_color(v, THEME_BTN);
}

// So many beats, and what makes that half or double.
static void automatic(struct player_view *v, const struct strip *s)
{
	const struct color white = player_color(v, THEME_WHITE);
	const struct rect field = strip_box(v, 999, 70);
	const struct rect arrow = { field.x1 - 14, field.y0, field.x1, field.y1 };
	struct rect r = strip_box(v, 952, 20);
	struct paint paint = player_sign(v, STRIP_SHORTER, r, player_color(v, THEME_BTN), "Auto Beat Loop:\nMake Loop length shorter.");
	struct panel_use a;
	float shown;

	mark_chevron(&paint, player_middle(r), 1.25f, -1, white);

	player_button(v, STRIP_LOOP, field, loop_face(v, s->looping));
	player_write(v, player_middle(field), PANEL_FONT, 11, white, s->beats, s->beats_length);
	player_tip(v, STRIP_LOOP, "Auto Beat Loop:\nSet/Reset Loop of displayed beat length.");

	// The list of lengths. rekordbox shows no arrow; this one is only there under the mouse.
	a = player_react(v, STRIP_SIZES, arrow);
	shown = panel_ease(v->p, STRIP_SIZES, PANEL_EASE_NEAR, panel_mouse_in(v->p, field));
	if (shown > 0) {
		paint = panel_paint(v->p);
		mark_arrow_down(&paint, player_middle(arrow), 0.9f, color_fade(color_mix(player_color(v, THEME_DIM), white, a.hover), shown));
	}
	player_tip(v, STRIP_SIZES, "Beat Loop");

	r = strip_box(v, 1046, 20);
	paint = player_sign(v, STRIP_LONGER, r, player_color(v, THEME_BTN), "Auto Beat Loop:\nMake Loop length longer.");
	mark_chevron(&paint, player_middle(r), 1.25f, 1, white);
}

// The button of an end that moves blinks.
static struct color end_face(const struct player_view *v, bool on, bool moves, bool blink)
{
	if (moves)
		return blink ? player_color(v, THEME_LOOP) : color_dim(player_color(v, THEME_LOOP), 0.4f);
	return loop_face(v, on);
}

static void manual(struct player_view *v, const struct strip *s)
{
	const struct {
		float x;
		float w;
		struct color face;
		enum theme_color text;
		const char *label;
		const char *tip;
	} buttons[] = {
		{ 960.5f, 37, end_face(v, s->looping || s->loop_start, s->moves == 1, s->blink), THEME_WHITE, "IN", "Manual Loop:\nSet a Loop In point." },
		{ 999.5f, 37, end_face(v, s->looping, s->moves == 2, s->blink), THEME_WHITE, "OUT", "Manual Loop:\nSet a Loop Out point." },
		{ 1055, 70, player_color(v, THEME_BTN), s->looping || s->can_reloop ? THEME_WHITE : THEME_OFF, "RELOOP/EXIT",
			"Back to Loop playback (Reloop), or cancel Loop playback (Loop Exit)." },
	};

	for (uint32_t i = 0; i < 3; i++) {
		const struct rect r = strip_box(v, buttons[i].x, buttons[i].w);

		player_button(v, STRIP_IN + i, r, buttons[i].face);
		player_write(v, player_middle(r), PANEL_FONT, 9.5f, player_color(v, buttons[i].text), buttons[i].label, strlen(buttons[i].label));
		player_tip(v, STRIP_IN + i, buttons[i].tip);
	}
}

//
// All of it
//

// Returns the pad that was pressed, or 0.
static uint32_t cue_loop(struct player_view *v, const struct strip *s)
{
	uint32_t pressed = 0;

	for (uint32_t slot = 0; slot < STRIP_PADS; slot++) {
		if (pad(v, &s->pads[slot], slot))
			pressed = slot + 1;
	}
	memory(v);
	player_toggle(v, STRIP_AUTO, strip_box(v, 879.5f, 37), s->automatic, "AU", "Auto Beat Loop");
	player_toggle(v, STRIP_MANUAL, strip_box(v, 918.5f, 37), !s->automatic, "MA", "Manual Loop");
	if (s->automatic)
		automatic(v, s);
	else
		manual(v, s);
	if (s->stems)
		player_toggle(v, STRIP_OPEN_STEMS, strip_box(v, 1165, 46), false, "STEMS", "Show the stem (part) controls");
	strip_quantize_and_menu(v, s->quantize);
	return pressed;
}

struct strip_use strip_show(struct panel *p, struct rect r, const struct strip *s)
{
	struct player_view v = { p, r, s->tips, STRIP_NOTHING };
	uint32_t pressed = 0;

	panel_rect(p, (struct rect){ r.x0 + 83, r.y0, r.x1, r.y1 }, panel_color(p, THEME_BG2));
	tab(&v, STRIP_TAB_CUE_LOOP, (struct rect){ r.x0 + 3, r.y0, r.x0 + 83, r.y0 + 24 }, s->tab == STRIP_CUE_LOOP, "CUE/LOOP");
	tab(&v, STRIP_TAB_GRID, (struct rect){ r.x0 + 3, r.y0 + 24, r.x0 + 83, r.y1 }, s->tab == STRIP_GRID, "GRID");
	// A tab that was just clicked shows at once.
	if (v.clicked == STRIP_TAB_CUE_LOOP || (s->tab == STRIP_CUE_LOOP && v.clicked != STRIP_TAB_GRID))
		pressed = cue_loop(&v, s);
	return (struct strip_use){ v.clicked, pressed };
}
