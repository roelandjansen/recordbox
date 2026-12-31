#include "prefs_side.h"

#include <math.h>

#define PI 3.14159265f
#define WIDTH 160			// of the pages
#define PAGE_STEP 33
#define TAB_LEFT 164
#define TAB_GAP 4
#define PAGE_LETTERS 15
#define TAB_LETTERS 14

uint32_t prefs_page_control(uint32_t page)
{
	return 1 + page;
}

uint32_t prefs_tab_control(uint32_t page, uint32_t tab)
{
	return 1 + PREFS_PAGES + PREFS_TABS * page + tab;
}

struct rect prefs_search_place(struct rect r)
{
	return (struct rect){ r.x0 + 32, r.y0 + 19, r.x0 + 150, r.y0 + 40 };
}

//
// The signs, in 30 x 30 points
//

struct sign {
	struct paint paint;
	struct point at;
	struct color color;
	struct color back;
};

static struct point on(const struct sign *s, float x, float y)
{
	return (struct point){ s->at.x + x, s->at.y + y };
}

static void bar(const struct sign *s, float x, float y, float w, float h, struct color c)
{
	const struct point a = on(s, x, y);

	paint_rect(&s->paint, (struct rect){ a.x, a.y, a.x + w, a.y + h }, 0, c);
}

static void dot(const struct sign *s, float x, float y, float radius, struct color c)
{
	paint_circle(&s->paint, on(s, x, y), radius, c);
}

// From the angle `from`, `along` of it.
static void arc(const struct sign *s, float x, float y, float radius, float from, float along, float width)
{
	struct point points[11];

	for (int i = 0; i < 11; i++) {
		const float a = from + along * (float)i / 10;

		points[i] = on(s, x + radius * cosf(a), y + radius * sinf(a));
	}
	paint_line(&s->paint, points, 11, width, s->back);
}

static void eye(const struct sign *s)
{
	enum { HALF = 20 };
	struct point points[2 * HALF];

	for (int i = 0; i < 2 * HALF; i++) {
		const float way = i < HALF ? 1.0f : -1.0f;
		const float u = -1 + 2 * (float)(i % HALF) / HALF;

		points[i] = on(s, 15.005f + u * 8.27f * way, 15.005f - way * 5.79f * powf(fmaxf(cosf(u * PI / 2), 0), 0.92f));
	}
	paint_loop(&s->paint, points, 2 * HALF, 1.29f, s->color);
	dot(s, 15.005f, 15.005f, 3.86f, s->color);
}

static void gear(const struct sign *s, float x, float y)
{
	dot(s, x, y, 3.5f, s->color);
	for (int k = 0; k < 8; k++) {
		const float a = (float)k * PI / 4;
		const float c = cosf(a), n = sinf(a);
		const struct point tooth[] = {
			on(s, x + n * 2.8f - c * 1.04f, y - c * 2.8f - n * 1.04f),
			on(s, x + n * 4.5f - c * 0.9f, y - c * 4.5f - n * 0.9f),
			on(s, x + n * 4.5f + c * 0.9f, y - c * 4.5f + n * 0.9f),
			on(s, x + n * 2.8f + c * 1.04f, y - c * 2.8f + n * 1.04f),
		};

		paint_polygon(&s->paint, tooth, 4, s->color);
	}
	dot(s, x, y, 1.93f, s->back);
}

static void player(const struct sign *s)
{
	static const float Y[] = { 10.5f, 13.08f, 15.65f, 18.22f };

	bar(s, 6, 8.57f, 18.01f, 12.87f, s->color);
	dot(s, 11.147f, 15.005f, 3.86f, s->back);
	dot(s, 11.146f, 15.005f, 1.29f, s->color);
	for (int i = 0; i < 4; i++) {
		bar(s, 16.29f, Y[i], 2.57f, 1.29f, s->back);
		bar(s, 20.15f, Y[i], 2.57f, 1.29f, s->back);
	}
}

static void cloud(const struct sign *s)
{
	const struct point right[] = { on(s, 18.43f, 12.11f), on(s, 18.43f, 14.68f), on(s, 15.86f, 14.68f) };
	const struct point left[] = { on(s, 11.57f, 19.83f), on(s, 11.57f, 17.26f), on(s, 14.15f, 17.26f) };

	dot(s, 14.36f, 14.2f, 5.63f, s->color);
	dot(s, 9.86f, 17.58f, 3.86f, s->color);
	dot(s, 20, 16.6f, 4.2f, s->color);
	bar(s, 9.86f, 16.5f, 10.29f, 4.94f, s->color);
	arc(s, 15.004f, 15.97f, 3.43f, PI, 2.4f, 0.86f);
	arc(s, 15.004f, 15.97f, 3.43f, 0, 2.4f, 0.86f);
	paint_line(&s->paint, right, 3, 0.86f, s->back);
	paint_line(&s->paint, left, 3, 0.86f, s->back);
}

void prefs_sign_draw(struct panel *p, struct point at, enum prefs_sign sign, struct color color, struct color back)
{
	static const float LINES[] = { 6.64f, 9.22f, 11.79f, 14.36f, 16.93f, 19.51f, 22.08f };
	const struct sign s = { panel_paint(p), at, color, back };
	const struct point speaker[] = { on(&s, 8.45f, 8.68f), on(&s, 16.17f, 12.54f), on(&s, 16.17f, 17.69f), on(&s, 8.45f, 21.55f) };
	const struct point key = on(&s, 7.66f, 7.4f);
	const struct panel_text letter = { PANEL_FONT_DIALOG_BOLD, 10.6f, back };

	switch (sign) {
	case PREFS_VIEW:
		eye(&s);
		break;
	case PREFS_ANALYSIS:
		for (int i = 0; i < 7; i++)
			bar(&s, LINES[i], i == 3 ? 7.29f : 11.15f, 1.29f, i == 3 ? 15.44f : 7.72f, color);
		break;
	case PREFS_DJ_SYSTEM:
		player(&s);
		break;
	case PREFS_KEYBOARD:
		paint_rect(&s.paint, (struct rect){ key.x, key.y, key.x + 15.44f, key.y + 15.43f }, 1.29f, color);
		panel_write(p, &letter, on(&s, 15.38f, 15.3f), (struct point){ 0.5f, 0.5f }, "A", 1);
		break;
	case PREFS_AUDIO:
		paint_polygon(&s.paint, speaker, 4, color);
		bar(&s, 17.45f, 12.54f, 3.86f, 5.15f, color);
		break;
	case PREFS_EXTENSIONS:
		gear(&s, 19.508f, 11.789f);
		gear(&s, 10.504f, 18.221f);
		break;
	case PREFS_CONTROLLER:
		bar(&s, 6, 8.57f, 18.01f, 12.87f, color);
		for (int i = 0; i < 2; i++) {
			dot(&s, i ? 18.864f : 11.145f, 15.005f, 2.573f, back);
			dot(&s, i ? 18.864f : 11.145f, 15.005f, 1.286f, color);
		}
		break;
	case PREFS_ADVANCED:
		for (int i = 0; i < 3; i++)
			bar(&s, 8.82f, 10.61f + 3.86f * (float)i, 12.86f, 1.29f, color);
		break;
	case PREFS_PLAN:
		dot(&s, 15.007f, 15.005f, 7.72f, color);
		arc(&s, 15.007f, 15.005f, 5.145f, PI, PI / 2, 2.57f);
		arc(&s, 15.007f, 15.005f, 5.145f, 0, PI / 2, 2.57f);
		dot(&s, 15.007f, 15.005f, 2.57f, back);
		break;
	case PREFS_CLOUD:
		cloud(&s);
		break;
	}
}

//
// All of it
//

static void lens_show(struct panel *p, struct rect r)
{
	const struct color c = theme_gray(0x555555, p->light);
	const struct paint paint = panel_paint(p);

	paint_disc(&paint, (struct point){ r.x0 + 18.857f, r.y0 + 26.857f }, 5.214f, COLOR_NONE, 1, c);
	paint_straight(&paint, (struct point){ r.x0 + 22.64f, r.y0 + 31.075f }, (struct point){ r.x0 + 26.07f, r.y0 + 34.5f }, 1, c);
}

static bool page_show(struct panel *p, struct rect r, uint32_t id, const struct prefs_page *page, bool open)
{
	const struct rect name = { r.x0 + 40, r.y0, r.x1, r.y1 };
	const struct color ground = panel_color(p, THEME_BG2);
	const struct panel_use use = panel_react(p, id, r, page->why.text ? 0 : REACT_CLICK);

	if (page->why.text) {
		const struct color off = panel_color(p, THEME_OFF);

		prefs_sign_draw(p, (struct point){ r.x0, r.y0 }, page->sign, off, ground);
		panel_label(p, false, PAGE_LETTERS, off, name, LABEL_LEFT, page->name.text, page->name.length);
		panel_tip(p, id, page->why.text, page->why.length);
		return false;
	}

	const float now = panel_ease(p, id, PANEL_EASE_SELECT, open);
	const struct color back = color_mix(color_mix(ground, theme_gray(0x2A2A2A, p->light), use.hover), panel_color(p, THEME_BLUE), now);
	const struct color white = panel_color(p, THEME_ON_ACCENT);

	if (!color_same(back, ground))
		panel_rect(p, r, back);
	prefs_sign_draw(p, (struct point){ r.x0, r.y0 }, page->sign, color_mix(panel_color(p, THEME_DIM2), white, now), back);
	panel_label(p, false, PAGE_LETTERS, color_mix(panel_color(p, THEME_PREF_CAT), white, now), name, LABEL_LEFT, page->name.text, page->name.length);
	return use.clicked;
}

static bool tab_show(struct panel *p, struct rect r, uint32_t id, const struct prefs_tab *tab, bool open)
{
	const bool there = !tab->why.text;
	const struct panel_use use = panel_react(p, id, r, there ? REACT_CLICK : 0);
	const float now = panel_ease(p, id, PANEL_EASE_SELECT, open);
	const struct color back = color_mix(panel_color(p, THEME_BG2), theme_gray(0x2A2A2A, p->light), use.hover);
	const struct color letters = panel_color(p, there ? THEME_PREF_CAT : THEME_OFF);

	panel_rect(p, r, color_mix(back, panel_color(p, THEME_BLUE), now));
	panel_label(p, false, TAB_LETTERS, color_mix(letters, panel_color(p, THEME_ON_ACCENT), now), r, LABEL_CENTER, tab->name.text, tab->name.length);
	if (!there)
		panel_tip(p, id, tab->why.text, tab->why.length);
	return use.clicked;
}

uint32_t prefs_side_show(struct panel *p, struct rect r, const struct prefs_side *s)
{
	uint32_t clicked = 0;
	float x = r.x0 + TAB_LEFT;

	panel_rect(p, r, panel_color(p, THEME_BG));
	panel_rect(p, (struct rect){ r.x0, r.y0, r.x0 + WIDTH, r.y1 }, panel_color(p, THEME_BG2));
	panel_rect(p, (struct rect){ r.x0 + 8, r.y0 + 16, r.x0 + 152, r.y0 + 40 }, panel_color(p, THEME_BG));
	lens_show(p, r);
	for (uint32_t i = 0; i < s->page_count; i++) {
		const float y = r.y0 + 56 + PAGE_STEP * (float)i;

		if (page_show(p, (struct rect){ r.x0 + 8, y, r.x0 + 152, y + 30 }, prefs_page_control(i), &s->pages[i], s->page == i))
			clicked = prefs_page_control(i);
	}
	for (uint32_t i = 0; i < s->tab_count; i++) {
		const struct prefs_tab *tab = &s->tabs[i];
		const float width = roundf(panel_label_size(p, false, TAB_LETTERS, tab->name.text, tab->name.length).x) + 4;

		if (x + width > r.x1 - 2)
			break;
		if (tab_show(p, (struct rect){ x, r.y0 + 4, x + width, r.y0 + 34 }, prefs_tab_control(s->page, i), tab, s->tab == i))
			clicked = prefs_tab_control(s->page, i);
		x += width + TAB_GAP;
	}
	return clicked;
}
