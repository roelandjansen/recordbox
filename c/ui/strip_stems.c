#include "strip_stems.h"

#include <stdio.h>
#include <string.h>

#include "strip_parts.h"

// These buttons are higher than those of the other tabs.
static struct rect box(const struct player_view *v, float x, float w, float h)
{
	return player_around(strip_place(v, x), w, h);
}

static void button(struct player_view *v, uint32_t id, struct rect r, const char *label, const char *what)
{
	const struct panel_use a = player_react(v, id, r);

	player_face(v, r, 2, &a, player_color(v, THEME_BTN), player_color(v, THEME_BG2));
	player_caption(v, player_middle(r), 0.5f, player_color(v, THEME_WHITE), label);
	player_tip(v, id, what);
}

// One that sounds is in its colour.
static void part(struct player_view *v, const struct strip_stems *s, uint32_t stem, float x)
{
	static const struct {
		const char *name;
		uint32_t color;
	} parts[STRIP_STEM_COUNT] = { { "VOCAL", 0x02da0c }, { "INST", 0xda1b02 }, { "BASS", 0xd20090 }, { "DRUMS", 0x4655ff } };
	const uint32_t id = STRIP_STEMS_PART + stem;
	const char *name = parts[stem].name;
	const struct rect r = box(v, x, 44, 17);
	const struct color color = s->lit[stem] ? color_rgb(parts[stem].color) : player_gray(v, 0x8c8c8c);
	const struct panel_use a = player_react(v, id, r);
	char text[160];

	player_fill(v, r, 1, color_mix(player_gray(v, 0x0f0f0f), player_gray(v, 0x1e1e1e), a.hover));
	if (s->lit[stem]) {
		const struct paint paint = panel_paint(v->p);

		paint_outline_inside(&paint, r, 1, 1, color);
	}
	player_write(v, player_middle(r), PANEL_FONT, 10, color, name, strlen(name));
	snprintf(text, sizeof(text), "STEM MUTE (%s):\nThe %s Stem is output when set to on. The %s Stem is muted when set to off.", name, name, name);
	player_tip(v, id, text);
}

static void parts(struct player_view *v, const struct strip_stems *s)
{
	const struct panel_text style = { PANEL_FONT, 10, player_gray(v, 0x8c8c8c) };
	float x = 474;

	panel_write(v->p, &style, strip_place(v, 438), (struct point){ 1, 0.5f }, s->solo ? "SOLO" : "MUTE", 4);
	for (uint32_t i = 0; i < STRIP_STEM_COUNT; i++) {
		if (i == STRIP_BASS && s->no_bass)
			continue;
		part(v, s, i, x);
		x += 50;
	}
	if (!s->loaded)
		v->clicked = 0;
}

// Up to `right`. What does not fit is in the tip.
static void status(struct player_view *v, const struct strip_stems *s, float right)
{
	const struct panel_text style = { PANEL_FONT, 11.5f, player_color(v, s->error ? THEME_CAUTION_TX : THEME_DIM2) };
	const struct point at = strip_place(v, 700);
	const bool cut = panel_write_in(v->p, &style, (struct rect){ at.x, at.y - 9, right, at.y + 9 }, s->status, s->status_length);
	char text[1024];

	if (!cut && !s->about)
		return;
	panel_react(v->p, STRIP_STEMS_ABOUT, (struct rect){ at.x, at.y - 9, at.x + 360, at.y + 9 }, 0);
	snprintf(text, sizeof(text), "%.*s%s%.*s", cut ? (int)s->status_length : 0, s->status, cut && s->about ? "\n\n" : "",
		s->about ? (int)s->about_length : 0, s->about ? s->about : "");
	player_tip(v, STRIP_STEMS_ABOUT, text);
}

uint32_t strip_stems_show(struct panel *p, struct rect r, const struct strip_stems *s)
{
	struct player_view v = { p, r, s->tips, 0 };
	const struct rect stop = box(&v, 1165, 54, 26);
	const struct rect separate = box(&v, 1150, 84, 26);
	const struct rect back = box(&v, 1222.5f, 40, 26);
	const bool can_separate = !s->busy && !s->separated && s->loaded;

	parts(&v, s);
	status(&v, s, (s->busy ? stop.x0 : can_separate ? separate.x0 : back.x0) - 8);
	if (s->busy)
		button(&v, STRIP_STEMS_STOP, stop, "STOP", "Stop");
	else if (can_separate)
		button(&v, STRIP_STEMS_SEPARATE, separate, "SEPARATE", "Split this track into vocal, instrument, bass and drum parts");
	button(&v, STRIP_STEMS_EXPORT, box(&v, 370, 64, 20), "EXPORT", "Export the vocals or the instrumental of this track as a new track");
	player_toggle(&v, STRIP_STEMS_BACK, back, false, "BACK", "Back to the cue and loop controls");
	return v.clicked;
}
