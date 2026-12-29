#pragma once

#include "panel.h"

//
// What the tab GRID of a deck in PERFORMANCE shows in place of its pads: the beats and the phrases of the track. As in
// strip_grid.h the program shows a field for the BPM between the two functions, and opens the list of PERF_GRID_PHRASE.
//

enum perf_grid_control {
	PERF_GRID_NOTHING,
	PERF_GRID_FIRST_BAR,
	PERF_GRID_GAIN,
	PERF_GRID_PLAY,
	PERF_GRID_CENTER,
	PERF_GRID_TAP,
	PERF_GRID_LEFT_FAST,		// these eight go on while they are held
	PERF_GRID_LEFT,
	PERF_GRID_RIGHT,
	PERF_GRID_RIGHT_FAST,
	PERF_GRID_SHRINK_FAST,
	PERF_GRID_SHRINK,
	PERF_GRID_EXPAND,
	PERF_GRID_EXPAND_FAST,
	PERF_GRID_DOUBLE,
	PERF_GRID_HALVE,
	PERF_GRID_WHOLE,
	PERF_GRID_PARTIAL,
	PERF_GRID_UNDO,
	PERF_GRID_REDO,
	PERF_GRID_LOCK,
	PERF_GRID_METRONOME,
	PERF_GRID_VOLUME,
	PERF_GRID_CUT,
	PERF_GRID_PHRASE,
	PERF_GRID_CLEAR,
};

struct perf_grid {
	//
	// The place: rekordbox has it a little further on in some layouts. To the right only if there is room
	//
	struct point from;
	bool below;			// the phrases are under the beats, not at their right

	//
	// The track
	//
	bool loaded;
	bool playing;
	bool locked;			// its analysis
	bool beats;			// it has some
	bool partial;			// changes are for the beats from here on
	bool can_undo;
	bool can_redo;
	float gain;			// of the knob, from 0 to 1
	float gain_rest;		// after a double click

	bool metronome;
	uint32_t volume;		// of the metronome, from 1 to 3

	const char *phrase;		// the kind of the one that is played; NULL: there is none
	size_t phrase_length;
	bool phrases_edited;

	bool tips;
};

struct perf_grid_use {
	uint32_t clicked;		// what can be used now
	bool turned;			// the knob, to:
	float gain;
};

// All up to the BPM, and what is behind that.
struct perf_grid_use perf_grid_begin(struct panel *p, struct rect r, const struct perf_grid *g);

struct rect perf_grid_bpm(struct rect r, const struct perf_grid *g);

// All the rest.
struct perf_grid_use perf_grid_show(struct panel *p, struct rect r, const struct perf_grid *g);
