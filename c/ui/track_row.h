#pragma once

#include "fx_parts.h"

//
// A row of the list of tracks, and of the lists of duplicates. Its columns are chosen by the user, so it is told what each
// of them shows.
//

enum track_cell_kind {
	TRACK_NOTHING,			// the program draws in it
	TRACK_TEXT,
	TRACK_NUMBER,			// a text at its right
	TRACK_ORDER,			// the place in the playlist
	TRACK_FITS,			// a key that goes with that of the deck: black on green
	TRACK_STATUS,
	TRACK_ARTWORK,
	TRACK_STARS,
	TRACK_COLOR,
};

struct track_cell {
	enum track_cell_kind kind;
	float width;
	struct fx_text text;
	struct fx_text tip;
};

// The signs in its status show only one of these.
enum track_state {
	TRACK_AT_REST,
	TRACK_UNSUPPORTED,		// the format of its file
	TRACK_MISSING,			// its file
	TRACK_LOADED,
	TRACK_LOADED_DECK,		// the same, with the number of the deck
	TRACK_ANALYZING,
	TRACK_TAGGED,			// it is in the Tag List
	TRACK_CUED,			// it has hot cues or memory cues
};

enum track_analysis {
	TRACK_NOT_KNOWN,		// nothing shows of it
	TRACK_NOT_ANALYZED,
	TRACK_ANALYZED,
	TRACK_LOCKED,
};

enum track_sampler {
	TRACK_NO_SAMPLE,
	TRACK_ONCE,
	TRACK_LOOP,
};

struct track_status {
	enum track_state state;
	enum track_analysis analysis;
	uint32_t deck;			// from 1
	float progress;			// while it is analyzed: from 0 to 1,
	float turn;			// and the angle of the ring

	//
	// The attributes
	//
	bool edited;			// it was made in EDIT mode,
	bool stem;			// or is a stem of another track
	enum track_sampler sampler;
};

struct track_row {
	const struct track_cell *cells;
	uint32_t count;
	struct track_status status;

	//
	// All of it
	//
	struct color ground;
	bool odd;			// every other one is lighter
	bool edge;			// it is loaded, and shows that
	bool lines;			// between the columns
	bool missing;			// its file
	enum panel_font font;
	float size;
	bool tips;

	//
	// Artwork
	//
	uint32_t picture;		// PANEL_COLORS: not there yet
	struct color tint;
	bool no_artwork;		// the track has none
	bool whole;			// all of it shows, otherwise its upper part
	bool button;			// one to listen to the track shows with the mouse there,
	bool plays;			// and it plays

	uint32_t stars;
	struct color color;		// COLOR_NONE: it has none
};

void track_row_show(struct panel *p, struct rect r, const struct track_row *t);

//
// What is at a place of a cell
//

// How many stars a click there gives.
uint32_t track_stars_at(struct rect cell, float x);

// Whether that is the button to listen.
bool track_button_at(struct rect cell, struct point at);
