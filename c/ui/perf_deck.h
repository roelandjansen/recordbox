#pragma once

#include "player_parts.h"

//
// Small parts of a deck in PERFORMANCE: the row of its stems, the pads for STEMS, and the tabs beside the pads.
//

struct perf_stems {
	bool loaded;			// there is a track
	bool solo;			// a click on a part is for it alone
	bool no_bass;			// that is with the instruments
	bool lit[STEM_COUNT];		// they sound
	bool effects[STEM_COUNT];	// they go through the effects
};

// The numbers of the controls, both in the row and of the pads.
enum perf_stems_control {
	PERF_STEMS_NOTHING,
	PERF_STEMS_PART,		// and one more for each, enum stem
	PERF_STEMS_EFFECTS = PERF_STEMS_PART + STEM_COUNT,	// the same; only pads
};

// The row. `right`: this deck is on the right of the mixer. Returns the control that was clicked.
uint32_t perf_stems_show(struct panel *p, struct rect r, bool right, const struct perf_stems *s);

// `column`: the pads are in one, otherwise in two. `low`: as four decks need. Returns the control that was pressed.
uint32_t perf_stems_pads(struct panel *p, struct rect r, bool column, bool low, const struct perf_stems *s);

enum perf_tab {
	PERF_TAB_NOTHING,
	PERF_TAB_PADS,
	PERF_TAB_GRID,
};

// One above the other. `on` is the one that shows. Returns the one that was clicked.
uint32_t perf_tabs_show(struct panel *p, struct rect r, uint32_t on);
