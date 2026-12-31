#include "automix_settings.h"

#include <string.h>

#include "controls.h"

#define LETTERS 13.5f

struct rect automix_setting_place(struct rect r, enum automix_setting which)
{
	static const struct rect PLACES[AUTOMIX_SETTINGS] = { { 17, 49, 31, 63 }, { 17, 81, 31, 95 }, { 17, 113, 31, 127 }, { 36, 184, 496, 206 },
		{ 202, 228, 302, 258 } };
	const struct rect a = PLACES[which < AUTOMIX_SETTINGS ? which : 0];

	return (struct rect){ r.x0 + a.x0, r.y0 + a.y0, r.x0 + a.x1, r.y0 + a.y1 };
}

static bool tick_show(struct panel *p, struct rect r, uint32_t n, bool on, const char *name, bool lines)
{
	const struct panel_text text = { PANEL_FONT_DIALOG, LETTERS, panel_color(p, THEME_WHITE) };
	const struct rect box = automix_setting_place(r, n);
	const struct rect name_at = { r.x0 + 40, box.y0 - 2, r.x0 + 498, lines ? box.y0 + 34 : box.y1 + 2 };
	const struct panel_use use = panel_react(p, n, (struct rect){ box.x0 - 1, name_at.y0, name_at.x1, name_at.y1 }, REACT_CLICK);
	const struct look look = { panel_paint(p), p->light, true };

	control_check(&look, (struct point){ box.x0, box.y0 }, box.x1 - box.x0, panel_ease(p, n, PANEL_EASE_STATE, on));
	if (lines)
		panel_write_lines(p, &text, name_at, name, strlen(name));
	else
		panel_write_in(p, &text, name_at, name, strlen(name));
	return use.clicked;
}

enum automix_setting automix_settings_show(struct panel *p, struct rect r, const bool on[AUTOMIX_CROSSFADE])
{
	static const char *const NAMES[AUTOMIX_CROSSFADE] = { "Repeat playback", "Random playback",
		"Allow loading to deck by double-clicking an item on a Automix playlist (or pressing the Alt key + double-click)." };
	static const char TITLE[] = "Automix settings", CROSSFADE[] = "Auto crossfade manual start";
	const struct color white = panel_color(p, THEME_WHITE);
	const struct panel_text title = { PANEL_FONT_DIALOG_BOLD, 17, white }, text = { PANEL_FONT_DIALOG, LETTERS, white }, small = { PANEL_FONT_DIALOG, 13, white };
	enum automix_setting clicked = AUTOMIX_SETTINGS;

	panel_write(p, &title, (struct point){ (r.x0 + r.x1) / 2, r.y0 + 26 }, (struct point){ 0.5f, 0.5f }, TITLE, sizeof(TITLE) - 1);
	for (uint32_t n = 0; n < AUTOMIX_CROSSFADE; n++) {
		if (tick_show(p, r, n, on[n], NAMES[n], n == AUTOMIX_DOUBLE_CLICK))
			clicked = n;
	}
	panel_write(p, &text, (struct point){ r.x0 + 20, r.y0 + 172 }, (struct point){ 0, 0.5f }, CROSSFADE, sizeof(CROSSFADE) - 1);

	const struct rect ok = automix_setting_place(r, AUTOMIX_OK);
	const struct panel_use use = panel_react(p, AUTOMIX_OK, ok, REACT_CLICK);
	const struct look look = { panel_paint(p), p->light, true };

	control_button(&look, ok, use.hover, use.press);
	panel_write(p, &small, (struct point){ (ok.x0 + ok.x1) / 2, (ok.y0 + ok.y1) / 2 }, (struct point){ 0.5f, 0.5f }, "OK", 2);
	return use.clicked ? AUTOMIX_OK : clicked;
}
