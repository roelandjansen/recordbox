#include "tiles.h"

#include <math.h>
#include <string.h>

#define ROUND 1.5f

static struct rect around(float x, float y, float w, float h)
{
	return (struct rect){ x - w / 2, y - h / 2, x + w / 2, y + h / 2 };
}

static struct rect larger(struct rect r, float by)
{
	return (struct rect){ r.x0 - by, r.y0 - by, r.x1 + by, r.y1 + by };
}

static void tip(struct panel *p, bool tips, uint32_t id, const char *s)
{
	if (tips)
		panel_tip(p, id, s, strlen(s));
}

//
// Sources
//

// Returns what is behind the icon.
static struct color source_lit(struct panel *p, struct rect r, struct rect tile, const struct sources *s, struct color white)
{
	const struct color fill = panel_color(p, s->strong && !s->sub_browser ? THEME_TILE_ON : THEME_ROW_SEL);
	const struct paint paint = panel_paint(p);

	// A bar at the edge of the window, too.
	if (s->sub_browser) {
		paint_rect(&paint, (struct rect){ r.x0, tile.y0, r.x0 + 2, tile.y1 }, 0, fill);
		paint_rect(&paint, tile, ROUND, fill);
	} else {
		paint_rect(&paint, (struct rect){ r.x0 + 2, tile.y0, r.x0 + 4, tile.y1 }, 0, fill);
		paint_rect(&paint, (struct rect){ r.x0 + 6, tile.y0, r.x0 + 27, tile.y1 }, 0, fill);
	}
	paint_outline_inside(&paint, tile, ROUND, 1, white);
	return fill;
}

static bool source(struct panel *p, struct rect r, struct rect tile, uint32_t n, const struct sources *s)
{
	static const char *const names[SOURCES] = {
		"Collection", "Playlists", "Related Tracks",
		"Track Suggestion:\nRanks every track in your library according to how well it matches with the one you're currently playing.",
		"Sampler", "Tag List",
		"Hot Cue Bank List", "iTunes", "rekordbox xml", "Explorer", "Devices", "Histories", "Recordings",
	};
	const bool lit = s->lit >> n & 1;
	const struct panel_use a = panel_react(p, n + 1, s->sub_browser ? tile : larger(tile, 1), REACT_CLICK);
	// As in a row that is chosen, white stays white in the light appearance.
	const struct color white = theme_color(THEME_WHITE, p->light && !(s->sub_browser && lit));
	struct color back = panel_color(p, THEME_BG2);
	struct paint paint;

	if (lit) {
		back = source_lit(p, r, tile, s, white);
	} else {
		paint = panel_paint(p);
		paint_outline_inside(&paint, tile, ROUND, 1, color_mix(color_rgb(0x646464), color_rgb(0x8c8c8c), a.hover));
	}
	if (n == ICON_ITUNES && s->itunes != PANEL_COLORS) {
		panel_picture(p, s->itunes, tile, panel_color(p, THEME_WHITE));
	} else {
		paint = panel_paint(p);
		icon_draw(&paint, tile, (enum icon)n, white, back);
	}
	tip(p, s->tips, n + 1, names[n]);
	return a.clicked;
}

// At the foot.
static bool sync_sign(struct panel *p, struct rect r, const struct sources *s)
{
	const struct rect sign = around(r.x0 + 20, r.y1 - 20, 18, 12);
	const struct panel_use a = panel_react(p, SOURCES_SYNC, larger(sign, 3), REACT_CLICK);
	const struct paint paint = panel_paint(p);
	const struct color color = color_mix(theme_gray(0xdcdcdc, p->light), panel_color(p, THEME_WHITE), a.hover);

	icon_sync(&paint, sign, s->syncing ? panel_color(p, THEME_BLUE) : color);
	tip(p, s->tips, SOURCES_SYNC, "Sync rekordbox Library Now");
	return a.clicked && !s->syncing;
}

uint32_t sources_show(struct panel *p, struct rect r, const struct sources *s)
{
	const float x = r.x0 + (s->sub_browser ? 14.5f : 16);
	float y = r.y0 + (s->sub_browser ? 12 : 34);
	uint32_t clicked = 0;

	for (uint32_t n = 0; n < SOURCES; n++) {
		if (!(s->shown >> n & 1))
			continue;
		if (source(p, r, around(x, y, 18, 18), n, s))
			clicked = n + 1;
		y += 20;
	}
	if (!s->sub_browser && sync_sign(p, r, s))
		clicked = SOURCES_SYNC;
	return clicked;
}

//
// Windows beside the list
//

static bool side(struct panel *p, struct rect tile, uint32_t n, bool lit, bool dim, bool tips)
{
	static const struct {
		enum icon icon;
		const char *tip;
	} all[] = {
		[SIDE_MY_TAG] = { ICON_MY_TAG, "Display My Tag configuration window." },
		[SIDE_RELATED] = { ICON_RELATED, "Display related track list window." },
		[SIDE_SUGGESTION] = { ICON_SUGGESTION, "Display Track Suggestion window." },
		[SIDE_INFORMATION] = { ICON_INFORMATION, "Display information window." },
		[SIDE_SUB_BROWSER] = { ICON_SUB_BROWSER, "Display sub-browser window." },
		[SIDE_AUTOMIX] = { ICON_AUTOMIX, "Display Automix window." },
	};
	const struct panel_use a = panel_react(p, n, tile, REACT_CLICK);
	const struct paint paint = panel_paint(p);
	const struct color white = panel_color(p, THEME_WHITE);
	const struct color back = lit ? panel_color(p, THEME_TILE_ON) : theme_gray(0x212121, p->light);
	const struct color quiet = color_mix(theme_gray(0x565656, p->light), theme_gray(0x8c8c8c, p->light), a.hover);

	if (lit)
		paint_rect(&paint, larger(tile, 1), 0, back);
	else
		paint_rect(&paint, tile, ROUND, back);
	paint_outline_inside(&paint, tile, ROUND, 1, lit ? white : dim ? theme_gray(0x2e2e2e, p->light) : quiet);
	icon_draw(&paint, tile, all[n].icon, dim ? theme_gray(0x4a4a4a, p->light) : white, back);
	tip(p, tips, n, all[n].tip);
	return a.clicked;
}

uint32_t sides_show(struct panel *p, struct rect r, const struct sides *s)
{
	const uint32_t last = s->automix ? SIDE_AUTOMIX : SIDE_SUB_BROWSER;
	// rekordbox's own rule: 114 above half the height, which counts as 164 or more.
	float y = r.y0 + floorf(fmaxf((r.y1 - r.y0) / 2, 164)) - 114;
	uint32_t clicked = SIDE_NONE;

	for (uint32_t n = SIDE_MY_TAG; n <= last; n++) {
		const bool lit = n == SIDE_AUTOMIX ? s->automix_shown : n == s->shown;

		if (side(p, around(r.x0 + 12, y, 18, 18), n, lit, n == SIDE_MY_TAG && s->no_my_tag && !lit, s->tips))
			clicked = n;
		y += 34;
	}
	return clicked;
}
