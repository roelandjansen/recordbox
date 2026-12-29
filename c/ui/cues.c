#include "cues.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"
#include "player_parts.h"

static const struct point LEFT = { 0, 0.5f };

//
// Places
//

struct rect cues_list(struct rect r, bool low)
{
	return (struct rect){ r.x0 + 8, r.y0 + 6, r.x1 - 8, r.y0 + (low ? 155 : 225) };
}

static struct rect row(struct rect r, enum cues_tab tab, bool low, uint32_t n)
{
	const struct rect list = cues_list(r, low);
	const float pitch = tab == CUES_TAB_MEMORY ? (low ? 15 : 22) : (low ? 18.75f : 27);
	const float y = list.y0 + (float)n * pitch;

	return (struct rect){ list.x0, y, list.x1, y + pitch - 1 };
}

struct rect cues_field(struct rect r, enum cues_tab tab, bool low, uint32_t n)
{
	const struct rect b = row(r, tab, low, n);

	if (tab == CUES_TAB_MEMORY)
		return (struct rect){ b.x0 + 96, b.y0 + 1, b.x1 - 20, b.y1 - 1 };
	return (struct rect){ b.x0 + 66.5f, b.y0 + 3, b.x1 - 26, b.y1 - 3 };
}

//
// The rows
//

static void write_at(const struct player_view *v, float x, float y, float size, struct color c, const char *s)
{
	const struct panel_text style = { PANEL_FONT, size, c };

	panel_write(v->p, &style, (struct point){ x, y }, LEFT, s, strlen(s));
}

static void cross(const struct player_view *v, float x, float y, float thick, struct color c)
{
	const struct paint paint = panel_paint(v->p);

	mark_cross(&paint, (struct point){ x, y }, 4 - thick * 0.354f, thick, c);
}

// Left of `right`. Returns whether it is too long.
static bool comment(const struct player_view *v, const struct cue *c, float x, float right, float y, float size, struct color color)
{
	const struct panel_text style = { PANEL_FONT, size, color };

	return c->comment_length && panel_write_in(v->p, &style, (struct rect){ x, y - 7, right, y + 7 }, c->comment, c->comment_length);
}

// The control of the whole row, up to the cross. A comment that is too long is whole in its tip.
static void whole(struct player_view *v, const struct cue *c, uint32_t n, struct rect r, bool cut)
{
	player_react(v, CUES_ROW + n, r);
	if (cut)
		panel_tip(v->p, CUES_ROW + n, c->comment, c->comment_length);
}

static void memory_cue(struct player_view *v, const struct cue *c, uint32_t n, struct rect r, bool writing)
{
	const float y = (r.y0 + r.y1) / 2;
	const float high = r.y1 - r.y0;
	const struct color white = player_color(v, THEME_WHITE);
	const struct point top = { r.x0 + 9, y - 4 };
	const struct point sign[] = { top, { top.x + 4, top.y + 4.8f }, { top.x - 4, top.y + 4.8f } };
	const struct rect remove = player_around((struct point){ r.x1 - 10, y }, 16, high + 1);
	const long long ms = c->start > 0 ? llround(c->start * 1000) : 0;
	struct paint paint;
	bool cut = false;
	char time[48];

	paint = panel_paint(v->p);
	paint_polygon(&paint, sign, 3, c->color);
	snprintf(time, sizeof(time), "%02lld:%02lld:%03lld", ms / 60000, ms / 1000 % 60, ms % 1000);
	write_at(v, r.x0 + 18, y, 10.5f, white, time);
	if (c->loop)
		write_at(v, r.x0 + 82, y, 11, player_color(v, c->active ? THEME_LOOP : THEME_DIM), "∞");
	if (!writing)
		cut = comment(v, c, r.x0 + 96, remove.x0 - 2, y, 10.5f, player_color(v, THEME_DIM2));
	cross(v, r.x1 - 10, y - 0.5f, 0.9f, white);

	player_react(v, CUES_DELETE + n, remove);
	whole(v, c, n, (struct rect){ r.x0, r.y0, remove.x0, r.y1 }, cut);
	if (c->loop) {
		player_react(v, CUES_ACTIVE + n, player_around((struct point){ r.x0 + 87, y }, 14, high - 1));
		player_tip(v, CUES_ACTIVE + n, "Set Active Loop");
	}
}

static void hot_cue(struct player_view *v, const struct cue *c, uint32_t n, struct rect r, bool writing)
{
	const float y = (r.y0 + r.y1) / 2;
	const struct point chip = { r.x0 + 15.5f, y - 0.5f };
	const struct rect remove = player_around((struct point){ r.x1 - 17, y }, 18, r.y1 - r.y0);
	const struct color white = player_color(v, THEME_WHITE);
	const char letter = (char)('A' + n);
	const long long seconds = c->start > 0 ? (long long)floor(c->start) : 0;
	bool cut = false;
	char time[48];

	if (!c->set) {
		player_write(v, (struct point){ chip.x, chip.y - 0.5f }, PANEL_FONT, 11, player_color(v, THEME_OFF), &letter, 1);
		return;
	}
	panel_rect(v->p, player_around(chip, 11, 11), c->color);
	player_write(v, chip, PANEL_FONT, 10, color_rgb(0), &letter, 1);
	snprintf(time, sizeof(time), "%02lld:%02lld", seconds / 60, seconds % 60);
	write_at(v, r.x0 + 31.5f, y - 0.5f, 10.7f, white, time);
	if (!writing)
		cut = comment(v, c, r.x0 + 67, remove.x0 - 2, y - 0.5f, 10.7f, white);
	cross(v, r.x1 - 17, y, 1, white);

	player_react(v, CUES_DELETE + n, remove);
	whole(v, c, n, (struct rect){ r.x0, r.y0, remove.x0, r.y1 }, cut);
}

static void tabs(struct player_view *v, const struct cues *c)
{
	static const struct {
		const char *name;
		const char *tip;
	} names[CUES_TAB_COUNT] = { { "MEMORY", "Show MEMORY Panel" }, { "HOT CUE", "Show HOT CUE Panel" }, { "INFO", "Show INFO Panel" } };
	const float y = v->r.y0 + (c->low ? 161 : 230);

	for (uint32_t i = 0; i < CUES_TAB_COUNT; i++) {
		const float x = v->r.x0 + 8 + (float)i * 64;

		player_toggle(v, CUES_OPEN + i, (struct rect){ x, y, x + 62, y + 18 }, c->tab == i, names[i].name, names[i].tip);
	}
}

uint32_t cues_show(struct panel *p, struct rect r, const struct cues *c)
{
	struct player_view v = { p, r, c->tips, CUES_NOTHING };
	const enum cues_tab tab = c->tab;
	const uint32_t count = tab == CUES_TAB_INFO ? 0 : tab == CUES_TAB_MEMORY ? CUES_MEMORY : CUES_HOT;

	panel_rect(p, (struct rect){ r.x0, r.y0 + 1, r.x1, r.y1 }, player_gray(&v, 0x1e1e1e));
	tabs(&v, c);
	for (uint32_t i = 0; i < count; i++) {
		const struct rect b = row(r, tab, c->low, i);
		const bool writing = c->writing == i + 1;

		player_fill(&v, b, 2, player_gray(&v, 0x0f0f0f));
		if (tab == CUES_TAB_HOT)
			hot_cue(&v, &c->cues[i], i, b, writing);
		else if (c->cues[i].set)
			memory_cue(&v, &c->cues[i], i, b, writing);
		else
			cross(&v, b.x1 - 10, (b.y0 + b.y1) / 2 - 0.5f, 0.9f, player_gray(&v, 0x454545));
	}
	return v.clicked;
}
