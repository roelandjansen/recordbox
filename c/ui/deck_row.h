#pragma once

#include "loops.h"

//
// The row of buttons of each deck when EXPORT has two of them: the grid, MEMORY, loops, the tempo, bends, MT, RST and Q.
// The program opens the list of the lengths of a loop, and shows a field over the tempo when it is clicked.
//

// The numbers of the controls.
enum deck_row_control {
	DECK_ROW_NOTHING,
	DECK_ROW_GRID_LEFT,		// goes on while it is held, as does DECK_ROW_GRID_RIGHT
	DECK_ROW_GRID_HERE,
	DECK_ROW_GRID_RIGHT,
	DECK_ROW_MEMORY,
	DECK_ROW_AUTO,
	DECK_ROW_MANUAL,
	DECK_ROW_LOOPS,			// the first of enum loops_control
	DECK_ROW_SLOWER = DECK_ROW_LOOPS + LOOPS_CONTROLS,	// goes on while it is held, as does DECK_ROW_FASTER
	DECK_ROW_TEMPO,
	DECK_ROW_FASTER,
	DECK_ROW_BEND_DOWN,		// only while it is held, as DECK_ROW_BEND_UP
	DECK_ROW_BEND_UP,
	DECK_ROW_MASTER_TEMPO,
	DECK_ROW_RESET,
	DECK_ROW_QUANTIZE,
};

struct deck_row {
	bool loaded;			// there is a track
	struct loops loops;

	//
	// The tempo
	//
	double bpm;			// as it is played; 0: not known
	bool follows;			// the other deck sets it
	bool typing;			// the program has its field there
	bool master_tempo;

	bool quantize;
	bool tips;
};

// Returns the control that was clicked.
uint32_t deck_row_show(struct panel *p, struct rect r, const struct deck_row *d);

// Of the tempo.
struct rect deck_row_field(struct rect r);
