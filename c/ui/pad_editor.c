#include "pad_editor.h"

#include <string.h>

#define ARIAL(height) ((height) * 0.87f)
#define WIDTH 640
#define HEIGHT 578
#define TABS 30
#define ARROW 110				// from here on a click on a mode is for its list

#define BACK 0x323232
#define FACE 0x191919
#define TEXT 0xc8c8c8
#define OFF 0x646464
#define LIT 0x1473eb

struct point pad_editor_size(void)
{
	return (struct point){ WIDTH, HEIGHT };
}

static struct rect at(struct rect r, float x, float y, float w, float h)
{
	return (struct rect){ r.x0 + x, r.y0 + y, r.x0 + x + w, r.y0 + y + h };
}

// The place of something in four columns.
static struct rect cell(struct rect r, uint32_t n, float y, float next, float height)
{
	return at(r, 25 + 150 * (float)(n % 4), y + next * (float)(n / 4), 140, height);
}

static void caption(struct panel *p, struct point left, float size, uint32_t color, const char *s)
{
	const struct panel_text style = { PANEL_FONT, size, color_rgb(color) };

	panel_write(p, &style, left, (struct point){ 0, 0.5f }, s, strlen(s));
}

static void arrow(struct panel *p, struct point o, float half, uint32_t color)
{
	const struct paint paint = panel_paint(p);

	paint_polygon(&paint, (struct point[]){ { o.x - half, o.y - 2 }, { o.x + half, o.y - 2 }, { o.x, o.y + 2 } }, 3, color_rgb(color));
}

// In the middle of the height of r, from 10 inside of its left up to `right`.
static void line(struct panel *p, struct rect r, float right, float size, struct color c, struct fx_text s)
{
	const struct panel_text style = { PANEL_FONT, size, c };

	if (s.length)
		panel_write_in(p, &style, (struct rect){ r.x0 + 10, r.y0, r.x0 + right, r.y1 }, s.text, s.length);
}

static void tabs(struct player_view *v, const struct pad_editor *e)
{
	static const char *const names[PAD_EDITOR_TABS] = { "ASSIGN 1", "ASSIGN 2" };

	panel_rect(v->p, at(v->r, 0, 0, WIDTH, TABS), color_rgb(0));
	for (uint32_t i = 0; i < PAD_EDITOR_TABS; i++) {
		const struct rect r = at(v->r, 124 * (float)i, 0, 124, TABS);
		const bool front = i == e->tab;

		player_react(v, PAD_EDITOR_TAB + i, r);
		panel_rect(v->p, r, color_rgb(front ? BACK : FACE));
		player_write(v, player_middle(r), PANEL_FONT, ARIAL(TABS * 0.45f), color_rgb(front ? 0xffffff : TEXT), names[i], strlen(names[i]));
	}
}

static bool modes(struct player_view *v, const struct pad_editor *e)
{
	bool list = false;

	for (uint32_t i = 0; i < PAD_EDITOR_MODES; i++) {
		const struct rect r = cell(v->r, i, 86, 35, 25);
		const bool on = i == e->mode;
		const uint32_t color = on ? LIT : TEXT;
		const struct panel_use a = player_react(v, PAD_EDITOR_MODE + i, r);

		panel_rect(v->p, r, color_rgb(FACE));
		panel_outline(v->p, r, 1, color_rgb(on ? LIT : 0x969696));
		line(v->p, r, 120, ARIAL(14), color_rgb(color), e->modes[i]);
		arrow(v->p, (struct point){ r.x0 + 127, r.y0 + 12 }, 3.5f, color);
		list |= a.clicked && a.has_at && a.at.x >= r.x0 + ARROW;
	}
	return list;
}

static void templates(struct player_view *v, bool enabled)
{
	const struct rect r = at(v->r, 25, 203, 140, 30);
	const uint32_t color = enabled ? TEXT : OFF;

	if (enabled)
		player_react(v, PAD_EDITOR_TEMPLATES, r);
	player_fill(v, r, 2, color_rgb(FACE));
	caption(v->p, (struct point){ r.x0 + 10, r.y0 + 15 }, ARIAL(14), color, "TEMPLATES");
	arrow(v->p, (struct point){ r.x0 + 127, r.y0 + 15 }, 5, color);
}

static void pads(struct player_view *v, const struct pad_editor *e)
{
	for (uint32_t i = 0; i < PAD_EDITOR_PADS; i++) {
		const struct rect r = cell(v->r, i, 243, 80, 70);

		if (e->own)
			player_react(v, PAD_EDITOR_PAD + i, r);
		player_fill(v, r, 2, color_rgb(FACE));
		line(v->p, at(r, 0, 4.5f, 140, 20), e->own ? 120 : 135, ARIAL(14), color_rgb(TEXT), e->pads[i].name);
		line(v->p, at(r, 0, 35, 140, 20), 135, ARIAL(12), color_rgb(0xffffff), e->pads[i].value);
		if (e->own)
			arrow(v->p, (struct point){ r.x0 + 127, r.y0 + 14 }, 3.5f, TEXT);
	}
}

struct pad_editor_use pad_editor_show(struct panel *p, struct rect r, const struct pad_editor *e)
{
	struct player_view v = { p, r, false, PAD_EDITOR_NOTHING };
	bool list;

	panel_rect(p, r, color_rgb(BACK));
	tabs(&v, e);
	caption(p, (struct point){ r.x0 + 25, r.y0 + 61.5f }, ARIAL(12), TEXT, "PERFORMANCE MODE");
	caption(p, (struct point){ r.x0 + 25, r.y0 + 178.5f }, ARIAL(12), TEXT, "PERFORMANCE PADS");
	list = modes(&v, e);
	templates(&v, e->own);
	pads(&v, e);
	return (struct pad_editor_use){ v.clicked, list };
}
