#pragma once

#include "player_parts.h"

//
// What the three rows of effects of PERFORMANCE have in common: beat_fx.h, color_fx.h and merge_fx.h. rekordbox places
// their controls in a width of 1280: what is across is scaled to the width of the window, what is down is not.
//

struct fx_text {
	const char *text;		// NULL: none
	size_t length;
};

struct fx_lay {
	float x;
	float y;
	float k;			// points for one of the 1280
};

struct fx_lay fx_row(struct rect r);

// Rounded outwards to whole points.
struct rect fx_at(struct fx_lay l, float x, float y, float w, float h);

// A part with its own origin, whose width is rounded first.
struct fx_lay fx_part(struct fx_lay l, float x, float y, float w);

// The same, but with the places of the whole.
struct fx_lay fx_section(struct fx_lay l, float x, float w);

// Each side goes inwards.
struct rect fx_inside(struct rect r, float x, float y);

// In the middle, with smaller letters if there is no room for it.
void fx_write(const struct player_view *v, struct rect r, float size, struct color c, struct fx_text s);

struct fx_text fx_word(const char *s);

// Blue while it is lit. It has no reaction and other letters if it cannot be used.
void fx_button(struct player_view *v, uint32_t id, struct rect r, float size, struct fx_text s, bool lit, bool enabled, const char *what);

// One of two, with an edge while the other one is chosen. Returns whether it was pressed just now.
bool fx_choice(struct player_view *v, uint32_t id, struct rect r, struct fx_text s, bool lit, const char *what);

// The same with this many dots.
void fx_mode(struct player_view *v, uint32_t id, struct rect r, int dots, bool lit, const char *what);

// The two parts of a button with a list: only their outer corners are round. `left`: the first one.
void fx_half(const struct player_view *v, struct rect r, bool left, struct color c);

// Opens a list.
void fx_list(struct player_view *v, uint32_t id, struct rect r, struct point sign, float k, const char *what);

// `way`: -1 or 1. `enabled`: it goes further.
void fx_arrow(struct player_view *v, uint32_t id, struct rect r, float way, bool enabled, const char *what);

struct fx_turned {
	bool changed;
	bool active;			// the mouse is on it
};

// Its ring is blue from its start, or with `middle` from there, up to the value, which is from 0 to 1. A double click
// puts it in the middle.
struct fx_turned fx_knob(struct player_view *v, uint32_t id, struct point at, float radius, bool middle, float *value, const char *what);

// Only the picture.
void fx_knob_still(const struct player_view *v, struct point at, float radius, float value, struct color pointer);

// In place of a knob that is not there.
void fx_knob_none(const struct player_view *v, struct point at, float radius);
