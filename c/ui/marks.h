#pragma once

#include "paint.h"

//
// The small signs of the header and the players, drawn on the grids of rekordbox's own. `at` is the middle; `k` is how
// many points a step of the grid is.
//

// The arrow of what opens a list, 8 x 4.
void mark_arrow_down(const struct paint *p, struct point at, float k, struct color color);

// A wheel with teeth, 14 across. `back` is what shows in its middle.
void mark_gear(const struct paint *p, struct point at, float k, struct color color, struct color back);

// A dot in a ring, 13 across.
void mark_record(const struct paint *p, struct point at, struct color color);

// The layouts of EXPORT.
enum mark_layout {
	MARK_ONE_PLAYER,
	MARK_TWO_PLAYERS,
	MARK_DUAL_PLAYER,
	MARK_SIMPLE_PLAYER,
	MARK_FULL_BROWSER,
};

void mark_layout(const struct paint *p, struct point at, enum mark_layout layout, struct color color);

// Those of PERFORMANCE: two decks side by side in rows, in columns, four of them, or only the browser.
enum mark_decks {
	MARK_TWO_ROWS,
	MARK_TWO_COLUMNS,
	MARK_FOUR_ROWS,
	MARK_FOUR_COLUMNS,
	MARK_BROWSE,
};

void mark_decks(const struct paint *p, struct point at, enum mark_decks decks, struct color color);

// A ring that is filled up to `value`, from 0 to 1, with a pointer there.
struct knob {
	float radius;			// to the middle of the ring
	float thick;
	float value;
	struct color ring;
	struct color fill;		// as `ring`: only the pointer shows the value
	struct color pointer;
};

void mark_knob(const struct paint *p, struct point at, const struct knob *k);

// `way`: -1 to the left, 1 to the right.

// 4 x 8.
void mark_chevron(const struct paint *p, struct point at, float k, float way, struct color color);

// 8 x 8, with its tip at `tip`.
void mark_triangle(const struct paint *p, struct point tip, float way, struct color color);

// From its middle it goes `half` to each side; its lines are `thick`.
void mark_cross(const struct paint *p, struct point at, float half, float thick, struct color color);

// What opens a menu: three bars, 8 across.
void mark_menu(const struct paint *p, struct point at, float k, struct color color);

// The previous track (`way` -1) or the next one: an arrow and a bar, 10 x 11.
void mark_track(const struct paint *p, struct point at, float k, float way, struct color color);

void mark_play(const struct paint *p, struct point at, float k, struct color color);
void mark_pause(const struct paint *p, struct point at, float k, struct color color);

// A lens with a plus or a minus in it, 12 x 12.
void mark_zoom(const struct paint *p, struct point at, float k, bool plus, struct color color);

// A note, 18 x 25.
void mark_note(const struct paint *p, struct point at, struct color color);

// Of a rating, 11 across.
void mark_star(const struct paint *p, struct point at, bool filled, struct color color);

// Of a comment: a bubble of 12 x 7 with a tail. `at` is its left top.
void mark_bubble(const struct paint *p, struct point at, struct color color);

// Three beats and an arrow, 13 x 10: the grid moves that way.
void mark_grid_move(const struct paint *p, struct point at, float way, struct color color);

// One beat, 2 x 10, whose lower half has another colour.
void mark_grid_here(const struct paint *p, struct point at, struct color color, struct color below);

// A plus or a minus, 11 across.
void mark_tempo(const struct paint *p, struct point at, bool plus, struct color color);

// A line with a barb, 10 x 4: slower or faster for a moment.
void mark_bend(const struct paint *p, struct point at, float k, float way, struct color color);

// Two rings, hooked into each other, 12 x 8.
void mark_link(const struct paint *p, struct point at, float k, struct color color);

// Two frames, 26 x 24: apart, or over each other and blue.
void mark_both(const struct paint *p, struct point at, bool on);

// The knob of A-GAIN, 20 across. `angle`: of its pointer, in degrees from straight up. `lit`: it does something.
void mark_gain(const struct paint *p, struct point at, float angle, bool lit);

// Headphones, 18 x 16.
void mark_headphones(const struct paint *p, struct point at, struct color color);

// 11 x 12.
void mark_scissors(const struct paint *p, struct point at, struct color color);

// Of DRUM CAPTURE: a frame with a dot at its corner.
void mark_capture(const struct paint *p, struct rect r, struct color color);

// Of the project in EDIT, some 15 x 15: a new sheet, a disk to save it on, or a waveform, which is made of it.
enum mark_file {
	MARK_NEW,
	MARK_SAVE,
	MARK_RENDER,
};

void mark_file(const struct paint *p, struct rect r, enum mark_file file, struct color color);
