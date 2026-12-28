#include "footer.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

// Sizes and places are measured from rekordbox's: the text and the logo are at fixed places above the foot of the window.

#define LEFT 120.0f			// the message is in between these
#define RIGHT 300.0f
#define LOGO_WIDTH (14 * 616 / 83.0f)
#define PAD 8.0f
#define STOP_ROOM 120.0f		// for the button at the right of the message
#define STOP_WIDTH 110.0f

enum { SPLIT = 1, STOP, MESSAGE };

static const struct point CENTER = { 0.5f, 0.5f };

// Returns the left edge of the text.
static float totals(struct panel *p, struct rect r, const struct footer *f)
{
	const struct panel_text style = { PANEL_FONT_BOLD, 11.5f, panel_color(p, THEME_DIM) };
	const double seconds = f->seconds > 0 ? f->seconds : 0;
	const double hours = floor(seconds / 3600);
	const double minutes = floor((seconds - hours * 3600) / 60);
	// (Whole tenths, as the point of a "%.1f" is a comma in some languages.)
	const uint64_t tenths = f->bytes / 100000000 + (f->bytes % 100000000 >= 50000000);
	const struct point at = { r.x1 - (f->split ? 74.5f : 34.5f), r.y1 - 11 };
	char s[160];

	snprintf(s, sizeof(s), "%" PRIu64 " Tracks, %.0f hours %.0f minutes, %" PRIu64 ".%" PRIu64 " GB", f->tracks, hours, minutes, tenths / 10,
		tenths % 10);
	return panel_write(p, &style, at, (struct point){ 1, 0.5f }, s, strlen(s)).x0;
}

static bool split_button(struct panel *p, struct rect r, const struct footer *f)
{
	static const char tip[] = "Split Screen: Open a browser screen as an independent window.";
	const struct rect b = { r.x1 - 28, r.y1 - 20, r.x1 - 12, r.y1 - 4 };
	const struct color white = panel_color(p, THEME_WHITE);
	const struct panel_use a = panel_react(p, SPLIT, (struct rect){ b.x0 - 3, b.y0 - 3, b.x1 + 3, b.y1 + 3 }, REACT_CLICK);

	if (f->split_picture != PANEL_COLORS)
		panel_picture(p, f->split_picture, b, white);
	else
		panel_outline(p, (struct rect){ b.x0, b.y0 + 3.2f, b.x0 + 14.4f, b.y1 - 1.6f }, 0.8f, white);
	if (f->tips)
		panel_tip(p, SPLIT, tip, sizeof(tip) - 1);
	return a.clicked;
}

// `end`: where the next text begins. Returns whether it is to stop.
static bool message(struct panel *p, struct rect r, float end, const struct footer *f)
{
	const struct rect mid = { r.x0 + LEFT, r.y0 + 3, r.x1 - RIGHT, r.y1 - 3 };
	const bool error = f->line == FOOTER_ERROR;
	const struct panel_text style = { PANEL_FONT, 11.5f, color_fade(panel_color(p, error ? THEME_CAUTION_TX : THEME_TEXT), f->shown) };
	const bool can_stop = f->line == FOOTER_WORK && f->stop_length > 0;
	struct rect room = { mid.x0 + PAD, mid.y0, fminf(mid.x1 - PAD, end - 12), mid.y1 };
	bool stops = false;

	if (error)
		panel_rect(p, mid, color_fade(panel_color(p, THEME_CAUTION_BG), f->shown));
	if (can_stop) {
		const struct panel_text blue = { PANEL_FONT, 11, panel_color(p, THEME_BLUE) };
		const struct rect b = { mid.x1 - STOP_ROOM, mid.y0, mid.x1 - STOP_ROOM + STOP_WIDTH, mid.y1 };
		const struct panel_use a = panel_react(p, STOP, b, REACT_CLICK);

		panel_write(p, &blue, (struct point){ mid.x1 - 64, (mid.y0 + mid.y1) / 2 }, CENTER, f->stop, f->stop_length);
		room.x1 = fminf(room.x1, b.x0 - PAD);
		stops = a.clicked;
	}
	if (room.x1 > room.x0 && panel_write_in(p, &style, room, f->message, f->message_length)) {
		panel_react(p, MESSAGE, room, 0);
		panel_tip(p, MESSAGE, f->message, f->message_length);
	}
	return stops;
}

uint32_t footer_show(struct panel *p, struct rect r, const struct footer *f)
{
	uint32_t done = 0;
	float left;

	panel_rect(p, r, panel_color(p, THEME_BG));
	// Where the original has its name: letters 8.5 high, 8 above the foot.
	panel_picture(p, f->logo, (struct rect){ r.x0 + 9.66f, r.y1 - 19.7f, r.x0 + 9.66f + LOGO_WIDTH, r.y1 - 5.7f }, color_white(255));
	left = totals(p, r, f);
	if (f->split && split_button(p, r, f))
		done |= FOOTER_SPLIT;
	if (f->line != FOOTER_QUIET && message(p, r, left, f))
		done |= FOOTER_STOP;
	return done;
}
