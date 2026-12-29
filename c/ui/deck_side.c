#include "deck_side.h"

#include <stdio.h>
#include <string.h>

#include "marks.h"
#include "player_parts.h"

// The places are from the left top of both decks, measured from rekordbox's.
struct places {
	float cue;
	float play;
	float jump;
	float gain;			// the number
	float knob;
	float gain_name;
	float bands;
};

static struct point place(const struct player_view *v, float x, float y)
{
	return (struct point){ v->r.x0 + x, v->r.y0 + y };
}

static struct rect tile(const struct player_view *v, float x, float y, float w, float h)
{
	return (struct rect){ v->r.x0 + x, v->r.y0 + y, v->r.x0 + x + w, v->r.y0 + y + h };
}

static void jumps(struct player_view *v, float y, const struct deck_side *d)
{
	const struct color rest = player_color(v, THEME_BTN);
	const struct color white = player_color(v, THEME_WHITE);
	const struct rect r = tile(v, 8, y + 26, 54, 27);
	struct panel_use a;
	struct paint paint;

	for (uint32_t i = 0; i < 2; i++) {
		const struct rect b = tile(v, i ? 37 : 8, y, 25, 22);

		paint = player_sign(v, DECK_SIDE_BACK + i, b, rest, i ? "Jump Forward" : "Jump Reverse");
		mark_chevron(&paint, player_middle(b), 1.35f, i ? 1 : -1, white);
	}
	a = player_react(v, DECK_SIDE_LENGTH, r);
	panel_rect(v->p, r, color_mix(rest, player_lighter(rest), a.hover));
	player_write(v, place(v, 35, y + 34.7f), PANEL_FONT_BOLD, 9, white, d->jump, d->jump_length);
	paint = panel_paint(v->p);
	mark_arrow_down(&paint, place(v, 35.75f, y + 46.5f), 1, white);
	player_tip(v, DECK_SIDE_LENGTH, "Select the beat/bar length jumping from the current position.");
}

static void gain(struct player_view *v, const struct places *y, const struct deck_side *d)
{
	static const char name[] = "A-GAIN";
	const struct color c = player_gray(v, d->loaded ? 0x686868 : 0x454545);
	const struct point knob = place(v, 97, y->knob);
	struct paint paint;
	char s[32];

	snprintf(s, sizeof(s), "%.1fdB", d->gain);
	player_write(v, place(v, 97, y->gain), PANEL_FONT_BOLD, 9, c, s, strlen(s));
	player_write(v, place(v, 97, y->gain_name), PANEL_FONT_BOLD, 9, c, name, sizeof(name) - 1);
	panel_react(v->p, DECK_SIDE_GAIN, player_around(knob, 26, 26), REACT_CLICK | REACT_DRAG);
	paint = panel_paint(v->p);
	mark_gain(&paint, knob, d->gain_angle, d->loaded);
	player_tip(v, DECK_SIDE_GAIN, "Auto Gain knob:\nAdjusts Auto Gain value.");
}

static void bands(struct player_view *v, float y, const struct deck_side *d)
{
	static const struct {
		const char *label;
		const char *tip;
	} buttons[DECK_SIDE_BANDS] = {
		{ "HIGH", "Kill Switch (High):\nSwitches the high frequency of the audio off." },
		{ "MID", "Kill Switch (Mid):\nSwitches the mid frequency of the audio off." },
		{ "LOW", "Kill Switch (Low):\nSwitches the low frequency of the audio off." },
	};
	const struct color rest = player_color(v, THEME_BTN);

	for (uint32_t i = 0; i < DECK_SIDE_BANDS; i++) {
		const uint32_t id = DECK_SIDE_HIGH + i;
		const struct rect r = tile(v, 79, y + 20 * (float)i, 36, 16);
		const struct panel_use a = player_react(v, id, r);

		player_fill(v, r, 2, color_mix(rest, player_lighter(rest), a.hover));
		if (d->off[i]) {
			const struct paint paint = panel_paint(v->p);

			paint_outline_inside(&paint, r, 2, 1, player_color(v, THEME_BLUE));
		}
		player_caption(v, player_middle(r), 0.5f, player_color(v, THEME_WHITE), buttons[i].label);
		player_tip(v, id, buttons[i].tip);
	}
}

struct deck_side_use deck_side_show(struct panel *p, struct rect r, const struct deck_side *d)
{
	static const struct places places[2][2] = {
		{ { .cue = 57, .play = 107 }, { .cue = 273, .play = 323 } },
		{
			{ .cue = 48, .play = 86, .jump = 112, .gain = 29.8f, .knob = 47.5f, .gain_name = 64, .bands = 79 },
			{ .cue = 290, .play = 328, .jump = 211, .gain = 309.8f, .knob = 328, .gain_name = 344, .bands = 241 },
		},
	};
	const struct places *y = &places[d->dual][d->lower];
	const float x = d->dual ? 35 : 38;
	const float size = d->dual ? 32 : 40;
	struct player_view v = { p, r, d->tips, DECK_SIDE_NOTHING };
	const struct point cue = place(&v, x, y->cue);
	const struct point play = place(&v, x, y->play);
	struct panel_use a;
	struct panel_use b;

	a = panel_react(p, DECK_SIDE_CUE, player_around(cue, size + 2, size + 2), REACT_CLICK | REACT_DRAG);
	player_cue(&v, cue, size, d->cue_lit, d->loaded, panel_ease(p, DECK_SIDE_CUE, PANEL_EASE_HOVER, a.hovered), a.press);
	player_tip(&v, DECK_SIDE_CUE, "Set a Cue point if you click during pause. \nMove to the Cue point if you click during playback.");
	b = player_react(&v, DECK_SIDE_PLAY, player_around(play, size + 2, size + 2));
	player_play(&v, play, size, d->playing, b.hover, b.press);
	player_tip(&v, DECK_SIDE_PLAY, "Play/Pause");
	if (d->dual) {
		jumps(&v, y->jump, d);
		gain(&v, y, d);
		bands(&v, y->bands, d);
	}
	return (struct deck_side_use){ v.clicked, a.pressed, a.held };
}
