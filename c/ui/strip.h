#pragma once

#include "panel.h"

//
// The strip below the waveform of the player in EXPORT: the tabs at the left, and beside them hot cues, memory cues and
// loops. What GRID has is in strip_grid.h; the stems are not here yet. The program opens the lists of STRIP_SIZES and
// STRIP_MENU, and the menu of a hot cue.
//

#define STRIP_PADS 8

enum strip_tab {
	STRIP_CUE_LOOP,
	STRIP_GRID,
	STRIP_STEMS,			// it has no tab at the left
};

// The numbers of the controls.
enum strip_control {
	STRIP_NOTHING,
	STRIP_TAB_CUE_LOOP,
	STRIP_TAB_GRID,
	STRIP_MEMORY,
	STRIP_MEMORY_PREVIOUS,
	STRIP_MEMORY_NEXT,
	STRIP_MEMORY_DELETE,
	STRIP_AUTO,
	STRIP_MANUAL,
	STRIP_SHORTER,			// with STRIP_AUTO, up to STRIP_LONGER
	STRIP_LOOP,
	STRIP_SIZES,
	STRIP_LONGER,
	STRIP_IN,			// with STRIP_MANUAL, up to STRIP_RELOOP
	STRIP_OUT,
	STRIP_RELOOP,
	STRIP_OPEN_STEMS,
	STRIP_QUANTIZE,
	STRIP_MENU,
	STRIP_PAD = 32,			// and one more for each
	STRIP_CLEAR = STRIP_PAD + STRIP_PADS,	// the same
};

struct strip_pad {
	struct color color;		// of its hot cue
	bool set;			// there is one
};

struct strip {
	uint32_t tab;			// enum strip_tab
	struct strip_pad pads[STRIP_PADS];

	//
	// Loops
	//
	bool automatic;			// a loop of so many beats; otherwise by its two ends
	bool looping;
	bool loop_start;		// its start is set
	bool can_reloop;		// there was one
	uint32_t moves;			// the arrow keys move this end: 1 the start, 2 the end, 0 none
	bool blink;			// the button of that end is bright now
	const char *beats;		// the length
	size_t beats_length;

	bool stems;			// there is a button for them
	bool quantize;
	bool tips;
};

// What the user did.
struct strip_use {
	uint32_t clicked;		// enum strip_control
	uint32_t pressed;		// a pad, at once and not only when it is let go: 1 for the first
};

struct strip_use strip_show(struct panel *p, struct rect r, const struct strip *s);
