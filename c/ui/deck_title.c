#include "deck_title.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"
#include "player_parts.h"

#define LINE 28.0f				// the middle of the second line
#define KEY_SHIFT 84.0f				// how wide the Dual Player's part is

static const struct point LEFT = { 0, 0.5f };

static struct point from_left(const struct player_view *v, float x, float y)
{
	return (struct point){ v->r.x0 + x, v->r.y0 + y };
}

static struct point from_right(const struct player_view *v, float x, float y)
{
	return (struct point){ v->r.x1 - x, v->r.y0 + y };
}

static void time_text(const struct player_view *v, struct point at, const char *sign, double seconds, struct color c)
{
	const long long tenths = player_tenths(seconds);
	const struct panel_text style = { PANEL_FONT, 12, c };
	char s[48];

	snprintf(s, sizeof(s), "%s%02lld:%02lld.%lld", sign, tenths / 600, tenths / 10 % 60, tenths % 10);
	panel_write(v->p, &style, at, LEFT, s, strlen(s));
}

static void texts(struct player_view *v, const struct title *t, float space)
{
	const struct color white = player_color(v, THEME_WHITE);
	const struct color gray = player_gray(v, 0x878787);
	const struct color none = player_gray(v, 0x323232);
	const struct color dim = t->loaded ? gray : none;
	const struct color bright = t->loaded ? white : none;
	const struct point time = from_right(v, 372.5f + space, LINE);
	const struct point key = from_right(v, 231.5f + space, LINE);
	const struct point tempo = from_right(v, 175.5f + space, LINE);
	const float lines[] = { time.x, key.x, tempo.x };
	char bpm[32] = "--.--";

	if (t->loaded) {
		const struct panel_text bold = { PANEL_FONT_BOLD, 16.2f, white };
		const struct panel_text plain = { PANEL_FONT, 12.25f, gray };

		player_long(v, DECK_TITLE_NAME, &bold, from_left(v, 49.5f, 8.3f), time.x - 8, t->name.s, t->name.length);
		player_long(v, DECK_TITLE_ARTIST, &plain, from_left(v, 49.5f, 28.7f), time.x - 8, t->artist.s, t->artist.length);
	}
	for (int i = 0; i < 3; i++) {
		const float x = floorf(lines[i]);

		panel_rect(v->p, (struct rect){ x, v->r.y0 + 21, x + 1, v->r.y0 + 36 }, player_color(v, THEME_OFF));
	}
	time_text(v, (struct point){ time.x + 22, time.y }, "-", t->loaded ? t->remaining : 0, t->remaining_first ? bright : dim);
	time_text(v, (struct point){ time.x + 79.5f, time.y }, "", t->loaded ? t->elapsed : 0, t->remaining_first ? dim : bright);
	player_react(v, DECK_TITLE_TIME, (struct rect){ time.x + 4, v->r.y0 + 19, key.x - 4, v->r.y0 + 38 });
	player_tip(v, DECK_TITLE_TIME, "Switch Time/Remain");
	if (!t->loaded)
		return;
	if (t->key.length)
		player_write(v, (struct point){ (key.x + tempo.x) / 2, key.y }, PANEL_FONT, 12, white, t->key.s, t->key.length);
	if (t->bpm > 0)
		snprintf(bpm, sizeof(bpm), "%.2f", t->bpm);
	player_write(v, (struct point){ tempo.x + 38.5f, tempo.y }, PANEL_FONT, 12, white, bpm, strlen(bpm));
}

// `x` is from the right.
static struct rect place(const struct player_view *v, float x, float y)
{
	const struct point at = from_right(v, x, y);

	return (struct rect){ at.x, at.y, at.x + 70, at.y + 16 };
}

// Blue while it is on.
static void sync(struct player_view *v, uint32_t id, struct rect r, bool on, const char *label, const char *what)
{
	const struct panel_use a = player_react(v, id, r);

	if (on)
		player_fill(v, r, 2, player_color(v, THEME_BLUE));
	else
		player_face(v, r, 2, &a, player_color(v, THEME_BTN), player_color(v, THEME_BG2));
	player_caption(v, player_middle(r), 0.5f, player_color(v, THEME_WHITE), label);
	player_tip(v, id, what);
}

// Only an edge, which is blue while this deck is it.
static void master(struct player_view *v, bool on)
{
	const struct rect r = place(v, 75, 20);
	const struct panel_use a = player_react(v, DECK_TITLE_MASTER, r);
	struct paint paint;

	player_fill(v, r, 2, color_mix(player_color(v, THEME_BG), player_gray(v, 0x1a1a1a), a.hover));
	paint = panel_paint(v->p);
	paint_outline_inside(&paint, r, 2, 1, player_color(v, on ? THEME_BLUE : THEME_OFF));
	player_caption(v, player_middle(r), 0.5f, player_color(v, THEME_WHITE), "MASTER");
	player_tip(v, DECK_TITLE_MASTER, "Click here to set this deck as a master for Sync.");
}

static void key_shift(struct player_view *v, const struct deck_title *t)
{
	const struct rect lower = player_around(from_right(v, 154, LINE), 14, 16);
	const struct rect higher = player_around(from_right(v, 94, LINE), 14, 16);
	const struct color white = player_color(v, THEME_WHITE);
	const struct color c = t->track.loaded ? white : player_gray(v, 0x3c3c3c);
	struct paint paint;

	player_react(v, DECK_TITLE_KEY_LOWER, lower);
	player_react(v, DECK_TITLE_KEY_HIGHER, higher);
	paint = panel_paint(v->p);
	mark_chevron(&paint, player_middle(lower), 1, -1, c);
	mark_chevron(&paint, player_middle(higher), 1, 1, c);
	player_tip(v, DECK_TITLE_KEY_LOWER, "Key Shift:\nLower the key by a semitone.");
	player_tip(v, DECK_TITLE_KEY_HIGHER, "Key Shift:\nRaise the key by a semitone.");
	if (!t->track.loaded)
		return;
	if (t->track.key.length)
		player_write(v, from_right(v, 136.5f, LINE), PANEL_FONT_BOLD, 10.5f, white, t->track.key.s, t->track.key.length);
	player_write(v, from_right(v, 109, LINE), PANEL_FONT_BOLD, 10.5f, white, t->shift.s, t->shift.length);
	if (panel_react(v->p, DECK_TITLE_KEY_RESET, player_around(from_right(v, 123.5f, LINE), 45, 16), REACT_CLICK).double_clicked)
		v->clicked = DECK_TITLE_KEY_RESET;
	player_tip(v, DECK_TITLE_KEY_RESET, "Key Reset:\nDouble click here to reset the key.");
}

uint32_t deck_title_show(struct panel *p, struct rect r, const struct deck_title *t)
{
	const struct title *track = &t->track;
	struct player_view v = { p, r, track->tips, DECK_TITLE_NOTHING };
	const struct point art = from_left(&v, 5, 0);

	player_artwork(&v, DECK_TITLE_ARTWORK, (struct rect){ art.x, art.y, art.x + 36, art.y + 36 }, track->loaded,
		&(struct player_photo){ track->artwork, track->artwork_size, track->artwork_tint });
	texts(&v, track, t->dual ? KEY_SHIFT : 0);
	sync(&v, DECK_TITLE_SYNC, place(&v, 75, 0), t->sync, "BEAT SYNC", "On/Off Sync.");
	master(&v, t->master);
	if (t->dual) {
		sync(&v, DECK_TITLE_KEY_SYNC, place(&v, 159, 0), t->key_sync, "KEY SYNC", "On/Off Key Sync.");
		key_shift(&v, t);
	}
	return v.clicked;
}
