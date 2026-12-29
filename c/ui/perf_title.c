#include "perf_title.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"
#include "player_parts.h"

#define FONT(height) ((height) / 1.1172f)	// for a height with that of its longest letters
#define KEY_LINE 32.0f				// from the top of the buttons
#define CAPTION 8.5f
#define RATE_TIP "Sync rate: follow the master at half, the same or double its tempo."

// Where things are, from the left top; those of the times are from the right.
struct places {
	float buttons;			// their top
	struct point number;
	struct point artwork;
	float artwork_size;
	float texts;
	float name;			// the middles of the lines
	float artist;
	float name_size;		// of the letters
	float artist_size;
	enum panel_font artist_font;
	float bpm;			// its right
	float key;
	float times;
	float remaining;		// their right
	float elapsed;
	float times_size;
};

static const struct places PLACES[PERF_TITLE_LAYOUTS] = {
	[PERF_TITLE_TWO] = { 8, { 13.5f, 13.75f }, { 25, 11 }, 34, 64, 19, 38, 18, 14, PANEL_FONT, 223, 228, 36.25f, 245.5f, 191, 16 },
	[PERF_TITLE_TWO_HIGH] = { 6, { 10.5f, 10.75f }, { 25, 7 }, 34, 64, 15, 36, 18, 12, PANEL_FONT_BOLD, 170, 175, 34.25f, 245.5f, 191, 16 },
	[PERF_TITLE_FOUR] = { 2, { 13.5f, 13.75f }, { 25, 7 }, 30, 60, 14, 32, 16, 12, PANEL_FONT, 202, 207, 31.5f, 240, 192.5f, 14 },
	[PERF_TITLE_FOUR_HIGH] = { 6, { 13.5f, 13.75f }, { 25, 11 }, 30, 60, 18, 36, 16, 12, PANEL_FONT, 188, 193, 35.5f, 240, 192.5f, 14 },
	[PERF_TITLE_FOUR_SIMPLE] = { 8, { 13.5f, 13.75f }, { 25, 11 }, 34, 64, 19, 37, 18, 14, PANEL_FONT, 223, 228, 36.25f, 245.5f, 191, 16 },
	[PERF_TITLE_BROWSE] = { 6, { 13.5f, 13.75f }, { 25, 11 }, 34, 64, 19, 37, 18, 14, PANEL_FONT, 223, 228, 35.25f, 245.5f, 191, 16 },
};

static const struct point LEFT = { 0, 0.5f };
static const struct point RIGHT = { 1, 0.5f };

static const struct places *places_of(uint32_t layout)
{
	return &PLACES[layout < PERF_TITLE_LAYOUTS ? layout : PERF_TITLE_TWO];
}

float perf_title_buttons(uint32_t layout)
{
	return places_of(layout)->buttons;
}

static struct point from_left(const struct player_view *v, float x, float y)
{
	return (struct point){ v->r.x0 + x, v->r.y0 + y };
}

static struct point from_right(const struct player_view *v, float x, float y)
{
	return (struct point){ v->r.x1 - x, v->r.y0 + y };
}

static struct rect at(struct point corner, float w, float h)
{
	return (struct rect){ corner.x, corner.y, corner.x + w, corner.y + h };
}

static struct color white(const struct player_view *v)
{
	return player_color(v, THEME_WHITE);
}

static struct rect join(struct rect a, struct rect b)
{
	return (struct rect){ fminf(a.x0, b.x0), fminf(a.y0, b.y0), fmaxf(a.x1, b.x1), fmaxf(a.y1, b.y1) };
}

static void name_and_artist(struct player_view *v, const struct perf_title *t, const struct places *g)
{
	static const char none[] = "Not Loaded.";
	const struct title *track = &t->track;
	const struct rect art = at(from_left(v, g->artwork.x, g->artwork.y), g->artwork_size, g->artwork_size);
	const float w = fmaxf(v->r.x1 - v->r.x0 - 300 - g->texts, 60);
	const struct point corner = from_left(v, g->texts, 0);
	const struct rect texts = { corner.x, corner.y, corner.x + w, v->r.y1 };
	const struct panel_text name = { PANEL_FONT_BOLD, FONT(g->name_size), white(v) };
	const struct panel_text artist = { g->artist_font, FONT(g->artist_size), player_gray(v, 0x8c8c8c) };

	player_artwork(v, PERF_TITLE_ARTWORK, art, track->loaded && !t->hidden,
		&(struct player_photo){ track->artwork, track->artwork_size, track->artwork_tint });
	player_react(v, PERF_TITLE_LOAD, join(art, texts));
	player_tip(v, PERF_TITLE_LOAD, "Load to the Deck:\n- Select a track and click here.\n- Drag & Drop a track here.");
	if (!track->loaded) {
		const struct panel_text dim = { PANEL_FONT_BOLD, FONT(g->name_size), player_gray(v, 0x323232) };

		panel_write(v->p, &dim, from_left(v, g->texts, g->name), LEFT, none, sizeof(none) - 1);
		return;
	}
	if (panel_react(v->p, PERF_TITLE_DRAG, at(from_left(v, g->texts, 4), fminf(w, 240), g->name + 8), REACT_CLICK | REACT_DRAG).clicked)
		v->clicked = PERF_TITLE_LOAD;
	if (t->hidden)
		return;
	player_long(v, PERF_TITLE_NAME, &name, from_left(v, g->texts, g->name), texts.x1, track->name.s, track->name.length);
	player_long(v, PERF_TITLE_ARTIST, &artist, from_left(v, g->texts, g->artist), v->r.x0 + g->bpm - 48, track->artist.s, track->artist.length);
}

static void tempo_and_times(const struct player_view *v, const struct perf_title *t, const struct places *g)
{
	const struct title *track = &t->track;
	const struct color none = player_gray(v, 0x323232);
	const struct panel_text plain = { g->artist_font, FONT(g->artist_size), white(v) };
	const struct panel_text elapsed = { PANEL_FONT, FONT(g->times_size), track->loaded ? player_gray(v, 0x878787) : none };
	const struct panel_text remaining = { PANEL_FONT, FONT(g->times_size), track->loaded ? white(v) : none };
	char bpm[32];

	snprintf(bpm, sizeof(bpm), "%.2f", track->bpm);
	if (track->loaded) {
		panel_write(v->p, &plain, from_left(v, g->bpm, g->artist), RIGHT, bpm, strlen(bpm));
		if (track->key.length)
			panel_write(v->p, &plain, from_left(v, g->key, g->artist), LEFT, track->key.s, track->key.length);
	}
	player_time_plain(v, &elapsed, from_right(v, g->elapsed, g->times), RIGHT, "", track->loaded ? track->elapsed : 0);
	player_time_plain(v, &remaining, from_right(v, g->remaining, g->times), RIGHT, "-", track->loaded ? track->remaining : 0);
	if (t->layout == PERF_TITLE_BROWSE && track->loaded) {
		const struct color gray = player_gray(v, 0x8c8c8c);
		const struct panel_text big = { PANEL_FONT, FONT(14), gray };
		const struct panel_text change = { PANEL_FONT, FONT(14), color_dim(gray, t->percent_dim ? 0.3f : 1) };
		const double shown = floor((fabs(t->percent) + 0.005) * 10) / 10;
		char s[32];

		snprintf(s, sizeof(s), "%s%.1f%%", t->percent < -0.05 ? "-" : t->percent > 0.05 ? "+" : "", shown);
		panel_write(v->p, &big, from_right(v, 248, 18.25f), RIGHT, bpm, strlen(bpm));
		panel_write(v->p, &change, from_right(v, 190.5f, 18.25f), RIGHT, s, strlen(s));
	}
}

static void key(struct player_view *v, const struct perf_title *t, float top)
{
	const struct rect sync = at(from_right(v, 162, top + 4), 70, 13);
	const struct point lower = from_right(v, 157, top + KEY_LINE);
	const struct point higher = from_right(v, 97, top + KEY_LINE);
	const struct color rest = player_color(v, t->key_sync ? THEME_BEAT_BLUE : THEME_BTN);
	const struct color arrows = t->track.loaded ? white(v) : player_gray(v, 0x646464);
	const struct panel_text bold = { PANEL_FONT_BOLD, FONT(12.5f), white(v) };
	const struct panel_use a = player_react(v, PERF_TITLE_KEY_SYNC, sync);
	struct paint paint;

	player_fill(v, sync, 2, color_mix(rest, player_lighter(rest), a.hover));
	player_write(v, player_middle(sync), PANEL_FONT_BOLD, CAPTION, white(v), "KEY SYNC", 8);
	player_tip(v, PERF_TITLE_KEY_SYNC, "KEY SYNC");
	player_react(v, PERF_TITLE_KEY_LOWER, player_around(lower, 12, 14));
	player_react(v, PERF_TITLE_KEY_HIGHER, player_around(higher, 12, 14));
	paint = panel_paint(v->p);
	mark_chevron(&paint, lower, 0.9f, -1, arrows);
	mark_chevron(&paint, higher, 0.9f, 1, arrows);
	player_tip(v, PERF_TITLE_KEY_LOWER, "Key Shift Down");
	player_tip(v, PERF_TITLE_KEY_HIGHER, "Key Shift Up");
	if (!t->track.loaded)
		return;
	player_react(v, PERF_TITLE_KEY_RESET, at(from_right(v, 150, top + KEY_LINE - 7), 46, 14));
	if (t->track.key.length)
		panel_write(v->p, &bold, from_right(v, 148, top + KEY_LINE), LEFT, t->track.key.s, t->track.key.length);
	panel_write(v->p, &bold, from_right(v, 106, top + KEY_LINE), RIGHT, t->shift.s, t->shift.length);
	player_tip(v, PERF_TITLE_KEY_RESET, "Key Reset");
}

static void rate(struct player_view *v, const struct perf_title *t, struct rect sync)
{
	const struct rect r = at((struct point){ sync.x0 - 27, sync.y1 - 10 }, 25, 10);
	const struct panel_use a = player_react(v, PERF_TITLE_RATE, r);

	player_fill(v, r, 1, color_mix(player_gray(v, 0x282828), player_gray(v, 0x323232), a.hover));
	player_write(v, player_middle(r), PANEL_FONT_BOLD, 7.5f, t->rate_far ? player_gray(v, 0x646464) : color_rgb(0xffff64), t->rate.s, t->rate.length);
	panel_tip(v->p, PERF_TITLE_RATE, RATE_TIP, sizeof(RATE_TIP) - 1);
}

static void beat_sync(struct player_view *v, const struct perf_title *t, float top)
{
	const struct rect r = at(from_right(v, 78, top - 0.5f), 44, 23);
	const struct panel_use a = player_react(v, PERF_TITLE_SYNC, r);
	const struct color rest = player_color(v, t->sync ? THEME_BLUE : THEME_BTN);
	const float x = (r.x0 + r.x1) / 2;

	player_fill(v, r, 2, t->sync ? rest : color_mix(rest, player_lighter(rest), a.hover));
	player_write(v, (struct point){ x, r.y0 + 6.75f }, PANEL_FONT_BOLD, CAPTION, white(v), t->beats ? "BEAT" : "BPM", t->beats ? 4 : 3);
	player_write(v, (struct point){ x, r.y0 + 16.5f }, PANEL_FONT_BOLD, CAPTION, white(v), "SYNC", 4);
	player_tip(v, PERF_TITLE_SYNC, "BEAT SYNC");
	if (t->rate.length)
		rate(v, t, r);
}

// Only an edge, which is blue while this deck is it.
static void master(struct player_view *v, bool on, float top)
{
	const struct rect r = at(from_right(v, 78, top + 26), 70, 13);
	const struct panel_use a = player_react(v, PERF_TITLE_MASTER, r);
	const struct color rest = player_color(v, THEME_BG2);
	struct paint paint;

	player_fill(v, r, 1, color_mix(rest, player_lighter(rest), a.hover));
	paint = panel_paint(v->p);
	paint_outline_inside(&paint, r, 1, 1, on ? player_color(v, THEME_BLUE) : player_gray(v, 0xc8c8c8));
	player_write(v, player_middle(r), PANEL_FONT_BOLD, CAPTION, white(v), "MASTER", 6);
	player_tip(v, PERF_TITLE_MASTER, "MASTER");
}

uint32_t perf_title_show(struct panel *p, struct rect r, const struct perf_title *t)
{
	const struct places *g = places_of(t->layout);
	struct player_view v = { p, r, t->track.tips, PERF_TITLE_NOTHING };
	const char number = (char)('0' + t->number % 10);

	player_write(&v, from_left(&v, g->number.x + 1, g->number.y), PANEL_FONT_BOLD, FONT(10), player_color(&v, t->active ? THEME_WHITE : THEME_DIM), &number, 1);
	name_and_artist(&v, t, g);
	tempo_and_times(&v, t, g);
	key(&v, t, g->buttons);
	beat_sync(&v, t, g->buttons);
	master(&v, t->master, g->buttons);
	return v.clicked;
}
