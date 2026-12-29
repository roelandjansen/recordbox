#include "sequencer.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"
#include "sampler.h"

#define BEATS 270			// where the counter begins, and
#define COUNTER 163			// how wide it is if there is room

static const struct point LEFT = { 0, 0.5f };

static struct rect at(const struct player_view *v, float x, float y, float w, float h)
{
	return (struct rect){ v->r.x0 + x, v->r.y0 + y, v->r.x0 + x + w, v->r.y0 + y + h };
}

static struct color white(const struct player_view *v)
{
	return player_color(v, THEME_WHITE);
}

static struct color red(void)
{
	return color_rgb(0xff0000);
}

static float counter(const struct player_view *v)
{
	return COUNTER - fmaxf(SEQUENCER_WIDTH - (v->r.x1 - v->r.x0), 0);
}

// What is at the right of the counter; `x` as if that had all its width.
static struct rect after(const struct player_view *v, float x, float y, float w, float h)
{
	return at(v, x - COUNTER + counter(v), y, w, h);
}

//
// Record, play, save
//

static struct paint square(struct player_view *v, uint32_t id, float x, bool on, struct color color, const char *what)
{
	player_react(v, id, at(v, x, 5, 21, 20));
	player_tip(v, id, what);
	player_fill(v, at(v, x + 0.5f, 5, 20, 20), 2, on ? color : player_color(v, THEME_BTN));
	return panel_paint(v->p);
}

static void buttons(struct player_view *v, const struct sequencer *s)
{
	const struct rect save = at(v, 50, 5, 46, 20);
	const struct point dot = { v->r.x0 + 10, v->r.y0 + 15 };
	const struct point sign[] = { { v->r.x0 + 31.5f, v->r.y0 + 11.3f }, { v->r.x0 + 38.2f, v->r.y0 + 15 }, { v->r.x0 + 31.5f, v->r.y0 + 18.7f } };
	const struct color ink = s->recording ? white(v) : red();
	struct paint paint = square(v, SEQUENCER_RECORD, 0, s->recording, red(), "Sequence Rec:\nRec Sampler Sequence");
	struct panel_use a;

	paint_circle(&paint, dot, 3, ink);
	paint_disc(&paint, dot, 4.5f, COLOR_NONE, 1, ink);
	paint = square(v, SEQUENCER_PLAY, 25, s->playing, player_color(v, THEME_BLUE), "Sequence Play:\nPlay Sampler sequence");
	paint_polygon(&paint, sign, 3, white(v));

	a = panel_react(v->p, SEQUENCER_SAVE, save, REACT_CLICK);
	player_fill(v, save, 2, player_gray(v, 0x0a0a0a));
	player_write(v, player_middle(save), PANEL_FONT_BOLD, 10.5f,
		s->can_save ? color_mix(player_gray(v, 0x8c8c8c), white(v), a.hover) : player_gray(v, 0x303030), "SAVE", 4);
	player_tip(v, SEQUENCER_SAVE, "Sequence Save:\nSave Sampler sequence");
	if (a.clicked && s->can_save)
		v->clicked = SEQUENCER_SAVE;
}

//
// The pattern
//

// `way`: -1 to the left, 1 to the right.
static void arrow(struct player_view *v, uint32_t id, float x, float way)
{
	const struct rect r = at(v, x, 11, 5, 8);
	const struct panel_use a = player_react(v, id, (struct rect){ r.x0 - 4, r.y0 - 6, r.x1 + 4, r.y1 + 6 });
	const struct color color = color_mix(player_gray(v, 0x969696), white(v), a.hover);
	const struct paint paint = panel_paint(v->p);
	const float tip = way < 0 ? r.x0 : r.x1;
	const float back = way < 0 ? r.x1 : r.x0;
	const float y = (r.y0 + r.y1) / 2;

	for (float arm = -1; arm <= 1; arm += 2) {
		const struct point points[] = { { tip, y }, { back, y + 4 * arm }, { back, y + 2.2f * arm }, { tip - 2.3f * way, y } };

		paint_polygon(&paint, points, 4, color);
	}
	player_tip(v, id, "Select sequence to Rec/Play");
}

// In the middle, or from the left if it is too long.
static void name(struct player_view *v, const struct sequencer *s)
{
	const struct rect room = at(v, 114, 4.5f, 82, 20);
	const struct panel_text style = { PANEL_FONT_BOLD, 9, s->bright ? white(v) : player_gray(v, 0x505050) };

	if (panel_width(v->p, &style, s->name, s->name_length) > room.x1 - room.x0)
		panel_write_in(v->p, &style, room, s->name, s->name_length);
	else
		player_write(v, player_middle(room), PANEL_FONT_BOLD, 9, style.color, s->name, s->name_length);
}

static void pattern(struct player_view *v, const struct sequencer *s)
{
	const struct rect cross = at(v, 185, 9, 12, 12);
	const struct rect all = at(v, 112, 5, 86, 20);
	// (Not whether the name is hovered: the cross itself takes the mouse away from it.)
	const bool deletes = s->can_delete && !s->typing && panel_mouse_in(v->p, all);
	const float shown = panel_ease(v->p, SEQUENCER_DELETE, PANEL_EASE_STATE, deletes);
	struct color color = player_gray(v, 0xa0a0a0);
	struct paint paint;

	panel_react(v->p, SEQUENCER_NAME, all, REACT_CLICK | REACT_DRAG);
	player_tip(v, SEQUENCER_NAME, "Sequence Slot:\nIndicates how sequence is saved:\n"
		"- Sequence name in white indicates the sequence is saved.\n"
		"- Gray out sequence name indicates the sequence is not saved.\n"
		"- Gray out sequence name with red circle indicates the sequence is temporarily recorded.\n"
		"Up to eight sequences can be saved.");
	if (s->typing)
		return;
	name(v, s);
	if (s->unsaved) {
		paint = panel_paint(v->p);
		paint_circle(&paint, (struct point){ v->r.x0 + 120, v->r.y0 + 15 }, 4, red());
	}
	if (deletes) {
		color = color_mix(color, white(v), player_react(v, SEQUENCER_DELETE, cross).hover);
		player_tip(v, SEQUENCER_DELETE, "Delete selected sequence");
	}
	if (shown > 0) {
		paint = panel_paint(v->p);
		mark_cross(&paint, player_middle(cross), 3.5f, 1.3f, color_fade(color, shown));
	}
}

static void length(struct player_view *v, const struct sequencer *s)
{
	const struct rect r = at(v, 213, 6, 48, 18);
	const struct panel_text style = { PANEL_FONT, 11, white(v) };
	struct paint paint;
	char bars[16];

	player_react(v, SEQUENCER_LENGTH, r);
	snprintf(bars, sizeof(bars), "%u%s", (unsigned)s->bars, s->bars == 1 ? "Bar" : "Bars");
	panel_write(v->p, &style, (struct point){ r.x0 + 5.5f, r.y0 + 8.5f }, LEFT, bars, strlen(bars));
	paint = panel_paint(v->p);
	mark_arrow_down(&paint, (struct point){ r.x1 - 4, player_middle(r).y + 0.5f }, 1, white(v));
	player_tip(v, SEQUENCER_LENGTH, "Change sequence length");
}

// A mark for each beat, and where it is now.
static void beats(struct player_view *v, const struct sequencer *s)
{
	const float w = counter(v);
	const struct rect r = at(v, BEATS, 10, w, 12);
	const uint32_t marks = (s->bars ? s->bars : 1) * 4;
	const uint32_t bright = s->bars == 1 ? 2 : 4;
	const float x = BEATS + fminf(fmaxf(s->position, 0), 1) * (w - 8);

	panel_react(v->p, SEQUENCER_BEATS, r, 0);
	panel_rect(v->p, at(v, BEATS, 13, w, 6), player_gray(v, 0x000000));
	for (uint32_t i = 0; i <= marks; i++)
		panel_rect(v->p, at(v, BEATS + 1 + (w - 3) * (float)i / (float)marks, 14, 1, 4), player_gray(v, i % bright ? 0x404040 : 0x808080));
	player_fill(v, at(v, x, 10, 8, 12), 1.5f, player_gray(v, 0x000000));
	panel_rect(v->p, at(v, x + 2, 11.5f, 4, 9), s->recording && s->playing ? color_rgb(0xfe0000) : white(v));
	player_tip(v, SEQUENCER_BEATS, "Beat Counter:\nIndicates sequence length and beats.\n"
		"During recording or playback of a sequence, a marker that indicates playback position is moving.");
}

//
// What is at the right of the counter
//

static void mode(struct player_view *v, const struct sequencer *s, uint32_t id, float x, bool on, const char *label, const char *what)
{
	const struct rect r = after(v, x, 5, id == SEQUENCER_MUTE ? 43 : 46, 20);
	const struct panel_use a = player_react(v, id, r);
	const struct color rest = color_mix(player_gray(v, 0x8c8c8c), white(v), a.hover);

	player_write(v, (struct point){ r.x0 + 23, r.y0 + 10 }, PANEL_FONT_BOLD, 10.5f,
		!s->playing ? player_gray(v, 0x484848) : on ? player_color(v, THEME_BLUE) : rest, label, strlen(label));
	player_tip(v, id, what);
}

static void metronome(struct player_view *v, const struct sequencer *s)
{
	static const struct point sign[][4] = {
		{ { 5.95f, 11 }, { 13.05f, 11 }, { 13.5f, 14 }, { 5.5f, 14 } },
		{ { 7, 4 }, { 12, 4 }, { 11.14f, 5 }, { 7.86f, 5 } },
		{ { 12, 4 }, { 13.05f, 11 }, { 12, 11 }, { 11.14f, 5 } },
		{ { 6.35f, 8.4f }, { 7.17f, 9.8f }, { 7, 11 }, { 5.95f, 11 } },
		{ { 5.3f, 4.5f }, { 6.5f, 4.5f }, { 10.3f, 11 }, { 9, 11 } },
	};
	const struct rect r = after(v, 545, 4, 19, 18);
	struct paint paint;

	player_react(v, SEQUENCER_METRONOME, r);
	player_fill(v, after(v, 545.5f, 4, 18, 18), 2, player_color(v, s->metronome ? THEME_BLUE : THEME_BTN));
	paint = panel_paint(v->p);
	for (size_t i = 0; i < sizeof(sign) / sizeof(sign[0]); i++) {
		struct point points[4];

		for (int k = 0; k < 4; k++)
			points[k] = (struct point){ r.x0 + sign[i][k].x, r.y0 + sign[i][k].y };
		paint_polygon(&paint, points, 4, white(v));
	}
	panel_rect(v->p, after(v, 553.5f, 10, 2, 1), white(v));
	panel_rect(v->p, after(v, 553.5f, 12, 2, 1), white(v));
	player_tip(v, SEQUENCER_METRONOME, "Metronome On/Off");
}

static void volume(struct player_view *v, const struct sequencer *s)
{
	player_react(v, SEQUENCER_VOLUME, after(v, 570, 4, 19, 18));
	for (uint32_t i = 0; i < 3; i++) {
		const float half = 4 + 2 * (float)i;

		panel_rect(v->p, after(v, 573 + 5 * (float)i, 13 - half, 3, 2 * half), i <= s->volume ? player_color(v, THEME_BLUE) : player_gray(v, 0x323232));
	}
	player_tip(v, SEQUENCER_VOLUME, "Metronome Volume");
}

uint32_t sequencer_show(struct panel *p, struct rect r, const struct sequencer *s)
{
	struct player_view v = { p, r, s->tips, SEQUENCER_NOTHING };

	buttons(&v, s);
	arrow(&v, SEQUENCER_PREVIOUS, 105, -1);
	arrow(&v, SEQUENCER_NEXT, 200, 1);
	pattern(&v, s);
	length(&v, s);
	beats(&v, s);
	mode(&v, s, SEQUENCER_MUTE, 445, s->mode == SAMPLER_MUTES, "MUTE", "Sequence Mute mode:\nMute Sampler sequence per Sampler Slot");
	mode(&v, s, SEQUENCER_ERASE, 488, s->mode == SAMPLER_ERASES, "ERASE", "Sequence Erase mode:\nErase Sampler sequence per Sampler Slot");
	metronome(&v, s);
	volume(&v, s);
	return v.clicked;
}
