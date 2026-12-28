#include "strip.h"

#include <stdio.h>
#include <string.h>

#include "marks.h"

static const struct point CENTER = { 0.5f, 0.5f };

// What the functions below all need.
struct view {
	struct panel *p;
	const struct strip *s;
	struct rect r;
	struct strip_use use;
};

//
// Places. They were measured from rekordbox's in a window of 1512 points, where the strip is from 80 to 1300. They move
// apart as it gets wider; the sizes stay.
//

static struct point place(const struct view *v, float x)
{
	return (struct point){ v->r.x0 + (x - 80) * ((v->r.x1 - v->r.x0) / 1220), v->r.y0 + 24 };
}

static struct rect around(struct point at, float w, float h)
{
	return (struct rect){ at.x - w / 2, at.y - h / 2, at.x + w / 2, at.y + h / 2 };
}

// Of a button.
static struct rect box(const struct view *v, float x, float w)
{
	return around(place(v, x), w, 20);
}

static struct point middle(struct rect r)
{
	return (struct point){ (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2 };
}

//
// Drawing
//

static struct color gray(const struct view *v, uint32_t rgb)
{
	return theme_gray(rgb, v->p->light);
}

static struct color color(const struct view *v, enum theme_color c)
{
	return panel_color(v->p, c);
}

static uint8_t add(uint8_t v)
{
	return v > 235 ? 255 : (uint8_t)(v + 20);
}

static struct color lighter(struct color c)
{
	return (struct color){ add(c.r), add(c.g), add(c.b), 255 };
}

static void fill(const struct view *v, struct rect r, float radius, struct color c)
{
	const struct paint paint = panel_paint(v->p);

	paint_rect(&paint, r, radius, c);
}

static void write(const struct view *v, struct point at, enum panel_font font, float size, struct color c, const char *s, size_t length)
{
	const struct panel_text style = { font, size, c };

	panel_write(v->p, &style, at, CENTER, s, length);
}

static void caption(const struct view *v, struct point at, const char *s)
{
	write(v, at, PANEL_FONT_BOLD, 8.8f, color(v, THEME_WHITE), s, strlen(s));
}

//
// Controls
//

static void tip(const struct view *v, uint32_t id, const char *s)
{
	if (v->s->tips)
		panel_tip(v->p, id, s, strlen(s));
}

static struct panel_use react(struct view *v, uint32_t id, struct rect r)
{
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK);

	if (a.clicked)
		v->use.clicked = id;
	return a;
}

// The face of a button that has this colour at rest.
static void face(const struct view *v, struct rect r, float radius, const struct panel_use *a, struct color rest, struct color down)
{
	fill(v, r, radius, color_mix(color_mix(rest, lighter(rest), a->hover), down, a->press));
}

static void button(struct view *v, uint32_t id, struct rect r, struct color rest)
{
	const struct panel_use a = react(v, id, r);

	face(v, r, 3, &a, rest, color_dim(rest, 0.7f));
}

// Returns with what its sign is drawn.
static struct paint sign(struct view *v, uint32_t id, struct rect r, const char *what)
{
	const struct color rest = color(v, THEME_BTN);
	const struct panel_use a = react(v, id, r);

	face(v, r, 2, &a, rest, color_dim(rest, 0.7f));
	tip(v, id, what);
	return panel_paint(v->p);
}

// It stays on: blue, or only an edge.
static void toggle(struct view *v, uint32_t id, struct rect r, bool on, const char *label, const char *what)
{
	const struct panel_use a = react(v, id, r);
	const float lit = panel_ease(v->p, id, PANEL_EASE_STATE, on);

	fill(v, r, 2, color_mix(color_mix(color(v, THEME_BG2), gray(v, 0x2a2a2a), a.hover), color(v, THEME_BLUE), lit));
	if (lit < 1) {
		const struct paint paint = panel_paint(v->p);

		paint_outline_inside(&paint, r, 2, 1, color_fade(color(v, THEME_OFF), 1 - lit));
	}
	caption(v, middle(r), label);
	tip(v, id, what);
}

static void tab(struct view *v, uint32_t id, struct rect r, bool open, const char *label)
{
	const struct point at = middle(r);

	react(v, id, r);
	panel_rect(v->p, r, color(v, open ? THEME_BG2 : THEME_BG));
	caption(v, (struct point){ at.x, at.y - 0.25f }, label);
}

//
// Hot cues
//

// The cross in the corner of a pad, while the mouse is over the pad.
static void clear(struct view *v, uint32_t slot, struct rect r)
{
	const uint32_t id = STRIP_CLEAR + slot;
	const struct point at = { r.x1 - 4.5f, r.y0 + 4.5f };
	const struct rect b = around(at, 10, 10);
	const struct panel_use a = react(v, id, b);
	const struct rect near = { r.x0 - 2, r.y0 - 2, r.x1 + 2, r.y1 + 2 };
	const float shown = panel_ease(v->p, id, PANEL_EASE_NEAR, panel_mouse_in(v->p, near));
	char s[32];

	if (shown > 0) {
		const struct paint paint = panel_paint(v->p);
		const struct color c = color_fade(color(v, THEME_WHITE), shown);

		paint_rect(&paint, b, 2, color_fade(color_mix(gray(v, 0x323232), gray(v, 0x505050), a.hover), shown));
		mark_cross(&paint, at, 2.5f, 1.5f, c);
	}
	snprintf(s, sizeof(s), "Clear Hot Cue(Loop) %c", (char)('A' + slot));
	tip(v, id, s);
}

static void pad(struct view *v, uint32_t slot)
{
	const uint32_t id = STRIP_PAD + slot;
	const struct strip_pad *cue = &v->s->pads[slot];
	const struct point at = place(v, 421 + 33 * (float)slot);
	const struct rect r = around(at, 28, 28);
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK | REACT_DRAG);
	const char letter = (char)('A' + slot);
	char s[32];

	// (Not a.hover: it is dark again when the mouse leaves it with the button down.)
	fill(v, r, 1, color_mix(gray(v, 0x0f0f0f), gray(v, 0x1a1a1a), panel_ease(v->p, id, PANEL_EASE_HOVER, a.hovered)));
	if (cue->set)
		panel_rect(v->p, around((struct point){ at.x - 0.5f, at.y - 0.5f }, 15, 15), cue->color);
	write(v, (struct point){ at.x - 0.3f, at.y - 1.1f }, PANEL_FONT, 13, cue->set ? color_rgb(0) : color(v, THEME_OFF), &letter, 1);
	if (a.pressed)
		v->use.pressed = slot + 1;
	snprintf(s, sizeof(s), "Set/Play Hot Cue(Loop) %c", letter);
	tip(v, id, s);
	if (cue->set)
		clear(v, slot, r);
}

//
// Memory cues
//

static void memory(struct view *v)
{
	const struct color white = color(v, THEME_WHITE);
	struct rect r = box(v, 726, 60);
	const struct panel_use a = react(v, STRIP_MEMORY, r);
	struct paint paint;
	struct point at;

	face(v, r, 2, &a, color(v, THEME_BTN), color(v, THEME_BG2));
	caption(v, middle(r), "MEMORY");
	tip(v, STRIP_MEMORY, "Set Memory Cue(Loop)");

	r = box(v, 771, 20);
	at = middle(r);
	paint = sign(v, STRIP_MEMORY_PREVIOUS, r, "Call Previous Memory Cue");
	mark_triangle(&paint, (struct point){ at.x - 5, at.y }, -1, white);
	r = box(v, 796, 20);
	at = middle(r);
	paint = sign(v, STRIP_MEMORY_NEXT, r, "Call Next Memory Cue");
	mark_triangle(&paint, (struct point){ at.x + 5, at.y }, 1, white);
	r = box(v, 821, 20);
	paint = sign(v, STRIP_MEMORY_DELETE, r, "Delete Memory Cue(Loop)");
	mark_cross(&paint, middle(r), 5 - 1.3f * 0.354f, 1.3f, white);
}

//
// Loops
//

static struct color loop_face(const struct view *v, bool on)
{
	return on ? color_dim(color(v, THEME_LOOP), 0.7f) : color(v, THEME_BTN);
}

// So many beats, and what makes that half or double.
static void automatic(struct view *v)
{
	const struct color white = color(v, THEME_WHITE);
	const struct rect field = box(v, 999, 70);
	const struct rect arrow = { field.x1 - 14, field.y0, field.x1, field.y1 };
	struct rect r = box(v, 952, 20);
	struct paint paint = sign(v, STRIP_SHORTER, r, "Auto Beat Loop:\nMake Loop length shorter.");
	struct panel_use a;
	float shown;

	mark_chevron(&paint, middle(r), 1.25f, -1, white);

	button(v, STRIP_LOOP, field, loop_face(v, v->s->looping));
	write(v, middle(field), PANEL_FONT, 11, white, v->s->beats, v->s->beats_length);
	tip(v, STRIP_LOOP, "Auto Beat Loop:\nSet/Reset Loop of displayed beat length.");

	// The list of lengths. rekordbox shows no arrow; this one is only there under the mouse.
	a = react(v, STRIP_SIZES, arrow);
	shown = panel_ease(v->p, STRIP_SIZES, PANEL_EASE_NEAR, panel_mouse_in(v->p, field));
	if (shown > 0) {
		paint = panel_paint(v->p);
		mark_arrow_down(&paint, middle(arrow), 0.9f, color_fade(color_mix(color(v, THEME_DIM), white, a.hover), shown));
	}
	tip(v, STRIP_SIZES, "Beat Loop");

	r = box(v, 1046, 20);
	paint = sign(v, STRIP_LONGER, r, "Auto Beat Loop:\nMake Loop length longer.");
	mark_chevron(&paint, middle(r), 1.25f, 1, white);
}

// The button of an end that moves blinks.
static struct color end_face(const struct view *v, bool on, bool moves)
{
	if (moves)
		return v->s->blink ? color(v, THEME_LOOP) : color_dim(color(v, THEME_LOOP), 0.4f);
	return loop_face(v, on);
}

static void manual(struct view *v)
{
	const struct strip *s = v->s;
	const struct {
		float x;
		float w;
		struct color face;
		enum theme_color text;
		const char *label;
		const char *tip;
	} buttons[] = {
		{ 960.5f, 37, end_face(v, s->looping || s->loop_start, s->moves == 1), THEME_WHITE, "IN", "Manual Loop:\nSet a Loop In point." },
		{ 999.5f, 37, end_face(v, s->looping, s->moves == 2), THEME_WHITE, "OUT", "Manual Loop:\nSet a Loop Out point." },
		{ 1055, 70, color(v, THEME_BTN), s->looping || s->can_reloop ? THEME_WHITE : THEME_OFF, "RELOOP/EXIT",
			"Back to Loop playback (Reloop), or cancel Loop playback (Loop Exit)." },
	};

	for (uint32_t i = 0; i < 3; i++) {
		const struct rect r = box(v, buttons[i].x, buttons[i].w);

		button(v, STRIP_IN + i, r, buttons[i].face);
		write(v, middle(r), PANEL_FONT, 9.5f, color(v, buttons[i].text), buttons[i].label, strlen(buttons[i].label));
		tip(v, STRIP_IN + i, buttons[i].tip);
	}
}

//
// All of it
//

static void cue_loop(struct view *v)
{
	const struct strip *s = v->s;
	struct point at = place(v, 1259.5f);
	struct paint paint;

	for (uint32_t slot = 0; slot < STRIP_PADS; slot++)
		pad(v, slot);
	memory(v);
	toggle(v, STRIP_AUTO, box(v, 879.5f, 37), s->automatic, "AU", "Auto Beat Loop");
	toggle(v, STRIP_MANUAL, box(v, 918.5f, 37), !s->automatic, "MA", "Manual Loop");
	if (s->automatic)
		automatic(v);
	else
		manual(v);
	if (s->stems)
		toggle(v, STRIP_OPEN_STEMS, box(v, 1165, 46), false, "STEMS", "Show the stem (part) controls");
	toggle(v, STRIP_QUANTIZE, box(v, 1222.5f, 33), s->quantize, "Q", "Quantize ON/OFF");
	at.y -= 0.5f;
	paint = sign(v, STRIP_MENU, around(at, 21, 21), "Show Menu items");
	mark_menu(&paint, at, 1.625f, color(v, THEME_WHITE));
}

struct strip_use strip_show(struct panel *p, struct rect r, const struct strip *s)
{
	struct view v = { p, s, r, { STRIP_NOTHING, 0 } };

	panel_rect(p, (struct rect){ r.x0 + 83, r.y0, r.x1, r.y1 }, panel_color(p, THEME_BG2));
	tab(&v, STRIP_TAB_CUE_LOOP, (struct rect){ r.x0 + 3, r.y0, r.x0 + 83, r.y0 + 24 }, s->tab == STRIP_CUE_LOOP, "CUE/LOOP");
	tab(&v, STRIP_TAB_GRID, (struct rect){ r.x0 + 3, r.y0 + 24, r.x0 + 83, r.y1 }, s->tab == STRIP_GRID, "GRID");
	// A tab that was just clicked shows at once.
	if (v.use.clicked == STRIP_TAB_CUE_LOOP || (s->tab == STRIP_CUE_LOOP && v.use.clicked != STRIP_TAB_GRID))
		cue_loop(&v);
	return v.use;
}
