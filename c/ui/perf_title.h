#pragma once

#include "title.h"

//
// The top of a deck in PERFORMANCE: its number, what title.h shows, KEY SYNC with the shift of the key, BEAT SYNC and
// MASTER. The gray behind it is of the program, as the waveform of the whole track begins under the buttons.
//

enum perf_title_layout {
	PERF_TITLE_TWO,			// decks, beside the mixer or without one
	PERF_TITLE_TWO_HIGH,		// the waveforms go from top to bottom
	PERF_TITLE_FOUR,
	PERF_TITLE_FOUR_HIGH,
	PERF_TITLE_FOUR_SIMPLE,		// without pads and platters
	PERF_TITLE_BROWSE,		// the same; the tempo shows here
	PERF_TITLE_LAYOUTS
};

// The numbers of the controls.
enum perf_title_control {
	PERF_TITLE_NOTHING,
	PERF_TITLE_ARTWORK,		// to unload the track, with the keyboard: PERF_TITLE_LOAD is over it
	PERF_TITLE_LOAD,		// to load the track that is selected
	PERF_TITLE_DRAG,		// the title, which can be dragged to the sampler; a click is as PERF_TITLE_LOAD
	PERF_TITLE_KEY_SYNC,
	PERF_TITLE_KEY_LOWER,
	PERF_TITLE_KEY_HIGHER,
	PERF_TITLE_KEY_RESET,
	PERF_TITLE_SYNC,
	PERF_TITLE_RATE,
	PERF_TITLE_MASTER,
	PERF_TITLE_NAME,		// only for the tip of a long one
	PERF_TITLE_ARTIST,
};

struct perf_title {
	struct title track;		// the key and the tempo as they are played
	uint32_t layout;		// enum perf_title_layout
	uint32_t number;		// of the deck, from 1
	bool active;			// the deck that keys and menus are for
	bool hidden;			// the artwork, the title and the artist

	//
	// The key
	//
	bool key_sync;
	struct title_text shift;	// such as "+1"

	//
	// The tempo
	//
	bool sync;
	bool beats;			// it also puts the beats together, not only the tempo
	bool master;
	struct title_text rate;		// how many times the tempo of the master, such as "x2"; empty: does not show
	bool rate_far;			// it is out of the range
	double percent;			// how much faster than the track is
	bool percent_dim;
};

// How far the buttons are from the top. The program knows it for its scripted runs.
float perf_title_buttons(uint32_t layout);

// Returns the control that was clicked.
uint32_t perf_title_show(struct panel *p, struct rect r, const struct perf_title *t);
