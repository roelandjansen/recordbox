#pragma once

#include "player_parts.h"

//
// The lower half of a deck in PERFORMANCE, beside its pads: the box for loops, and the platter with CUE, PLAY and the tempo.
//

//
// Loops, in a place of 68 x 87
//

enum loop_box_control {
	LOOP_BOX_NOTHING,
	LOOP_BOX_SIZE,			// starts a loop of this size, or ends it
	LOOP_BOX_HALVE,
	LOOP_BOX_DOUBLE,
	LOOP_BOX_RELOOP,		// these three are there instead if they are set by hand
	LOOP_BOX_IN,
	LOOP_BOX_OUT,
	LOOP_BOX_AUTO,
	LOOP_BOX_MANUAL,
};

struct loop_box {
	bool manual;			// they are set by hand
	bool looping;
	const char *beats;		// the size
	size_t beats_length;
};

// Returns the control that was clicked.
uint32_t loop_box_show(struct panel *p, struct rect r, const struct loop_box *b);

//
// The platter
//

enum platter_size {
	PLATTER_ROWS,			// two decks side by side, 200 wide
	PLATTER_LOW,			// four, 188
	PLATTER_COLUMNS,		// two in 2Deck Vertical, 222
};

enum platter_control {
	PLATTER_NOTHING,
	PLATTER_SOURCE,
	PLATTER_CUE,
	PLATTER_PLAY,
	PLATTER_JOG,			// dragged; the program does what it is for
	PLATTER_BPM,			// the same
	PLATTER_RANGE,
	PLATTER_SLOWER,			// these three only while the mouse is there
	PLATTER_FASTER,
	PLATTER_RESET,
	PLATTER_SLIP,
	PLATTER_QUANTIZE,
	PLATTER_MASTER_TEMPO,
	PLATTER_DISC,			// only whether the mouse is there
};

struct platter {
	bool loaded;			// there is a track
	bool ready;			// and it can be turned
	bool playing;
	bool cue_lit;

	//
	// In degrees clockwise from the right
	//
	float angle;			// where the track is
	float cue_angle;		// where the cue point is
	float next;			// how far it is to the next hot cue; 0: no need to show it
	struct color next_color;

	//
	// Tempo
	//
	double bpm;
	double percent;			// how much faster than the track is
	double range;			// how far it can go, in percent; from 100 on it is WIDE
	bool follows;			// another deck, so that it cannot be dragged
	bool dim;			// Automix is changing it

	//
	// Buttons that stay on
	//
	bool slip;
	bool quantize;
	bool master_tempo;
};

// What the user did.
struct platter_use {
	uint32_t clicked;		// enum platter_control, but not PLATTER_CUE
	bool cue_pressed;		// just now
	bool cue_held;			// it still is
};

struct platter_use platter_show(struct panel *p, struct rect r, enum platter_size size, const struct platter *t);

// Where they are, from the left top of the panel.
struct platter_places {
	struct point middle;
	float radius;			// of the platter
	struct point cue;
	struct point play;
	struct point range;
	struct point slip;
	struct point quantize;
	struct point master_tempo;
};

struct platter_places platter_find(enum platter_size size);
