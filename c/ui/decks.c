#include "decks.h"

#include <math.h>

#include "marks.h"
#include "player_parts.h"

// The places are from the left top, measured from rekordbox's.
static struct point place(const struct player_view *v, float x, float y)
{
	return (struct point){ v->r.x0 + x, v->r.y0 + y };
}

static void fader(struct player_view *v, const struct decks *d, struct decks_use *done)
{
	const struct point top = place(v, d->dual ? 97 : 38, 162);
	const float x = top.x;
	const float bottom = v->r.y0 + 215;
	const float length = bottom - top.y;
	const struct color letters = player_gray(v, 0x989898);
	const struct color rail = player_gray(v, 0x323232);
	const struct panel_use a = panel_react(v->p, DECKS_FADER, (struct rect){ x - 16, top.y - 5, x + 16, bottom + 5 }, REACT_CLICK | REACT_DRAG);

	*done = (struct decks_use){ .fader = d->fader };
	if ((a.dragged || a.clicked) && a.has_at) {
		done->moved = true;
		done->fader = fminf(fmaxf((a.at.y - top.y) / length, 0), 1);
	}
	if (a.double_clicked) {
		done->moved = true;
		done->fader = 0.5f;
	}
	player_write(v, (struct point){ x, v->r.y0 + 150 }, PANEL_FONT_BOLD, 10, letters, "A", 1);
	player_write(v, (struct point){ x, v->r.y0 + (d->dual ? 226 : 230) }, PANEL_FONT_BOLD, 10, letters, "B", 1);
	panel_rect(v->p, (struct rect){ x - 0.5f, top.y, x + 0.5f, bottom }, rail);
	panel_rect(v->p, (struct rect){ x - 12, top.y, x + 12, top.y + 1 }, rail);
	panel_rect(v->p, (struct rect){ x - 12, bottom - 1, x + 12, bottom }, rail);
	panel_rect(v->p, player_around((struct point){ x, top.y + done->fader * length }, 28, 3), color_mix(player_gray(v, 0x646464), player_gray(v, 0x8c8c8c), a.hover));
	player_tip(v, DECKS_FADER, "CROSSFADER:\nOutputs audio of each channel according to the curve characteristics set in [Preferences].");
}

// At the right end of the waveforms.
static void link(struct player_view *v, bool linked)
{
	const struct rect r = { v->r.x1 - 30, v->r.y0 + 173, v->r.x1, v->r.y0 + 203 };
	const struct panel_use a = player_react(v, DECKS_LINK, r);
	struct paint paint;

	panel_rect(v->p, r, color_mix(player_gray(v, 0x0a0a0a), player_gray(v, 0x1e1e1e), a.hover));
	paint = panel_paint(v->p);
	mark_link(&paint, player_middle(r), 1.25f, linked ? player_color(v, THEME_BLUE) : player_gray(v, 0x686868));
	player_tip(v, DECKS_LINK, "Link the waveforms:\nScrolling one enlarged waveform moves both decks.");
}

// Between the jumps of the two.
static void both(struct player_view *v, bool on)
{
	const struct point at = place(v, 35, 188);
	const struct rect r = player_around(at, 30, 26);
	const struct panel_use a = player_react(v, DECKS_BOTH, r);
	struct paint paint;

	if (a.hover > 0)
		player_fill(v, r, 2, color_fade(player_gray(v, 0x2a2a2a), a.hover));
	paint = panel_paint(v->p);
	mark_both(&paint, at, on);
	player_tip(v, DECKS_BOTH, "Dual control:\nBeat jumps move both decks together.");
}

struct decks_use decks_show(struct panel *p, struct rect r, const struct decks *d)
{
	struct player_view v = { p, r, d->tips, DECKS_NOTHING };
	const float waves = r.x0 + (d->dual ? 124 : 79);
	struct decks_use done;

	fader(&v, d, &done);
	player_zoom(&v, DECKS_ZOOM_IN, (struct rect){ waves, r.y0 + 148, waves + 24, r.y0 + 224 }, waves + 11);
	link(&v, d->linked);
	if (d->dual)
		both(&v, d->both);
	done.clicked = v.clicked;
	return done;
}
