#pragma once

#include "title.h"

//
// The top of a deck when EXPORT has two of them: what title.h shows, in two lines and without zoom buttons, and BEAT SYNC
// and MASTER. The Dual Player also has KEY SYNC and the shift of the key.
//

// The numbers of the controls.
enum deck_title_control {
	DECK_TITLE_NOTHING,
	DECK_TITLE_ARTWORK,		// to unload the track
	DECK_TITLE_TIME,		// to switch which of the times is the bright one
	DECK_TITLE_SYNC,
	DECK_TITLE_MASTER,
	DECK_TITLE_KEY_SYNC,
	DECK_TITLE_KEY_LOWER,
	DECK_TITLE_KEY_HIGHER,
	DECK_TITLE_KEY_RESET,		// by a double click
	DECK_TITLE_NAME,		// only for the tip of a long one
	DECK_TITLE_ARTIST,
};

struct deck_title {
	struct title track;		// the key and the tempo as they are played
	bool sync;
	bool master;

	//
	// The Dual Player
	//
	bool dual;
	bool key_sync;
	struct title_text shift;	// such as "+1"
};

// Returns the control that was clicked.
uint32_t deck_title_show(struct panel *p, struct rect r, const struct deck_title *t);
