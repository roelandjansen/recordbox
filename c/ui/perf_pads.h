#pragma once

#include "player_parts.h"

//
// The pads of a deck in PERFORMANCE. The program opens the list of their modes, and the menus.
//

enum pads_form {
	PADS_LIST,			// columns of four, which go on to the right
	PADS_COLUMN,			// one, which goes on below
	PADS_GRID,			// four in a row, as on a controller, and more rows below
};

// The numbers of the controls.
enum pads_control {
	PADS_NOTHING,
	PADS_MODE,			// the button that opens the list
	PADS_BAR,			// what shows how far they are scrolled
	PADS_PAD = 16,			// and one more for each
	PADS_DELETE = 48,		// the same
};

// Returns whether it was clicked.
bool pads_mode_show(struct panel *p, struct rect r, const char *mode, size_t length, bool tips);

//
// HOT CUE
//

#define HOT_PADS 16

struct hot_pad {
	bool set;
	bool loop;
	struct color color;
	double start;			// in seconds
	const char *comment;
	size_t comment_length;
};

struct hot_pads {
	enum pads_form form;
	bool loaded;			// there is a track
	bool choose;			// only one of them is wanted, so they cannot be deleted
	uint32_t chosen;		// from 1; 0: none
	struct hot_pad pads[HOT_PADS];
};

// `scrolled`: how far, from 0 to 1. Returns the pad that was pressed, or whose cross was clicked. A pad can also be clicked
// with the right button.
uint32_t hot_pads_show(struct panel *p, struct rect r, const struct hot_pads *h, float *scrolled);
