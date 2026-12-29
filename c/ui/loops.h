#pragma once

#include "player_parts.h"

//
// The buttons for the loop of a player: a loop of so many beats, or one by its two ends. They are in the strip of
// strip.h and in the row of each of two decks, see deck_row.h. The program opens the list of LOOPS_SIZES.
//

// The numbers of the controls, after the first one that the panel has for them.
enum loops_control {
	LOOPS_SHORTER,			// with `automatic`, up to LOOPS_LONGER
	LOOPS_LOOP,
	LOOPS_SIZES,
	LOOPS_LONGER,
	LOOPS_IN,			// without it, up to LOOPS_RELOOP
	LOOPS_OUT,
	LOOPS_RELOOP,
	LOOPS_CONTROLS
};

struct loops {
	bool automatic;			// a loop of so many beats; otherwise by its two ends
	bool looping;
	bool loop_start;		// its start is set
	bool can_reloop;		// there was one
	uint32_t moves;			// the arrow keys move this end: 1 the start, 2 the end, 0 none
	bool blink;			// the button of that end is bright now
	const char *beats;		// the length
	size_t beats_length;
};

// Where a panel has them.
struct loops_look {
	struct rect shorter;
	struct rect field;		// with the length
	struct rect longer;
	struct rect in;
	struct rect out;
	struct rect reloop;
	float rise;			// how far the length is above the middle of its field
	struct color down;		// of the arrows while they are pressed
	float size;			// of the texts of the two ends and of the way back
};

void loops_show(struct player_view *v, uint32_t first, const struct loops_look *look, const struct loops *l);
