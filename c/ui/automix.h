#pragma once

#include "fx_parts.h"

//
// The Automix playlist beside the list of tracks in PERFORMANCE: its top with the buttons and the names of the columns, and
// its rows, which the program scrolls.
//

// The numbers of the controls of its top.
enum automix_control {
	AUTOMIX_NOTHING,
	AUTOMIX_START,			// or stop
	AUTOMIX_CLEAR,
	AUTOMIX_SAVE,
	AUTOMIX_SETTINGS,
};

struct automix {
	uint32_t count;			// of its tracks
	bool running;
	bool tips;
};

struct automix_row {
	uint32_t number;		// from 1; also that of its control
	uint32_t deck;			// the one that has it, from 1; 0: none
	bool plays;			// there
	bool selected;
	bool missing;			// its file
	struct fx_text title;
	struct fx_text artist;
	struct fx_text bpm;
	struct fx_text time;
	struct fx_text key;
};

struct automix_rows {
	const struct automix_row *rows;	// those that show
	uint32_t count;
	float height;			// of each
	enum panel_font font;
	float size;
};

// Where the rows go, in all of the pane.
struct rect automix_place(struct rect r);

// Returns the control that was clicked.
uint32_t automix_show(struct panel *p, struct rect r, const struct automix *m);

// From the top of r.
void automix_rows_show(struct panel *p, struct rect r, const struct automix_rows *m);
