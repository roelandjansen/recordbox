#include "perf_deck.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

// The tips of these show always.
static struct player_view view(struct panel *p, struct rect r)
{
	return (struct player_view){ p, r, true, 0 };
}

uint32_t perf_stems_show(struct panel *p, struct rect r, bool right, const struct perf_stems *s)
{
	struct player_view v = view(p, r);
	const uint32_t count = s->no_bass ? STEM_COUNT - 1 : STEM_COUNT;
	const float size = 11 / 1.1172f;
	float x = right ? r.x0 + 46 : r.x1 - 50 * (float)count;

	panel_rect(p, r, player_color(&v, THEME_BG2));
	player_write(&v, (struct point){ x - 27, r.y0 + 9 }, PANEL_FONT, size, player_gray(&v, 0x8c8c8c), s->solo ? "SOLO" : "MUTE", 4);
	for (uint32_t i = 0; i < STEM_COUNT; i++) {
		if (i == STEM_BASS && s->no_bass)
			continue;
		player_stem(&v, PERF_STEMS_PART + i, (struct rect){ x, r.y0 + 1, x + 45, r.y0 + 17 }, i, s->lit[i], size);
		x += 50;
	}
	return s->loaded ? v.clicked : PERF_STEMS_NOTHING;
}

// Returns whether it was pressed, or for effects clicked.
static bool pad(struct player_view *v, const struct perf_stems *s, uint32_t stem, bool effects, struct rect r)
{
	const uint32_t id = (effects ? PERF_STEMS_EFFECTS : PERF_STEMS_PART) + stem;
	const char *name = player_stem_name(stem);
	const bool there = stem != STEM_BASS || !s->no_bass;
	const bool on = there && (effects ? s->effects[stem] : s->lit[stem]);
	const float y = player_middle(r).y;
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK);
	const struct panel_text style = { PANEL_FONT, 11.5f, !there || !s->loaded ? player_color(v, THEME_OFF) :
		on ? color_rgb(0x3c8cff) : player_color(v, THEME_WHITE) };
	char text[200];

	panel_rect(v->p, r, color_mix(player_gray(v, 0x0a0a0a), player_gray(v, 0x1a1a1a), there ? a.hover : 0));
	if (on)
		panel_outline(v->p, r, 1, player_color(v, THEME_BLUE));
	panel_rect(v->p, (struct rect){ r.x0 + 3, y - 4, r.x0 + 11, y + 4 }, color_dim(player_stem_color(stem), there && s->loaded ? 1 : 0.5f));
	snprintf(text, sizeof(text), "%s%s", effects ? "FX " : "", name);
	panel_write(v->p, &style, (struct point){ r.x0 + 15, y }, (struct point){ 0, 0.5f }, text, strlen(text));
	if (!effects)
		return a.pressed && there && s->loaded;
	snprintf(text, sizeof(text), "STEM FX (%s):\nSet when applying effects to the %s Stem.\n"
		"(recordbox has no effects yet: the switch is kept but does nothing.)", name, name);
	player_tip(v, id, text);
	return a.clicked && there;
}

// First the parts, then their effects: below them, or on their right.
uint32_t perf_stems_pads(struct panel *p, struct rect r, bool column, bool low, const struct perf_stems *s)
{
	struct player_view v = view(p, r);
	const float pitch = column ? 20.25f : low ? 20 : 22.33f;
	const float h = column || low ? 17.5f : 20;
	const float w = column ? r.x1 - r.x0 : floorf((r.x1 - r.x0 - 2) / 2);
	uint32_t pressed = PERF_STEMS_NOTHING;

	for (uint32_t i = 0; i < STEM_COUNT; i++) {
		for (uint32_t k = 0; k < 2; k++) {
			const float x = r.x0 + (column ? 0 : (float)k * (w + 2));
			const float y = r.y0 + (float)(column ? k * STEM_COUNT + i : i) * pitch;

			if (pad(&v, s, i, k == 1, (struct rect){ x, y, x + w, y + h }))
				pressed = (k ? PERF_STEMS_EFFECTS : PERF_STEMS_PART) + i;
		}
	}
	return pressed;
}

static void pads_mark(const struct player_view *v, struct point at, struct color c)
{
	for (int i = 0; i < 4; i++) {
		const struct point corner = { at.x + (i % 2 ? 3.5f : -3.5f), at.y + (i / 2 ? 3.5f : -3.5f) };

		player_fill(v, player_around(corner, 5, 5), 0.5f, c);
	}
}

static void grid_mark(const struct player_view *v, struct point at, struct color c)
{
	static const float lines[] = { -5.4f, -3, 0, 3, 5.4f };

	for (int i = 0; i < 5; i++)
		panel_rect(v->p, player_around((struct point){ at.x + lines[i], at.y }, i == 2 ? 2.4f : 1.2f, i == 2 ? 12 : 9.6f), c);
}

uint32_t perf_tabs_show(struct panel *p, struct rect r, uint32_t on)
{
	struct player_view v = view(p, r);
	const float middle = player_middle(r).y;

	for (uint32_t tab = PERF_TAB_PADS; tab <= PERF_TAB_GRID; tab++) {
		const bool first = tab == PERF_TAB_PADS;
		const struct rect half = { r.x0, first ? r.y0 : middle, r.x1, first ? middle : r.y1 };
		const struct panel_use a = player_react(&v, tab, half);
		const struct color c = tab == on ? player_color(&v, THEME_WHITE) : color_mix(player_gray(&v, 0x646464), player_gray(&v, 0x969696), a.hover);

		panel_rect(p, half, player_color(&v, tab == on ? THEME_BG2 : THEME_BG1));
		if (first)
			pads_mark(&v, player_middle(half), c);
		else
			grid_mark(&v, player_middle(half), c);
		player_tip(&v, tab, first ? "PAD" : "GRID");
	}
	return v.clicked;
}
