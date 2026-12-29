#include "simple.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "player_parts.h"

#define LINE 16.2f				// the middle of the texts

// Places are rekordbox's in a window of 1512 points, and move apart as it gets wider, as in a single player.
static float across(const struct player_view *v, float x)
{
	return v->r.x0 + 80 + (x - 80) * ((v->r.x1 - v->r.x0 - 292) / 1220);
}

static struct point below(const struct player_view *v, float x, float y)
{
	return (struct point){ x, v->r.y0 + y };
}

static void backs(const struct player_view *v)
{
	const struct rect r = v->r;
	const struct color c = player_color(v, THEME_BG2);

	panel_rect(v->p, r, player_color(v, THEME_BG));
	panel_rect(v->p, (struct rect){ r.x0, r.y0 + 1, r.x0 + 58, r.y1 }, c);
	// Of the sheet.
	panel_rect(v->p, (struct rect){ r.x1 - 209, r.y0 + 1, r.x1 - 3, r.y1 }, c);
}

static void play(struct player_view *v, bool playing)
{
	const struct point at = below(v, v->r.x0 + 29, 30);
	const struct panel_use a = player_react(v, SIMPLE_PLAY, player_around(at, 42, 42));

	player_play(v, at, 40, playing, a.hover, a.press);
	player_tip(v, SIMPLE_PLAY, "Play/Pause");
}

static void texts(struct player_view *v, const struct title *t)
{
	const struct color white = player_color(v, THEME_WHITE);
	const struct color gray = player_gray(v, 0x878787);
	const struct color off = player_color(v, THEME_OFF);
	const struct color dim = t->loaded ? gray : off;
	const struct color bright = t->loaded ? white : off;
	const float lines[] = { across(v, 640), across(v, 1011), across(v, 1168), across(v, 1224) };
	const float artist = lines[0];
	const float time = lines[1];
	const float key = lines[2];
	char bpm[32] = "--.--";

	if (t->loaded) {
		const struct panel_text bold = { PANEL_FONT_BOLD, 16.2f, white };
		const struct panel_text plain = { PANEL_FONT, 12.25f, gray };

		player_long(v, SIMPLE_NAME, &bold, below(v, v->r.x0 + 119.3f, 16.3f), artist - 8, t->name.s, t->name.length);
		player_long(v, SIMPLE_ARTIST, &plain, below(v, artist + 16.5f, 16.7f), time - 8, t->artist.s, t->artist.length);
	}
	for (int i = 0; i < 4; i++) {
		const float x = floorf(lines[i]);

		panel_rect(v->p, (struct rect){ x, v->r.y0 + 8, x + 1, v->r.y0 + 24.5f }, off);
	}
	player_time(v, below(v, time + 20.5f, 15.4f), "-", t->loaded ? t->remaining : 0, t->remaining_first ? bright : dim);
	player_time(v, below(v, time + 89, 15.4f), "", t->loaded ? t->elapsed : 0, t->remaining_first ? dim : bright);
	player_react(v, SIMPLE_TIME, (struct rect){ time, v->r.y0 + 6, key, v->r.y0 + 27 });
	player_tip(v, SIMPLE_TIME, "Switch Time/Remain");
	if (!t->loaded)
		return;
	if (t->key.length)
		player_write(v, below(v, (key + lines[3]) / 2 + 0.5f, LINE), PANEL_FONT, 13, white, t->key.s, t->key.length);
	if (t->bpm > 0)
		snprintf(bpm, sizeof(bpm), "%.2f", t->bpm);
	player_write(v, below(v, across(v, 1263), LINE), PANEL_FONT, 13, white, bpm, strlen(bpm));
}

uint32_t simple_show(struct panel *p, struct rect r, const struct simple *s)
{
	const struct title *t = &s->track;
	struct player_view v = { p, r, t->tips, SIMPLE_NOTHING };
	const struct point art = below(&v, r.x0 + 66, 6);

	backs(&v);
	play(&v, s->playing);
	player_artwork(&v, SIMPLE_ARTWORK, (struct rect){ art.x, art.y, art.x + 48, art.y + 48 }, t->loaded,
		&(struct player_photo){ t->artwork, t->artwork_size, t->artwork_tint });
	texts(&v, t);
	return v.clicked;
}
