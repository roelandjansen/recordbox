#pragma once

#include "panel.h"

//
// The whole track in small, for the players: its waveform with loops, cues, phrases and vocals, and where the deck is.
// A click or a drag goes to that place.
//

// For a waveform that has no picture yet: one column of it, 1 wide.
struct overview_column {
	float heights[3];		// from the bottom; each is drawn over the one before it
	struct color colors[3];
};

struct overview_phrase {
	double start;
	double end;
	struct color color;
	const char *name;
	size_t name_length;
};

struct overview_cue {
	double start;
	double end;			// of a loop; otherwise not after `start`
	char letter;			// of a hot cue; 0: a memory cue
	struct color color;
};

// All times are in seconds.
struct overview {
	//
	// The track
	//
	bool loaded;
	bool waiting;			// its waveform is still being made
	double length;
	double at;
	double cue;			// the place that CUE goes to

	//
	// Its waveform: a picture, or else columns
	//
	uint32_t picture;
	const struct overview_column *columns;
	size_t column_count;

	//
	// Which parts of the track are separated so far, while that goes on: from x to y, 0 to 1
	//
	const struct point *separated;
	size_t separated_count;

	//
	// How strong the vocals are, 0 to 4, each for `vocal_step` seconds
	//
	const uint8_t *vocals;
	size_t vocal_count;
	double vocal_step;

	//
	// What is marked in it
	//
	const struct overview_phrase *phrases;
	size_t phrase_count;
	const struct overview_cue *cues;
	size_t cue_count;
};

// Where the rows of a deck in PERFORMANCE are, in its box.
struct overview_rows {
	float base;			// the bottom of the waveform, from the top of the box
	float height;			// of the waveform
	float phrases;			// height of their row; their names are there if it is high enough
};

// Of a player in EXPORT, 33 high. Returns where the user goes, from 0 to 1, or -1.
float overview_show(struct panel *p, struct rect r, const struct overview *o);

// Of a deck in PERFORMANCE.
float overview_deck_show(struct panel *p, struct rect r, const struct overview_rows *rows, const struct overview *o);
