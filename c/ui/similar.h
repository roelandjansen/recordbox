#pragma once

#include "fx_parts.h"

//
// The window beside the list of tracks with those that go with one track: Related Tracks and Track Suggestion.
//

// The numbers of its controls.
enum similar_control {
	SIMILAR_NOTHING,
	SIMILAR_LIST,			// opens the choice of the list
	SIMILAR_CRITERIA,		// only of Related Tracks
	SIMILAR_SOURCE,			// the first one of enum similar_source
	SIMILAR_TARGET = SIMILAR_SOURCE + 4,
	SIMILAR_SHOWS,
};

// Whose tracks.
enum similar_source {
	SIMILAR_FROM_LIST,
	SIMILAR_FROM_MASTER,
	SIMILAR_FROM_A,
	SIMILAR_FROM_B,
	SIMILAR_SOURCES
};

struct similar {
	bool suggestion;		// otherwise related tracks
	bool criteria_open;
	bool two;			// there is a player B
	bool tips;
	enum similar_source source;
	struct fx_text name;		// of the list
	struct fx_text what;		// its tip
	struct fx_text track;		// what is written after the note: the source
	struct fx_text target;		// where they are looked for
	struct fx_text shows;		// what the rows have at their right
};

struct similar_row {
	uint32_t number;		// from 1; also that of its control
	bool selected;
	bool missing;			// its file
	uint32_t picture;		// its artwork; 0: none
	struct color tint;
	struct fx_text title;
	struct fx_text artist;
	struct fx_text value;		// at its right
	struct fx_text key;		// then the value is its tempo
	bool rated;			// it shows stars there
	uint32_t stars;
};

// Where the rows go, in all of the window.
struct rect similar_place(struct rect r);
float similar_row_height(void);

// Returns the control that was clicked.
uint32_t similar_show(struct panel *p, struct rect r, const struct similar *s);

// Those that show, from the top of r.
void similar_rows_show(struct panel *p, struct rect r, const struct similar_row *rows, uint32_t count);
