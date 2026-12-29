#pragma once

#include "panel.h"

//
// The panel at the right of a player in EXPORT, with the tabs MEMORY, HOT CUE and INFO. What INFO shows is in info.h. The
// menus of the cues and the field for a comment are not here: the program draws them over it.
//

#define CUES_MEMORY 10
#define CUES_HOT 8

enum cues_tab {
	CUES_TAB_MEMORY,
	CUES_TAB_HOT,
	CUES_TAB_INFO,
	CUES_TAB_COUNT
};

// The numbers of the controls.
enum cues_control {
	CUES_NOTHING,
	CUES_OPEN,			// a tab, and one more for each
	CUES_ROW = 16,			// a cue, and one more for each
	CUES_DELETE = 32,		// the same
	CUES_ACTIVE = 48,		// the same: whether a loop starts by itself
};

struct cue {
	bool set;
	bool loop;
	bool active;			// that starts by itself
	struct color color;
	double start;			// in seconds
	const char *comment;
	size_t comment_length;
};

struct cues {
	enum cues_tab tab;
	bool low;			// the panel of one of two players, which is less high
	uint32_t writing;		// the row whose comment is in a field now, from 1; 0: none
	struct cue cues[CUES_MEMORY];
	bool tips;
};

// Returns the control that was clicked. The cues can also be clicked twice, and with the right button.
uint32_t cues_show(struct panel *p, struct rect r, const struct cues *c);

// Where the rows are.
struct rect cues_list(struct rect r, bool low);

// Where the field is for the comment of a row, from 0.
struct rect cues_field(struct rect r, enum cues_tab tab, bool low, uint32_t row);
