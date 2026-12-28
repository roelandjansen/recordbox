#pragma once

#include "panel.h"

//
// What the tab GRID shows in the strip below the waveform, see strip.h: the beats and the phrases of the track. Over the
// place of the BPM the program has a field to type in. It shows that between the two functions, so that the Tab key
// goes from left to right. It also opens the lists of STRIP_GRID_PHRASE and STRIP_MENU.
//

// The numbers of the controls. They are not those of enum strip_control, as both are in one strip; STRIP_QUANTIZE and
// STRIP_MENU are here too.
enum strip_grid_control {
	STRIP_GRID_FIRST_BEAT = 64,
	STRIP_GRID_TAP,
	STRIP_GRID_LEFT,		// these four go on while they are held
	STRIP_GRID_RIGHT,
	STRIP_GRID_EXPAND,
	STRIP_GRID_SHRINK,
	STRIP_GRID_DOUBLE,
	STRIP_GRID_HALVE,
	STRIP_GRID_WHOLE,
	STRIP_GRID_PARTIAL,
	STRIP_GRID_UNDO,
	STRIP_GRID_REDO,
	STRIP_GRID_METRONOME,
	STRIP_GRID_VOLUME,
	STRIP_GRID_LOCK,
	STRIP_GRID_CUT,
	STRIP_GRID_PHRASE,
	STRIP_GRID_CLEAR,
};

struct strip_grid {
	bool loaded;			// there is a track
	bool locked;			// its analysis
	bool partial;			// changes are for the beats from here on
	bool can_undo;
	bool can_redo;
	bool metronome;
	uint32_t volume;		// of the metronome, from 1 to 3

	const char *phrase;		// the kind of the one that is played; NULL: there is none
	size_t phrase_length;
	bool phrases_edited;

	bool quantize;
	bool tips;
};

// Its heading, the button for the first beat, and what is behind the BPM. Both return the control that was clicked.
uint32_t strip_grid_begin(struct panel *p, struct rect r, const struct strip_grid *g);

struct rect strip_grid_bpm(struct rect r);

// All the rest.
uint32_t strip_grid_show(struct panel *p, struct rect r, const struct strip_grid *g);
