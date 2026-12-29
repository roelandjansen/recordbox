#include "merge_fx.h"

#include <math.h>
#include <stdio.h>

#include "marks.h"

static struct rect at(struct rect unit, float x, float y, float w, float h)
{
	return (struct rect){ unit.x0 + x, unit.y0 + y, unit.x0 + x + w, unit.y0 + y + h };
}

// The two parts of a button with a list: only their outer corners are round.
static void half(const struct player_view *v, struct rect r, bool left, struct color c)
{
	struct rect inner = r;

	if (left)
		inner.x0 = r.x1 - 3;
	else
		inner.x1 = r.x0 + 3;
	player_fill(v, r, 2, c);
	panel_rect(v->p, inner, c);
}

// Returns whether the knob was turned.
static bool unit(struct player_view *v, struct rect r, uint32_t n, struct merge_fx_unit *u, bool four_decks)
{
	const bool light = v->p->light;
	const struct panel_text title = { PANEL_FONT_BOLD, 12.5f, color_rgb(light ? 0x000000 : 0x878787) };
	const uint32_t first = MERGE_FX_NEXT * n;
	const char name[] = { 'M', 'F', 'X', (char)('1' + n) };
	const char text[] = { 'M', 'E', 'R', 'G', 'E', ' ', 'F', 'X', ' ', (char)('1' + u->selected) };
	const struct rect button = at(r, 120, 6, 70, 18);
	const struct rect list = at(r, 190, 6, 16, 18);
	const struct point knob = { r.x0 + 236, r.y0 + 15 };
	const struct color rest = player_color(v, THEME_BTN);
	struct panel_use a;
	struct paint paint;

	panel_rect(v->p, r, color_rgb(light ? 0xf0f0f0 : 0x1e1e1e));
	panel_write(v->p, &title, (struct point){ r.x0 + 10, r.y0 + 15 }, (struct point){ 0, 0.5f }, name, 4);
	for (uint32_t i = 0; i < 2; i++) {
		const char number = (char)('1' + n + 2 * i);

		fx_button(v, first + MERGE_FX_DECK + i, at(r, 64 + 20 * (float)i, 6, 18, 18), 9, (struct fx_text){ &number, 1 },
			u->upper == (i == 1), !u->on && (i == 0 || four_decks), "Sets the deck to apply MERGE FX.");
	}

	a = player_react(v, first + MERGE_FX_SWITCH, button);
	half(v, button, true, u->on ? player_color(v, THEME_BLUE) : color_mix(rest, player_lighter(rest), a.hover));
	fx_write(v, button, 9, u->on ? color_rgb(0xffffff) : player_color(v, THEME_WHITE), (struct fx_text){ text, sizeof(text) });
	player_tip(v, first + MERGE_FX_SWITCH, "Switch MERGE FX on or off. Shift-click to cancel.");
	a = player_react(v, first + MERGE_FX_LIST, list);
	half(v, list, false, color_mix(rest, player_lighter(rest), a.hover));
	paint = panel_paint(v->p);
	mark_arrow_down(&paint, player_middle(list), 0.85f, player_color(v, THEME_WHITE));
	player_tip(v, first + MERGE_FX_LIST, "Select the MERGE FX type.");

	if (u->on)
		return fx_knob(v, first + MERGE_FX_KNOB, knob, 9.6f, true, &u->value, NULL).changed;
	// It goes back to the middle when it is switched off.
	fx_knob_still(v, knob, 9.6f, 0.5f, player_color(v, THEME_OFF));
	return false;
}

// Of the samples. The knob goes in steps too small to see, so that Shift can turn it slowly.
static bool volume(struct player_view *v, struct rect r, float *db)
{
	static const char label[] = "SAMPLE VOL";
	const struct color white = player_color(v, THEME_WHITE);
	const struct panel_text style = { PANEL_FONT_BOLD, 9, white };
	const float y = player_middle(r).y;
	const struct point from = { r.x0 + 78, y - 0.5f };
	const struct paint paint = panel_paint(v->p);
	float value = (*db + 12) / 24;
	bool changed;
	char text[32];

	paint_straight(&paint, from, (struct point){ from.x + 6, from.y }, 1, white);
	panel_write(v->p, &style, (struct point){ r.x0 + 73, y }, (struct point){ 1, 0.5f }, label, sizeof(label) - 1);
	changed = fx_knob(v, MERGE_FX_VOLUME, (struct point){ r.x0 + 97, y }, 7.6f, true, &value, "Volume of the samples of MERGE FX.").changed;
	if (changed)
		*db = value * 24 - 12;
	// (Never "-0.0".)
	snprintf(text, sizeof(text), "%+.1fdB", (double)(roundf(*db * 10) / 10 + 0.0f));
	fx_write(v, player_around((struct point){ r.x1 - 22.5f, y }, 45, 20), 8.5f, white, fx_word(text));
	return changed;
}

struct merge_fx_use merge_fx_show(struct panel *p, struct rect r, struct merge_fx *f)
{
	struct player_view v = { p, r, f->tips, MERGE_FX_NOTHING };
	const float middle = floorf((r.x1 - r.x0) * 0.5f);
	const float bottom = r.y1 - 3;
	const struct rect gear = { r.x1 - 29, r.y0 + 6, r.x1 - 11, r.y0 + 24 };
	const struct color rest = player_color(&v, THEME_BTN);
	uint32_t turned = MERGE_FX_NOTHING;
	struct color back;
	struct panel_use a;
	struct paint paint;

	panel_rect(p, r, player_color(&v, THEME_BG));
	for (uint32_t n = 0; n < 2; n++) {
		const float x = r.x0 + (n ? middle + 1 : 0);

		if (unit(&v, (struct rect){ x, r.y0, x + middle - 1, bottom }, n, &f->units[n], f->four_decks))
			turned = MERGE_FX_NEXT * n + MERGE_FX_KNOB;
	}
	if (volume(&v, (struct rect){ r.x1 - 196, r.y0, r.x1 - 44, bottom }, &f->volume))
		turned = MERGE_FX_VOLUME;
	a = player_react(&v, MERGE_FX_SETTINGS, gear);
	back = color_mix(rest, player_lighter(rest), a.hover);
	player_fill(&v, gear, 2, back);
	paint = panel_paint(p);
	mark_gear(&paint, player_middle(gear), 0.86f, player_color(&v, THEME_WHITE), back);
	player_tip(&v, MERGE_FX_SETTINGS, "MERGE FX settings.");
	return (struct merge_fx_use){ v.clicked, turned };
}
