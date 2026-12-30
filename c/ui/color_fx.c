#include "color_fx.h"

#include <math.h>

#include "marks.h"

struct view {
	struct player_view v;
	struct color_fx *f;
	struct fx_lay row;
	struct fx_lay body;
	bool tall;
	uint32_t turned;
};

static struct color white(const struct view *w)
{
	return player_color(&w->v, THEME_WHITE);
}

// It rests in the middle when it comes there, but it can be turned away from it as slowly as one likes.
static float settle(float before, float now)
{
	const float from = before - 0.5f;
	const float to = now - 0.5f;

	return from * to < 0 || (fabsf(to) < fabsf(from) && fabsf(to) < 0.015f) ? 0.5f : now;
}

static void channel_knob(struct view *w, uint32_t n, struct rect r)
{
	struct color_fx_channel *c = &w->f->channels[n];
	const float radius = w->tall ? 12.6f : 7.6f;
	const float before = c->value;

	if (!c->there) {
		fx_knob_none(&w->v, player_middle(r), radius);
	} else if (fx_knob(&w->v, COLOR_FX_KNOB + n, player_middle(r), radius, true, &c->value, "COLOR of this channel; in the middle it is off.").changed) {
		c->value = settle(before, c->value);
		w->turned = COLOR_FX_KNOB + n;
	}
}

static void title(struct view *w, uint32_t n, struct rect r)
{
	static const char names[] = "S3124M";
	const bool there = w->f->channels[n].there;

	fx_write(&w->v, r, 10, there ? white(w) : player_color(&w->v, THEME_OFF), (struct fx_text){ names + n, 1 });
	if (!there) {
		panel_react(w->v.p, COLOR_FX_NAME + n, r, 0);
		player_tip(&w->v, COLOR_FX_NAME + n, n == 0 ? "For the sampler: Preferences > Controller > Effect > Apply CFX to Sampler." :
			"Decks 3 and 4 are in the 4Deck layout.");
	}
}

static void modes(struct view *w)
{
	const bool multi = w->f->multi;
	const struct rect many = w->tall ? fx_at(w->row, 59, 12, 24, 24) : fx_at(w->row, 70, 3, multi ? 26 : 18, 18);
	const struct rect one = w->tall ? fx_at(w->row, 59, 38, 24, 24) : multi ? fx_at(w->row, 101, 3, 26, 18) : fx_at(w->row, 90, 3, 18, 18);

	fx_mode(&w->v, COLOR_FX_MULTI, fx_inside(many, 0.5f, 0), 3, multi, "CFX multi-mode: an effect for each channel.");
	fx_mode(&w->v, COLOR_FX_SINGLE, fx_inside(one, 0.5f, 0), 1, !multi, "CFX single-mode: one effect for all channels.");
}

static void param(struct view *w)
{
	const struct fx_lay l = w->body;
	const bool multi = w->f->multi;
	const float x = multi ? 143 : 439;
	const float radius = !w->tall ? 7.6f : multi ? 12.6f : 9.6f;
	const struct rect label = !w->tall ? fx_at(l, x, 1, 42, 22) : multi ? fx_at(l, 224, 12, 53, 12) : fx_at(l, 583, 13, 44, 10);
	const struct rect knob = !w->tall ? fx_at(l, x + 42, 1, 22, 22) : multi ? fx_at(l, 233, 35, 32, 30) : fx_at(l, 592, 32, 26, 24);

	fx_write(&w->v, label, 9, white(w), fx_word("PARAM"));
	if (fx_knob(&w->v, COLOR_FX_PARAM, player_middle(knob), radius, false, &w->f->param,
			multi ? "PARAM of the effect that was used last." : "PARAM of the effect.").changed)
		w->turned = COLOR_FX_PARAM;
}

// Each channel has its own effect.
static void channels(struct view *w)
{
	static const float X[] = { 317, 428, 540, 653, 765, 877 };

	for (uint32_t n = 0; n < COLOR_FX_CHANNELS; n++) {
		const struct color_fx_channel *c = &w->f->channels[n];
		struct fx_lay l = w->tall ? fx_part(w->body, X[n], 12, 86) : w->body;
		struct rect name;
		struct rect list;
		struct point sign;

		if (!w->tall)
			l.x += (227 + 139 * (float)n) * l.k;
		title(w, n, w->tall ? fx_at(l, 0, 26, 53, 17) : fx_at(l, 0, 0, 20, 24));
		if (c->there) {
			name = fx_inside(w->tall ? fx_at(l, 2, 0, 64, 18) : fx_at(l, 21, 3, 68, 18), 0.5f, 0);
			list = fx_inside(w->tall ? fx_at(l, 66, 0, 18, 18) : fx_at(l, 89, 3, 18, 18), 0.5f, 0);
			sign = player_middle(list);
			sign.y += 0.5f;
			fx_button(&w->v, COLOR_FX_NAME + n, name, 9, c->name, c->on, true, "Turns the effect on/off.");
			fx_list(&w->v, COLOR_FX_LIST + n, list, sign, 1, "Select the effect.");
		}
		channel_knob(w, n, w->tall ? fx_at(l, 53, 23, 32, 30) : fx_at(l, 110, 1, 22, 22));
	}
}

static void effect(struct view *w)
{
	struct rect name;
	struct rect list;
	struct paint paint;

	if (w->tall) {
		struct fx_lay l = fx_part(w->body, 299, 0, 181);

		l.k *= 181.0f / 209;
		list = fx_at(l, 175, 29, 32, 18);
		name = fx_at(l, 89, 29, 86, 18);
		name.x1 = list.x0 - 1;
	} else {
		list = fx_at(w->row, 381, 4, 16, 16);
		name = fx_at(w->row, 323, 4, 58, 16);
		name.x0 += 1;
		name.x1 -= 4;
	}
	player_fill(&w->v, name, 2, player_gray(&w->v, 0x1e1e1e));
	paint = panel_paint(w->v.p);
	paint_outline_inside(&paint, name, 2, 0.75f, player_color(&w->v, THEME_BLUE));
	fx_write(&w->v, name, 9, white(w), w->f->name);
	if (w->f->user) {
		const struct rect both = { name.x0, name.y0, list.x1, name.y1 };

		player_react(&w->v, COLOR_FX_EFFECT, both);
		paint = panel_paint(w->v.p);
		mark_arrow_down(&paint, (struct point){ player_middle(list).x, player_middle(list).y + 0.5f }, 1, white(w));
		player_tip(&w->v, COLOR_FX_EFFECT, "Select the effect.");
	}
}

// One effect for all of them.
static void all(struct view *w)
{
	static const float X[] = { 641, 720, 800, 880, 960, 1040 };
	static const float LOW[] = { 560, 640, 720, 799, 879, 959 };
	const struct rect standard = w->tall ? fx_at(w->row, 117, 27, 66, 18) : fx_at(w->row, 152, 3.5f, 66, 16);
	const struct rect user = w->tall ? fx_at(w->row, 185, 27, 66, 18) : fx_at(w->row, 220, 3.5f, 66, 16);

	fx_choice(&w->v, COLOR_FX_DEFAULT, fx_inside(standard, 0.5f, 0), fx_word("DEFAULT"), !w->f->user, "The effect of the mixer: FILTER.");
	fx_choice(&w->v, COLOR_FX_USER, fx_inside(user, 0.5f, 0), fx_word("USER"), w->f->user, "An effect that is chosen here.");
	effect(w);
	param(w);
	for (uint32_t n = 0; n < COLOR_FX_CHANNELS; n++) {
		const struct fx_lay l = w->body;

		title(w, n, w->tall ? fx_at(l, X[n] - 6, 13, 44, 10) : fx_at(l, LOW[n] - 22, 0, 21, 24));
		channel_knob(w, n, w->tall ? fx_at(l, X[n], n ? 28 : 29, 32, 30) : fx_at(l, LOW[n], 1, 22, 22));
	}
}

struct color_fx_use color_fx_show(struct panel *p, struct rect r, struct color_fx *f)
{
	const bool tall = r.y1 - r.y0 > 24.5f;
	const struct fx_lay row = fx_row(r);
	const struct fx_lay body = !tall ? row : f->multi ? fx_section(row, 224, 900) : fx_section(row, 299, 917);
	struct view w = { { p, r, f->tips, COLOR_FX_NOTHING }, f, row, body, tall, COLOR_FX_NOTHING };
	const struct panel_text style = { PANEL_FONT_BOLD, 12.5f, player_gray(&w.v, 0x8c8c8c) };

	panel_rect(p, r, player_gray(&w.v, 0x1e1e1e));
	panel_write(p, &style, (struct point){ r.x0 + 10.5f, player_middle(r).y - 0.5f }, (struct point){ 0, 0.5f }, "CFX", 3);
	modes(&w);
	if (f->multi) {
		param(&w);
		channels(&w);
	} else {
		all(&w);
	}
	return (struct color_fx_use){ w.v.clicked, w.turned };
}
