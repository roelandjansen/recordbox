#include "mix_link.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "marks.h"

#define LIT color_rgb(0x007de1)
#define RED color_rgb(0xe01010)
#define BLACK color_rgb(0x000000)

// Where the lanes begin.
#define LANES 100.0f

static struct rect at(struct rect r, float x, float y, float w, float h)
{
	return (struct rect){ r.x0 + x, r.y0 + y, r.x0 + x + w, r.y0 + y + h };
}

//
// Places
//

struct boxes {
	float first;
	float next;			// from one to the one below
	float height;
};

static struct boxes boxes_of(uint32_t deck_count, bool times)
{
	const float up = times ? 0 : 24;

	return deck_count == 4 ? (struct boxes){ 77 - up, 48, 44 } : (struct boxes){ 81 - up, 69, 55 };
}

float mix_link_height(uint32_t deck_count, bool times)
{
	return (deck_count == 4 ? 298.0f : 244.0f) - (times ? 0 : 24);
}

struct rect mix_lane_place(struct rect r, uint32_t deck, uint32_t deck_count, bool times)
{
	const struct boxes b = boxes_of(deck_count, times);
	const float middle = r.y0 + b.first + b.next * (float)deck + b.height / 2;

	return (struct rect){ r.x0 + LANES, middle - b.next / 2, r.x1, middle + b.next / 2 };
}

//
// Signs
//

// A waveform with a stroke through it, in a ring.
static void sign_silent(const struct player_view *v, struct point o, struct color c)
{
	static const float heights[] = { 3, 6, 3, 8, 4, 9, 3 };
	const struct paint paint = panel_paint(v->p);

	paint_disc(&paint, o, 8.3f, COLOR_NONE, 1, c);
	for (int i = 0; i < 7; i++)
		panel_rect(v->p, player_around((struct point){ o.x - 6 + 2 * (float)i, o.y + 0.5f }, 1, heights[i]), c);
	panel_rect(v->p, player_around((struct point){ o.x, o.y + 0.5f }, 15, 1), c);
	paint_straight(&paint, (struct point){ o.x - 6, o.y - 6 }, (struct point){ o.x + 6, o.y + 6 }, 1, c);
}

// An arrow with two heads.
static void sign_move(const struct player_view *v, struct point o, struct color c)
{
	const struct paint paint = panel_paint(v->p);

	panel_rect(v->p, player_around(o, 8, 2), c);
	paint_polygon(&paint, (struct point[]){ { o.x - 8, o.y }, { o.x - 4, o.y - 4 }, { o.x - 4, o.y + 4 } }, 3, c);
	paint_polygon(&paint, (struct point[]){ { o.x + 8, o.y }, { o.x + 4, o.y + 4 }, { o.x + 4, o.y - 4 } }, 3, c);
}

// A bracket, in a field that is round on its outer side. Once the point is set it has the letter of its deck.
static void sign_mark(const struct player_view *v, struct rect r, bool out, bool set, uint32_t deck)
{
	const struct color fill = set ? LIT : player_gray(v, 0x1b1b1b);
	const struct color c = set ? BLACK : player_color(v, THEME_WHITE);
	const float half = (r.x1 - r.x0) / 2;
	const float x = r.x0 + (out ? 6.5f : 14.5f);
	const float y = r.y0 + 7.5f;
	const float stem = out ? x + 2.5f : x;
	const char letter = (char)('A' + deck);

	player_fill(v, r, half, fill);
	panel_rect(v->p, (struct rect){ out ? r.x0 : r.x0 + half, r.y0, out ? r.x0 + half : r.x1, r.y1 }, fill);
	panel_rect(v->p, (struct rect){ stem, y, stem + 1, y + 9.5f }, c);
	panel_rect(v->p, (struct rect){ x, y, x + 3.5f, y + 1 }, c);
	panel_rect(v->p, (struct rect){ x, y + 8.5f, x + 3.5f, y + 9.5f }, c);
	if (set)
		player_write(v, (struct point){ r.x0 + (out ? 14.5f : 8.5f), r.y0 + 11.5f }, PANEL_FONT_BOLD, 8, c, &letter, 1);
}

//
// The row at the top
//

static void choice(struct player_view *v, uint32_t id, struct rect r, const char *name, bool on, const char *what)
{
	const struct panel_use a = player_react(v, id, r);
	const struct point middle = player_middle(r);

	player_fill(v, r, 1, on ? player_color(v, THEME_BLUE) : color_mix(player_color(v, THEME_BTN), player_gray(v, 0x343434), a.hover));
	player_write(v, (struct point){ middle.x + 1, middle.y + 0.5f }, PANEL_FONT, 10.5f, on ? BLACK : player_color(v, THEME_WHITE), name, strlen(name));
	player_tip(v, id, what);
}

static void step(struct player_view *v, uint32_t id, struct rect r, float way)
{
	const struct panel_use a = player_react(v, id, r);
	const struct point o = player_middle(r);
	struct paint paint;

	player_fill(v, r, 2, color_mix(player_color(v, THEME_BTN), player_gray(v, 0x343434), a.hover));
	paint = panel_paint(v->p);
	paint_line(&paint, (struct point[]){ { o.x - 1.6f * way - 0.5f, o.y - 3.1f }, { o.x + 1.6f * way - 0.5f, o.y }, { o.x - 1.6f * way - 0.5f, o.y + 3.1f } }, 3,
		1.4f, player_gray(v, 0x969696));
	player_tip(v, id, "MIX POINT SELECT:\nSelect Hot Cues/Memory Cues in order as MIX POINT.\nFor tracks without set Hot Cues/Memory Cues, select the current Cue.");
}

// The colour of something that is on, or can be, or cannot.
static struct color state(const struct player_view *v, bool on, bool can, uint32_t cannot)
{
	return on ? LIT : player_gray(v, can ? 0x969696 : cannot);
}

static void link_button(struct player_view *v, struct rect r, bool ready, bool linked)
{
	const struct point middle = player_middle(r);
	const bool lit = linked && !ready;
	struct paint paint;

	player_react(v, MIX_LINK, r);
	if (lit)
		player_fill(v, r, 2, player_color(v, THEME_BLUE));
	paint = panel_paint(v->p);
	paint_outline_inside(&paint, r, 2, 1, lit ? player_color(v, THEME_BLUE) : player_gray(v, ready ? 0x969696 : 0x434343));
	player_write(v, (struct point){ middle.x, middle.y + 0.5f }, PANEL_FONT, 11.8f,
		lit ? BLACK : ready ? player_color(v, THEME_WHITE) : player_gray(v, 0x626262), "MIX POINT LINK", 14);
	player_tip(v, MIX_LINK, "MIX POINT LINK:\nAfter the MIX POINT is set, click this to set the specific point for the track to start playing automatically. \n"
		"If the MIX POINT is not in the correct place after the track has begun playing automatically, click this again to edit.");
}

static void toolbar(struct player_view *v, const struct mix_link *m)
{
	static const float lines[] = { 244, 344, 406 };
	const struct rect r = v->r;
	const struct rect edit = at(r, 295, 5, 31, 16);
	const struct rect silent = at(r, 264, 5, 18, 18);
	const struct rect move = at(r, 364, 2, 22, 22);
	const struct panel_text style = { PANEL_FONT, 11, state(v, m->edits, m->can_silence, 0x626262) };

	panel_rect(v->p, at(r, 0, 2, r.x1 - r.x0, 24), player_color(v, THEME_BG2));
	choice(v, MIX_SET_IN, at(r, 20, 6, 60, 16), "MIX IN", !m->sets_out,
		"MIX IN selection mode:\nAfter the MIX IN deck is selected, the MIX POINT for the start of the mixing can be selected from the Hot Cues/Memory Cues.");
	choice(v, MIX_SET_OUT, at(r, 82, 6, 62, 16), "MIX OUT", m->sets_out,
		"MIX OUT selection mode:\nAfter the MIX OUT deck is selected, the MIX POINT for the start of the mixing can be selected from the Hot Cues/Memory Cues.");
	step(v, MIX_BACK, at(r, 164, 6, 25, 16), -1);
	step(v, MIX_ON, at(r, 199, 6, 25, 16), 1);
	for (int i = 0; i < 3; i++)
		panel_rect(v->p, at(r, lines[i], 8, 1, 12), player_gray(v, 0x323232));

	player_react(v, MIX_SILENT, silent);
	sign_silent(v, player_middle(silent), state(v, m->silent, m->can_silence, 0x404040));
	player_tip(v, MIX_SILENT, "SILENT on/off:\nWhen turned on, the tracks in the MIX IN deck are muted from the start of a track to the Silent end point.");
	panel_rect(v->p, at(r, 287, 13.5f, 5, 1), player_gray(v, 0x404040));
	player_react(v, MIX_EDIT, edit);
	panel_write(v->p, &style, (struct point){ r.x0 + 298, r.y0 + 14.5f }, (struct point){ 0, 0.5f }, "EDIT", 4);
	player_tip(v, MIX_EDIT, "SILENT EDIT on/off:\nWhen turned on, the Silent end point can be changed. "
		"The location of the Silent end point can be changed to any point between the start of a track and the MIX POINT.");
	player_react(v, MIX_MOVE, move);
	sign_move(v, player_middle(move), state(v, m->moves, true, 0));
	player_tip(v, MIX_MOVE, "Waveform Scrolling on/off:\nWhen turned on, the mouse can be used to click and drag the waveforms.");
	link_button(v, at(r, 426, 5, 104, 18), m->ready, m->linked);
}

//
// All of the tracks, a line for each, and what of them the lanes show
//

struct whole {
	float x;
	float y;
	float width;
	double longest;
};

static float whole_x(const struct whole *w, double seconds)
{
	return w->x + (float)(seconds / w->longest) * w->width;
}

static void whole_mark(const struct player_view *v, const struct whole *w, float y, double seconds, struct color c)
{
	const float x = roundf(whole_x(w, seconds));

	panel_rect(v->p, (struct rect){ x - 1, y, x + 3, y + 3 }, player_color(v, THEME_BG));
	panel_rect(v->p, (struct rect){ x, y, x + 2, y + 3 }, c);
}

static void overview(struct player_view *v, struct mix_link *m, const struct whole *w, struct mix_link_use *used)
{
	const double view = fmin(fmax(m->view, 0), w->longest);
	const float x = fminf(whole_x(w, view), w->x + w->width - 4);
	const float width = fmaxf(fminf((float)(m->span / w->longest) * w->width, w->width - (x - w->x)), 4);
	struct panel_use a;

	for (uint32_t i = 0; i < m->deck_count; i++) {
		const struct mix_deck *d = &m->decks[i];
		const float y = w->y + 3 + 3 * (float)i;

		if (!d->there || d->duration <= 0)
			continue;
		panel_rect(v->p, (struct rect){ w->x, y + 0.5f, whole_x(w, d->duration), y + 1.5f }, player_gray(v, 0x7d7d7d));
		if (d->in >= 0)
			whole_mark(v, w, y, d->in, LIT);
		if (d->out >= 0)
			whole_mark(v, w, y, d->out, LIT);
		whole_mark(v, w, y, d->position, player_color(v, THEME_WHITE));
	}
	panel_outline(v->p, (struct rect){ x, w->y + 1, x + width, w->y + 17 }, 1, player_color(v, THEME_WHITE));
	a = panel_react(v->p, MIX_OVERVIEW, (struct rect){ w->x, w->y, w->x + w->width, w->y + 18 }, REACT_CLICK | REACT_DRAG);
	if (a.has_at && (a.dragged || a.clicked)) {
		m->view = fmin(fmax((double)((a.at.x - w->x) / w->width) * w->longest - m->span / 2, 0), fmax(w->longest - m->span / 2, 0));
		used->moved = true;
	}
	used->on_times = panel_mouse_in(v->p, (struct rect){ w->x, w->y, w->x + w->width, w->y + 42 });
}

static void times(const struct player_view *v, const struct mix_link *m, float width)
{
	const struct panel_text style = { PANEL_FONT, 11.6f, player_gray(v, 0x969696) };
	char text[32];

	for (int i = 0; i < 6; i++) {
		const float x = v->r.x0 + LANES + (float)i * ((width - 3.5f) / 6);
		const long long t = llround(fmax(m->view + (double)(x - v->r.x0 - LANES) * m->span / (double)width, 0));

		panel_rect(v->p, (struct rect){ x, v->r.y0 + 62, x + 0.5f, v->r.y0 + 71 }, player_gray(v, 0x4a4a4a));
		snprintf(text, sizeof(text), "%02lld:%02lld", t / 60, t % 60);
		// The first one starts at its line, the others have it in the middle.
		panel_write(v->p, &style, (struct point){ x + (i ? 1.5f : 0), v->r.y0 + 58.5f }, (struct point){ i ? 0.5f : 0, 0.5f }, text, strlen(text));
	}
}

//
// The rest
//

static void deck_box(struct player_view *v, const struct mix_link *m, uint32_t n)
{
	const struct boxes b = boxes_of(m->deck_count, m->times);
	const struct mix_deck *d = &m->decks[n];
	const struct rect r = at(v->r, 1, b.first + b.next * (float)n, 95, b.height);
	const float middle = (r.y0 + r.y1) / 2;
	const struct color face = player_gray(v, 0x323232);
	const char number = (char)('1' + n);
	const bool selected = m->selected == n + 1;

	panel_rect(v->p, r, d->free || selected ? face : color_dim(face, 0.4f));
	if (selected) {
		panel_rect(v->p, (struct rect){ r.x0, r.y0, r.x0 + 16, r.y1 }, player_color(v, THEME_BLUE));
		panel_outline(v->p, r, 1, player_color(v, THEME_BLUE));
	}
	player_write(v, (struct point){ v->r.x0 + 9.25f, middle + 2 }, PANEL_FONT_BOLD, 10.5f, selected ? BLACK : player_gray(v, 0x969696), &number, 1);
	for (int out = 0; out < 2; out++) {
		const uint32_t id = (out ? MIX_MARK_OUT : MIX_MARK_IN) + n;
		const float x = v->r.x0 + (out ? 60 : 25.5f);
		const struct rect mark = { x, middle - 11.5f, x + 24.5f, middle + 13 };
		const bool set = (out ? d->out : d->in) >= 0;

		if (panel_react(v->p, id, mark, REACT_CLICK).clicked && set)
			v->clicked = id;
		sign_mark(v, mark, out, set, n);
		player_tip(v, id, "Displays that the MIX POINT has been set.\nThe MIX POINT setting can be canceled by clicking this button after the MIX POINT has been set.");
	}
}

// Which deck has the point, and where it is.
static void readout(struct player_view *v, uint32_t id, struct point where, const char *label, float room, uint32_t deck, double seconds)
{
	struct panel_text style = { PANEL_FONT, 11.3f, player_gray(v, 0x969696) };
	const struct point left = { 0, 0.5f };
	const float width = panel_width(v->p, &style, label, strlen(label));
	const long long t = (long long)fmax(seconds, 0);
	struct panel_use a;
	struct paint paint;
	struct rect r;
	char text[48];

	if (width > room)
		style.size *= room / width;
	panel_write(v->p, &style, (struct point){ where.x, where.y + 1 }, left, label, strlen(label));
	if (!deck || seconds < 0)
		return;
	style = (struct panel_text){ PANEL_FONT, 11.6f, player_color(v, THEME_WHITE) };
	where.x += id == MIX_CLEAR_IN ? 50 : 55;
	snprintf(text, sizeof(text), "DECK%u  %3lld:%02lld", deck, t / 60, t % 60);
	panel_write(v->p, &style, where, left, text, strlen(text));
	r = (struct rect){ where.x + 84, where.y - 10, where.x + 104, where.y + 10 };
	a = player_react(v, id, r);
	paint = panel_paint(v->p);
	mark_cross(&paint, player_middle(r), 3.5f, 1.3f, color_mix(player_gray(v, 0x969696), player_color(v, THEME_WHITE), a.hover));
	player_tip(v, id, id == MIX_CLEAR_IN ? "Clear the MIX POINT on the MIX IN deck." : "Clear the MIX POINT on the MIX OUT deck.");
}

struct mix_link_use mix_link_show(struct panel *p, struct rect r, struct mix_link *m)
{
	struct player_view v = { p, r, m->tips, MIX_NOTHING };
	struct whole w = { r.x0 + LANES, r.y0 + 31, fmaxf(r.x1 - r.x0 - LANES, 100), 0 };
	const float y = r.y1 - 18.25f;
	struct mix_link_use used = { 0 };

	panel_cut(p, &r);
	panel_rect(p, r, player_color(&v, THEME_BG));
	toolbar(&v, m);
	for (uint32_t i = 0; i < m->deck_count; i++)
		w.longest = fmax(w.longest, m->decks[i].duration);
	if (w.longest > 0)
		overview(&v, m, &w, &used);
	if (m->times)
		times(&v, m, w.width);
	for (uint32_t i = 0; i < m->deck_count; i++)
		deck_box(&v, m, i);

	readout(&v, MIX_CLEAR_IN, (struct point){ r.x0 + 26, y }, "MIX IN :", 44, m->in, m->in ? m->decks[m->in - 1].in : -1);
	readout(&v, MIX_CLEAR_OUT, (struct point){ r.x0 + 205.5f, y }, "MIX OUT :", 50, m->out, m->out ? m->decks[m->out - 1].out : -1);
	if (m->guide.length && r.x1 - r.x0 > 520) {
		const struct panel_text style = { PANEL_FONT, 10.5f, player_gray(&v, 0x969696) };
		const struct rect place = { r.x0 + 400, y - 14, r.x1 - 10, y + 14 };

		if (panel_write_lines(p, &style, place, m->guide.text, m->guide.length)) {
			panel_react(p, MIX_GUIDE, place, 0);
			panel_tip(p, MIX_GUIDE, m->guide.text, m->guide.length);
		}
	}
	panel_cut(p, NULL);
	used.clicked = v.clicked;
	return used;
}

//
// The lanes
//

static float lane_x(const struct mix_lane *l, struct rect r, double seconds)
{
	return r.x0 + (float)((seconds - l->view) * l->scale);
}

// With its tip `down` or up.
static void triangle(const struct paint *paint, float x, float y, float half, float down, struct color c)
{
	paint_polygon(paint, (struct point[]){ { x - half, y }, { x + half, y }, { x, y + down } }, 3, c);
}

static void beat(const struct player_view *v, float x, float top, float bottom, bool bar)
{
	const struct color gray = player_gray(v, 0x808080);

	if (bar) {
		const struct paint paint = panel_paint(v->p);

		panel_rect(v->p, (struct rect){ x, top + 5, x + 1, bottom - 5 }, player_color(v, THEME_WHITE));
		triangle(&paint, x + 0.5f, top, 3, 4, RED);
		triangle(&paint, x + 0.5f, bottom, 3, -4, RED);
		return;
	}
	panel_rect(v->p, (struct rect){ x, top, x + 1, top + 3.5f }, gray);
	panel_rect(v->p, (struct rect){ x - 1, top, x + 2, top + 1 }, gray);
	panel_rect(v->p, (struct rect){ x, bottom - 3.5f, x + 1, bottom }, gray);
	panel_rect(v->p, (struct rect){ x - 1, bottom - 1, x + 2, bottom }, gray);
}

static void point(const struct player_view *v, struct rect r, float x, bool out)
{
	const struct rect tag = { out ? x - 13 : x + 1, r.y0, out ? x - 1 : x + 13, r.y0 + 12 };

	panel_rect(v->p, (struct rect){ x - 1, r.y0, x + 1, r.y1 }, LIT);
	panel_rect(v->p, tag, LIT);
	player_write(v, player_middle(tag), PANEL_FONT_BOLD, 9, BLACK, out ? "]" : "[", 1);
}

// The nearest cue whose sign is there.
static bool cue_at(const struct mix_lane *l, struct rect r, float x, double *seconds)
{
	float nearest = 6;
	bool found = false;

	for (size_t i = 0; i <= l->cue_count; i++) {
		const double t = i < l->cue_count ? l->cues[i].at : l->cue;
		const float away = fabsf(x - lane_x(l, r, t));

		if (away < nearest || (!found && away <= nearest)) {
			nearest = away;
			*seconds = t;
			found = true;
		}
	}
	return found;
}

struct mix_lane_use mix_lane_show(struct panel *p, struct rect r, const struct mix_lane *l)
{
	const struct player_view v = { p, r, false, MIX_NOTHING };
	const struct rect inside = { r.x0 - 3, r.y0, r.x1, r.y1 };
	const float top = r.y0 + 1.5f;
	const float bottom = r.y1 - 1.5f;
	const float here = roundf(lane_x(l, r, l->position));
	const float cue = lane_x(l, r, l->cue);
	struct mix_lane_use used = { 0 };
	struct panel_use a;
	struct paint paint;

	panel_cut(p, &inside);
	for (size_t i = 0; i < l->beat_count; i++)
		beat(&v, roundf(lane_x(l, r, l->beats[i].at)), top, bottom, l->beats[i].bar);
	if (l->silent >= 0) {
		const float x = lane_x(l, r, l->silent);

		panel_rect(p, (struct rect){ lane_x(l, r, 0), r.y0 + 6, x, r.y1 - 6 }, (struct color){ 0, 0, 0, 150 });
		panel_rect(p, (struct rect){ x - 0.5f, r.y0 + 6, x + 0.5f, r.y1 - 6 }, player_gray(&v, 0x969696));
	}
	paint = panel_paint(p);
	for (size_t i = 0; i < l->cue_count; i++) {
		const float x = lane_x(l, r, l->cues[i].at);

		if (x + 4 > inside.x0 && x - 4 < inside.x1)
			triangle(&paint, x, top, 4, 7, l->cues[i].color);
	}
	if (cue + 6.5f > inside.x0 && cue - 6.5f < inside.x1)
		triangle(&paint, cue, bottom + 1, 6.5f, -10, player_color(&v, THEME_CUE_MARK));
	if (l->in >= 0)
		point(&v, r, roundf(lane_x(l, r, l->in)), false);
	if (l->out >= 0)
		point(&v, r, roundf(lane_x(l, r, l->out)), true);
	panel_rect(p, (struct rect){ here, r.y0, here + 1, r.y1 }, player_gray(&v, 0x717171));
	if (l->bars.length) {
		const struct panel_text style = { PANEL_FONT_BOLD, (l->small ? 11 : 13) / 1.1172f, player_color(&v, THEME_BEAT_BLUE) };

		panel_write(p, &style, (struct point){ here - 2, r.y0 + 9 }, (struct point){ 1, 0.5f }, l->bars.text, l->bars.length);
	}
	panel_cut(p, NULL);

	a = panel_react(p, 1, r, REACT_CLICK | REACT_DRAG);
	if (l->moves) {
		if (a.dragged)
			used.moved = a.moved.x;
	} else if (a.clicked && a.has_at) {
		const bool near = a.at.y < top + 9 || a.at.y > bottom - 10;

		used.clicked = true;
		used.on_cue = near && cue_at(l, r, a.at.x, &used.at);
		if (!used.on_cue)
			used.at = l->view + (double)(a.at.x - r.x0) / l->scale;
	}
	return used;
}
