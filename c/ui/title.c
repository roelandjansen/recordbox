#include "title.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"
#include "player_parts.h"

#define HIGH 21.0f

static const struct point LEFT = { 0, 0.5f };

// As in the strip, see strip_parts.h: places are rekordbox's in a window of 1512 points, and move apart as it gets wider.
static float across(const struct player_view *v, float x)
{
	return v->r.x0 + (x - 80) * ((v->r.x1 - v->r.x0) / 1220);
}

static struct point below(const struct player_view *v, float x, float y)
{
	return (struct point){ x, v->r.y0 + y };
}

//
// Zoom
//

static void zoom(struct player_view *v)
{
	static const char reset[] = "Reset Zoom";
	const struct color white = player_color(v, THEME_WHITE);
	const struct rect r = v->r;
	const float x = r.x0 + 14;

	// The waveform does not show between them.
	panel_rect(v->p, (struct rect){ r.x0, r.y0 + 100, r.x0 + 26, r.y0 + 176 }, player_color(v, THEME_ZOOM_BG));
	for (uint32_t id = TITLE_ZOOM_IN; id <= TITLE_ZOOM_OUT; id++) {
		const struct point at = below(v, x, id == TITLE_ZOOM_IN ? 113 : id == TITLE_ZOOM_RESET ? 137.4f : 163);
		const struct rect b = player_around(at, 22, 20);
		struct panel_use a;
		struct paint paint;

		if (id == TITLE_ZOOM_RESET) {
			player_button(v, id, b, COLOR_NONE);
			player_write(v, at, PANEL_FONT, 8.2f, white, "RST", 3);
			player_tip(v, id, reset);
			continue;
		}
		a = player_react(v, id, b);
		if (a.hover > 0)
			player_fill(v, b, 2, color_fade(player_gray(v, 0x1a1a1a), a.hover));
		paint = panel_paint(v->p);
		mark_zoom(&paint, at, 7.0f / 6, id == TITLE_ZOOM_IN, white);
		player_tip(v, id, id == TITLE_ZOOM_IN ? "Zoom In" : "Zoom Out");
	}
}

//
// The line of texts
//

// One that is too long is whole in its tip.
static void text(struct player_view *v, uint32_t id, const struct panel_text *style, struct point at, float right, struct title_text t)
{
	const struct rect r = { at.x, at.y - 9, right, at.y + 9 };

	if (!t.length || r.x1 <= r.x0)
		return;
	if (panel_write_in(v->p, style, r, t.s, t.length)) {
		panel_react(v->p, id, r, 0);
		panel_tip(v->p, id, t.s, t.length);
	}
}

// The tenths are smaller, on the same line.
static void time_text(struct player_view *v, float x, const char *sign, double seconds, struct color c)
{
	const long long tenths = seconds > 0 ? (long long)floor(seconds * 10) : 0;
	const struct panel_text big = { PANEL_FONT, 15, c };
	const struct panel_text small = { PANEL_FONT, 11.5f, c };
	const float y = 9.9f;
	struct rect r;
	char s[48];

	snprintf(s, sizeof(s), "%s%02lld:%02lld", sign, tenths / 600, tenths / 10 % 60);
	r = panel_write(v->p, &big, below(v, x, y), LEFT, s, strlen(s));
	snprintf(s, sizeof(s), ".%lld", tenths % 10);
	panel_write(v->p, &small, below(v, r.x1, y + 1.4f), LEFT, s, strlen(s));
}

static void texts(struct player_view *v, const struct title *t)
{
	const struct color white = player_color(v, THEME_WHITE);
	const struct color gray = player_gray(v, 0x878787);
	const struct color off = player_color(v, THEME_OFF);
	const struct color dim = t->loaded ? gray : off;
	const struct color bright = t->loaded ? white : off;
	const float lines[] = { across(v, 733), across(v, 1011), across(v, 1168), across(v, 1224) };
	const float artist = lines[0];
	const float time = lines[1];
	const float key = lines[2];
	char bpm[32] = "--.--";

	if (t->loaded) {
		const struct panel_text bold = { PANEL_FONT_BOLD, 16.2f, white };
		const struct panel_text plain = { PANEL_FONT, 12.25f, gray };

		text(v, TITLE_NAME, &bold, below(v, across(v, 156.5f), 11.8f), artist - 8, t->name);
		text(v, TITLE_ARTIST, &plain, below(v, artist + 16.5f, 11.2f), time - 8, t->artist);
	}
	for (int i = 0; i < 4; i++) {
		const float x = floorf(lines[i]);

		panel_rect(v->p, (struct rect){ x, v->r.y0 + 2, x + 1, v->r.y0 + 19 }, off);
	}
	time_text(v, time + 20.5f, "-", t->loaded ? t->remaining : 0, t->remaining_first ? bright : dim);
	time_text(v, time + 89, "", t->loaded ? t->elapsed : 0, t->remaining_first ? dim : bright);
	player_react(v, TITLE_TIME, (struct rect){ time, v->r.y0, key, v->r.y0 + HIGH });
	player_tip(v, TITLE_TIME, "Switch Time/Remain");
	if (!t->loaded)
		return;
	if (t->key.length)
		player_write(v, below(v, (key + lines[3]) / 2 + 0.5f, 10.7f), PANEL_FONT, 13, white, t->key.s, t->key.length);
	if (t->bpm > 0)
		snprintf(bpm, sizeof(bpm), "%.2f", t->bpm);
	player_write(v, below(v, across(v, 1263), 10.7f), PANEL_FONT, 13, white, bpm, strlen(bpm));
}

//
// The artwork
//

// A disc with soft edges, and its hub.
static void no_track(struct player_view *v, struct rect r)
{
	static const struct {
		float radius;
		uint32_t dark;
	} rings[] = { { 21.5f, 0x141414 }, { 21, 0x181818 }, { 20.5f, 0x1d1d1d }, { 19.5f, 0x1e1e1e }, { 6.5f, 0x191919 }, { 6, 0x141414 }, { 5.5f, 0x0f0f0f } };
	struct paint paint;

	panel_rect(v->p, r, player_gray(v, 0x0f0f0f));
	paint = panel_paint(v->p);
	for (int i = 0; i < 7; i++) {
		const uint32_t light = rings[i].radius > 10 ? 0xf0f0f0 : 0xffffff;

		paint_circle(&paint, player_middle(r), rings[i].radius, color_rgb(v->p->light ? light : rings[i].dark));
	}
}

// It keeps its shape.
static void artwork(struct player_view *v, const struct title *t)
{
	const struct point at = below(v, across(v, 95), 11);
	const struct rect r = { at.x, at.y, at.x + 48, at.y + 48 };
	const struct point size = t->artwork_size;

	if (!t->loaded) {
		no_track(v, r);
		return;
	}
	if (t->artwork && size.x > 0 && size.y > 0) {
		const float k = fminf(48 / size.x, 48 / size.y);

		panel_photo(v->p, t->artwork, player_around(player_middle(r), size.x * k, size.y * k), t->artwork_tint);
	} else {
		struct paint paint;

		panel_rect(v->p, r, player_gray(v, 0x141414));
		paint = panel_paint(v->p);
		mark_note(&paint, player_middle(r), player_color(v, THEME_OFF));
	}
	player_react(v, TITLE_ARTWORK, r);
	player_tip(v, TITLE_ARTWORK, "Artwork:\nClick it to unload the track.");
}

uint32_t title_show(struct panel *p, struct rect r, const struct title *t)
{
	struct player_view v = { p, r, t->tips, TITLE_NOTHING };

	zoom(&v);
	texts(&v, t);
	artwork(&v, t);
	return v.clicked;
}
