#pragma once

#include "panel.h"

//
// The row below the mixer of PERFORMANCE: MIX and LEVEL of the headphones, and the crossfader between the buttons that
// put each deck on its left or its right side. The program shows the values beside the knobs and the crossfader.
//

#define MIXER_ROW_DECKS 4

// Which side of the crossfader a deck is on.
enum mixer_side {
	MIXER_BOTH,			// it is not for this deck
	MIXER_LEFT,
	MIXER_RIGHT,
};

// The numbers of the controls.
enum mixer_row_control {
	MIXER_ROW_NOTHING,
	MIXER_ROW_MIX,
	MIXER_ROW_LEVEL,
	MIXER_ROW_HEADPHONES,		// only for a tip
	MIXER_ROW_FADER,
	MIXER_ROW_LEFT,			// one for each deck
	MIXER_ROW_RIGHT = MIXER_ROW_LEFT + MIXER_ROW_DECKS,
};

struct mixer_row {
	float middle;			// of the crossfader, from the left of the window
	uint32_t decks;			// how many there are

	//
	// What the user can change. Knobs and the crossfader go from 0 to 1.
	//
	float mix;			// from the decks with CUE to the master
	float level;
	float fader;
	uint32_t sides[MIXER_ROW_DECKS];	// enum mixer_side

	bool headphones;		// there is an output for them
	bool locked;			// the crossfader moves by itself
	float fader_at;			// mixer_row_show tells where the handle is, from the left of the window
};

// Returns whether the crossfader or a side changed.
bool mixer_row_show(struct panel *p, struct rect r, struct mixer_row *m);
