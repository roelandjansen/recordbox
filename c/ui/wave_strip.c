#include "wave_strip.h"

#include <math.h>
#include <string.h>

#include "marks.h"

#define FONT(height) ((height) / 1.1172f)	// for a height with that of its longest letters

static struct rect at(struct rect r, float x, float y, float w, float h)
{
	return (struct rect){ r.x0 + x, r.y0 + y, r.x0 + x + w, r.y0 + y + h };
}

//
// The strip
//

struct rect wave_strip_place(struct rect area, bool across, bool open)
{
	if (across)
		return at(area, 0, 0, area.x1 - area.x0, open ? 28 : 10);
	return at(area, 0, 0, open ? 32 : 10, area.y1 - area.y0);
}

// Reacts a little around it, too.
static struct point button(struct player_view *v, uint32_t id, struct rect r, const char *what)
{
	player_react(v, id, (struct rect){ r.x0 - 2, r.y0 - 2, r.x1 + 2, r.y1 + 2 });
	player_tip(v, id, what);
	return player_middle(r);
}

// `way`: 1 to the right or down, -1 the other way.
static void arrow(const struct player_view *v, struct point o, bool across, float way)
{
	const struct paint paint = panel_paint(v->p);
	const struct color white = player_color(v, THEME_WHITE);

	if (across)
		paint_line(&paint, (struct point[]){ { o.x - 2 * way, o.y - 4 }, { o.x + 2 * way, o.y }, { o.x - 2 * way, o.y + 4 } }, 3, 1, white);
	else
		paint_line(&paint, (struct point[]){ { o.x + 4, o.y - 1.5f * way }, { o.x, o.y + 2.5f * way }, { o.x - 4, o.y - 1.5f * way } }, 3, 1, white);
}

static void lit(const struct player_view *v, struct rect r)
{
	player_fill(v, (struct rect){ r.x0 - 2, r.y0 - 2, r.x1 + 2, r.y1 + 2 }, 2, player_color(v, THEME_BLUE));
}

static void zoom(struct player_view *v, bool across)
{
	const float w = v->r.x1 - v->r.x0;
	const float h = v->r.y1 - v->r.y0;
	const float start = across ? (w - 80) / 2 : floorf((h - 64) / 2);
	const struct rect in = across ? at(v->r, start, 2, 14, 14) : at(v->r, 4, start, 14, 14);
	const struct rect back = across ? at(v->r, (w - 18) / 2, 2, 18, 14) : at(v->r, 2, floorf((h - 14) / 2), 18, 14);
	const struct rect out = across ? at(v->r, start + 66, 2, 14, 14) : at(v->r, 4, start + 50, 14, 14);
	const struct color white = player_color(v, THEME_WHITE);
	struct point o = button(v, WAVE_ZOOM_IN, in, "Zoom In");
	struct paint paint = panel_paint(v->p);

	mark_zoom(&paint, o, 1, true, white);
	player_react(v, WAVE_ZOOM_BACK, back);
	player_write(v, player_middle(back), PANEL_FONT, FONT(9.5f), white, "RST", 3);
	player_tip(v, WAVE_ZOOM_BACK, "Reset Zoom");
	o = button(v, WAVE_ZOOM_OUT, out, "Zoom Out");
	paint = panel_paint(v->p);
	mark_zoom(&paint, o, 1, false, white);
}

static void tools(struct player_view *v, const struct wave_strip *s)
{
	const float long_side = s->across ? v->r.x1 - v->r.x0 : v->r.y1 - v->r.y0;
	const float half = s->across ? (long_side - 14) / 2 : floorf((long_side - 14) / 2);
	const float first = s->across ? (long_side - 48) / 2 : floorf((long_side - 44) / 2);
	const float second = s->pair ? first + (s->across ? 34 : 30) : half;
	const struct rect match = s->across ? at(v->r, first, 2, 14, 14) : at(v->r, 4, first, 14, 14);
	const struct rect cut = s->across ? at(v->r, second, 2, 14, 14) : at(v->r, 4, second, 14, 14);
	const struct color white = player_color(v, THEME_WHITE);
	struct paint paint;
	struct point o;

	if (s->pair) {
		o = button(v, WAVE_MATCH, match, "Matching");
		if (s->match)
			lit(v, match);
		paint = panel_paint(v->p);
		mark_link(&paint, o, 1, white);
	}
	o = button(v, WAVE_CUT, cut, "Capture");
	if (s->cut)
		lit(v, cut);
	paint = panel_paint(v->p);
	mark_scissors(&paint, o, white);
}

static void drums(struct player_view *v, bool across)
{
	const float w = v->r.x1 - v->r.x0;
	const float h = v->r.y1 - v->r.y0;
	const struct rect r = across ? at(v->r, (w - 14) / 2, 2, 14, 14) : at(v->r, 4, floorf((h - 14) / 2), 14, 14);
	const struct point o = button(v, WAVE_DRUMS, r, "DRUM CAPTURE: show the GROOVE CIRCUIT panel in a horizontal layout to use it.");
	const struct paint paint = panel_paint(v->p);

	mark_capture(&paint, player_around(o, 14, 13), player_color(v, THEME_WHITE));
}

uint32_t wave_strip_show(struct panel *p, struct rect area, const struct wave_strip *s)
{
	const struct rect r = wave_strip_place(area, s->across, s->open);
	const float w = r.x1 - r.x0;
	const float h = r.y1 - r.y0;
	// At its inner edge, half way along.
	const struct rect fold = s->across ? at(r, (w - 18) / 2, h - 10, 18, 10) : at(r, w - 10, (h - 18) / 2, 10, 18);
	const struct rect last = s->across ? at(r, w - 12, 4, 10, 10) : at(r, 6, h - 12, 10, 10);
	struct player_view v = { p, r, s->tips, WAVE_NOTHING };
	struct point o;

	if (s->open) {
		panel_rect(p, r, player_color(&v, THEME_BG));
		o = button(&v, WAVE_PREVIOUS, s->across ? at(r, 2, 4, 10, 10) : at(r, 6, 2, 10, 10), "Previous");
		arrow(&v, o, s->across, -1);
		o = button(&v, WAVE_NEXT, last, "Next");
		arrow(&v, o, s->across, 1);
	}
	player_fill(&v, fold, 2, player_color(&v, THEME_BTN));
	o = button(&v, WAVE_FOLD, fold, s->open ? "Hide" : "Show");
	arrow(&v, o, !s->across, s->open ? -1 : 1);
	if (s->open) {
		if (s->page == 0)
			zoom(&v, s->across);
		else if (s->page == 1)
			tools(&v, s);
		else if (!s->drums)
			drums(&v, s->across);
	}
	return v.clicked;
}

//
// The decks
//

void wave_lane_show(struct panel *p, struct rect r, const struct wave_letter *letters, size_t count, struct fx_text beats)
{
	const struct player_view v = { p, r, false, WAVE_NOTHING };
	const struct panel_text style = { PANEL_FONT_BOLD, FONT(16.4f), player_color(&v, THEME_BEAT_BLUE) };

	panel_cut(p, &r);
	for (size_t i = 0; i < count; i++) {
		const struct rect box = { letters[i].x - 5.5f, r.y0 + 1, letters[i].x + 5.5f, r.y0 + 12 };

		if (box.x1 <= r.x0 || box.x0 >= r.x1)
			continue;
		panel_rect(p, box, letters[i].color);
		player_write(&v, player_middle(box), PANEL_FONT, 10, color_rgb(0x000000), &letters[i].letter, 1);
	}
	panel_write(p, &style, (struct point){ (r.x0 + r.x1) / 2 - 2, r.y0 + 8 }, (struct point){ 1, 0.5f }, beats.text, beats.length);
	panel_cut(p, NULL);
}

static void number(const struct player_view *v, const struct wave_deck *d, float x, float y)
{
	const char text = (char)('0' + d->number);

	player_write(v, (struct point){ x, y }, PANEL_FONT_BOLD, FONT(13), color_rgb(d->loaded ? 0x969696 : 0x323232), &text, 1);
}

void wave_numbers_show(struct panel *p, struct rect area, const struct wave_deck decks[4])
{
	const struct player_view v = { p, area, false, WAVE_NOTHING };
	const float height = floorf((area.y1 - area.y0) / 4);
	const struct color back = player_color(&v, THEME_WAVE_BG);

	for (uint32_t i = 0; i < 4; i++) {
		const float y = area.y0 + height * (float)i;

		panel_rect(p, (struct rect){ area.x0, y, area.x0 + 12, y + height }, back);
		panel_rect(p, (struct rect){ area.x1 - 12, y, area.x1, y + height }, back);
		number(&v, &decks[i], area.x0 + 6, y + height / 2);
		number(&v, &decks[i], area.x1 - 6, y + height / 2);
	}
}

void wave_columns_show(struct panel *p, struct rect area, const struct wave_deck *decks, uint32_t count)
{
	static const float two[] = { 63, 185 };
	static const float four[] = { 27.5f, 85.5f, 151.5f, 209.5f };
	const struct player_view v = { p, area, false, WAVE_NOTHING };
	const bool small = count == 4;

	for (uint32_t i = 0; i < count; i++) {
		const float x = area.x0 + (small ? four[i] : two[i]);

		player_write(&v, (struct point){ x, area.y1 - 6.5f }, PANEL_FONT_BOLD, FONT(small ? 8.5f : 9), player_color(&v, THEME_BEAT_BLUE), decks[i].beats.text, decks[i].beats.length);
	}
	if (small) {
		number(&v, &decks[0], area.x0 + 35, area.y0 + 9);
		number(&v, &decks[3], area.x0 + 213, area.y0 + 9);
	}
}
