#pragma once

#include "fx_parts.h"

//
// The Automix playlist beside the list of tracks in PERFORMANCE: its top with the buttons and the names of the columns.
// Its rows are those of table.h.
//

// The numbers of its controls.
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

// Where the rows go, in all of the pane.
struct rect automix_place(struct rect r);

// Returns the control that was clicked.
uint32_t automix_show(struct panel *p, struct rect r, const struct automix *m);
