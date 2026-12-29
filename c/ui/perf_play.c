#include "perf_play.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

#define GAP 2.0f

static const struct point LEFT = { 0, 0.5f };
static const struct point RIGHT = { 1, 0.5f };

static struct rect place(struct rect r, enum play_form form, uint32_t n)
{
	const bool column = form == PLAY_COLUMN;
	const float w = column ? r.x1 - r.x0 : floorf((r.x1 - r.x0 - GAP) / 2);
	const float h = column ? 18 : form == PLAY_LOW ? 16 : 19;
	const float x = r.x0 + (column ? 0 : (float)(n / 4) * (w + GAP));
	const float y = r.y0 + (float)(column ? n : n % 4) * (h + GAP);

	return (struct rect){ x, y, x + w, y + h };
}

// Its face under the mouse, for one that is dark.
static struct color dark(const struct player_view *v, float hover)
{
	return color_mix(player_gray(v, 0x161616), player_gray(v, 0x1e1e1e), hover);
}

// From `x` to `end`, with its whole text as the tip of the pad if it is too long and `tip` is set.
static void name(const struct player_view *v, uint32_t id, struct rect r, float x, float end, const struct play_text *t, struct color color, bool tip)
{
	const struct panel_text style = { PANEL_FONT, 10.5f, color };
	const float y = player_middle(r).y;

	if (x + panel_width(v->p, &style, t->text, t->length) <= end)
		panel_write(v->p, &style, (struct point){ x, y }, LEFT, t->text, t->length);
	else if (panel_write_in(v->p, &style, (struct rect){ x, y - 7, end, y + 7 }, t->text, t->length) && tip)
		panel_tip(v->p, id, t->text, t->length);
}

//
// PAD FX
//

static bool fx_pad(const struct player_view *v, uint32_t id, const struct fx_pad *f, struct rect r)
{
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK | REACT_DRAG);
	const struct color white = player_gray(v, 0xf4f4f4);
	const struct panel_text style = { PANEL_FONT, 10.5f, f->lit ? color_rgb(0x3c8cff) : white };
	const float y = player_middle(r).y;
	const float top = roundf(y - 4);
	float x = r.x0 + 20;
	float end = r.x1 - 6;

	panel_rect(v->p, r, f->lit ? player_gray(v, 0x2c2c2c) : dark(v, a.hover));
	if (f->lit)
		panel_outline(v->p, r, 1, player_color(v, THEME_BLUE));
	panel_rect(v->p, (struct rect){ r.x0 + 6, top, r.x0 + 14, top + 8 }, f->lit ? player_lighter(f->color) : f->color);
	if (f->release) {
		const float at = roundf(y - 5.5f);
		const struct rect box = { x, at, x + 11, at + 11 };

		panel_rect(v->p, box, white);
		player_write(v, player_middle(box), PANEL_FONT_BOLD, 8.5f, player_gray(v, 0x161616), "R", 1);
		x += 14;
	}
	if (f->value.length)
		end = panel_write(v->p, &style, (struct point){ end, y }, RIGHT, f->value.text, f->value.length).x0 - 5;
	name(v, id, r, x, end, &f->name, white, false);
	if (f->tip.text)
		panel_tip(v->p, id, f->tip.text, f->tip.length);
	return a.pressed;
}

uint32_t fx_pads_show(struct panel *p, struct rect r, enum play_form form, const struct fx_pad pads[PLAY_PADS])
{
	const struct player_view v = { p, r, true, PLAY_NOTHING };
	uint32_t pressed = PLAY_NOTHING;

	for (uint32_t i = 0; i < PLAY_PADS; i++) {
		if (fx_pad(&v, PLAY_PAD + i, &pads[i], place(r, form, i)))
			pressed = PLAY_PAD + i;
	}
	return pressed;
}

static void wheel(const struct player_view *v, struct point at, struct color color)
{
	const struct paint paint = panel_paint(v->p);

	paint_disc(&paint, at, 3.2f, COLOR_NONE, 1.6f, color);
	for (int i = 0; i < 6; i++) {
		const float turn = (float)i * 1.04719755f;
		const struct point d = { cosf(turn), sinf(turn) };

		paint_straight(&paint, (struct point){ at.x + d.x * 4, at.y + d.y * 4 }, (struct point){ at.x + d.x * 5.6f, at.y + d.y * 5.6f }, 1.6f, color);
	}
}

// The next button of the row, `w` wide; `x` is where it begins, seen from the button for the modes. Returns its place.
static struct rect row_button(struct player_view *v, uint32_t id, bool right, float *x, float w, bool on, const char *what)
{
	const struct rect r = { right ? *x - w : *x, v->r.y0, right ? *x : *x + w, v->r.y1 };
	const struct panel_use a = player_react(v, id, r);

	player_fill(v, r, 2, on ? player_color(v, THEME_BLUE) : color_mix(player_color(v, THEME_BG2), player_lighter(player_color(v, THEME_BTN)), a.hover));
	player_tip(v, id, what);
	*x += right ? -(w + GAP) : w + GAP;
	return r;
}

uint32_t fx_row_show(struct panel *p, struct rect r, bool right, const struct fx_row *f)
{
	struct player_view v = { p, r, true, PLAY_NOTHING };
	const struct color white = player_color(&v, THEME_WHITE);
	const char *page = f->second ? "9 - 16" : "1 - 8";
	float x = right ? r.x1 : r.x0;
	struct rect at;

	for (uint32_t i = 0; i < 2; i++) {
		at = row_button(&v, PLAY_BANK + i, right, &x, 30, f->bank == i, i ? "PAD FX2" : "PAD FX1");
		player_write(&v, player_middle(at), PANEL_FONT_BOLD, 9.5f, white, i ? "2" : "1", 1);
	}
	at = row_button(&v, PLAY_EDIT, right, &x, 20, f->editing, "Edit the PAD FX pads");
	wheel(&v, player_middle(at), white);
	at = row_button(&v, PLAY_PAGE, right, &x, 40, false, "Page");
	player_write(&v, player_middle(at), PANEL_FONT, 9, player_color(&v, THEME_DIM2), page, strlen(page));
	return v.clicked;
}

//
// SAMPLER
//

uint32_t sampler_pads_show(struct panel *p, struct rect r, enum play_form form, uint32_t first, const struct sampler_pad pads[PLAY_PADS])
{
	const struct player_view v = { p, r, true, PLAY_NOTHING };
	const struct color white = player_gray(&v, 0xf4f4f4);
	uint32_t pressed = PLAY_NOTHING;

	for (uint32_t i = 0; i < PLAY_PADS; i++) {
		const struct sampler_pad *s = &pads[i];
		const uint32_t id = PLAY_PAD + i;
		const struct rect at = place(r, form, i);
		const struct panel_use a = panel_react(p, id, at, REACT_CLICK | REACT_DRAG);
		const bool named = s->name.text != NULL;
		const struct panel_text style = { named ? PANEL_FONT_BOLD : PANEL_FONT, 10.5f, named ? white : player_gray(&v, s->off ? 0x3c3c3c : 0x8c8c8c) };
		char number[12];

		panel_rect(p, at, named ? color_mix(s->color, player_lighter(s->color), a.hover) : dark(&v, s->off ? 0 : a.hover));
		snprintf(number, sizeof(number), "%u", (unsigned)(first + i));
		panel_write(p, &style, (struct point){ at.x0 + 9, player_middle(at).y }, LEFT, number, strlen(number));
		if (named)
			name(&v, id, at, at.x0 + 26, at.x1 - 5, &s->name, white, true);
		if (a.pressed && !s->off)
			pressed = id;
	}
	return pressed;
}

//
// SEQ. CALL
//

// Returns whether it was pressed.
static bool sequence(struct player_view *v, uint32_t n, const struct sequence_pad *s, struct rect r)
{
	const uint32_t id = PLAY_PAD + n;
	const struct panel_use a = panel_react(v->p, id, r, REACT_CLICK);
	const struct color color = player_gray(v, s->saved || s->lit ? 0xf4f4f4 : 0x8c8c8c);
	const struct panel_text small = { PANEL_FONT, 9.5f, color };
	const struct panel_text bold = { PANEL_FONT_BOLD, 10.5f, color };
	const float y = player_middle(r).y;
	const char number[2] = { 'P', (char)('1' + n) };
	char bars[24];
	struct panel_use cross;
	struct paint paint;

	panel_rect(v->p, r, s->lit ? player_color(v, THEME_BLUE) : dark(v, a.hover));
	panel_write(v->p, &bold, (struct point){ r.x0 + 9, y }, LEFT, number, 2);
	name(v, id, r, r.x0 + 30, r.x1 - 56, &s->name, color, true);
	snprintf(bars, sizeof(bars), "%u%s", (unsigned)s->bars, s->bars == 1 ? "Bar" : "Bars");
	panel_write(v->p, &small, (struct point){ r.x1 - 20, y }, RIGHT, bars, strlen(bars));
	if (!s->saved)
		return a.pressed;
	cross = player_react(v, PLAY_DELETE + n, player_around((struct point){ r.x1 - 9, y }, 12, 12));
	paint = panel_paint(v->p);
	mark_cross(&paint, (struct point){ r.x1 - 9, y }, 3, 1.2f, color_mix(player_gray(v, 0xa0a0a0), player_color(v, THEME_WHITE), cross.hover));
	player_tip(v, PLAY_DELETE + n, "Delete selected sequence");
	return a.pressed;
}

uint32_t sequence_pads_show(struct panel *p, struct rect r, enum play_form form, const struct sequence_pad pads[PLAY_PADS])
{
	struct player_view v = { p, r, true, PLAY_NOTHING };
	uint32_t pressed = PLAY_NOTHING;

	for (uint32_t i = 0; i < PLAY_PADS; i++) {
		if (sequence(&v, i, &pads[i], place(r, form, i)))
			pressed = PLAY_PAD + i;
	}
	return v.clicked ? v.clicked : pressed;
}
