#pragma once

#include "panel.h"

//
// What two decks in EXPORT share: the crossfader, the zoom buttons and the link of the waveforms, and in the Dual Player
// the button that makes jumps go for both. The program draws the waveforms first.
//

// The numbers of the controls.
enum decks_control {
	DECKS_NOTHING,
	DECKS_FADER,
	DECKS_ZOOM_IN,
	DECKS_ZOOM_RESET,
	DECKS_ZOOM_OUT,
	DECKS_LINK,
	DECKS_BOTH,
};

struct decks {
	bool dual;
	float fader;			// from 0, the upper deck, to 1
	bool linked;
	bool both;			// jumps are for both
	bool tips;
};

// What the user did.
struct decks_use {
	uint32_t clicked;		// enum decks_control, but not DECKS_FADER
	bool moved;			// the crossfader, to this place:
	float fader;
};

// `r` ends where the waveforms do.
struct decks_use decks_show(struct panel *p, struct rect r, const struct decks *d);
