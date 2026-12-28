#pragma once

#include "panel.h"

//
// The column at the left of the player in EXPORT, 80 wide: the track before and after this one, jumps by some beats,
// CUE and PLAY. The program opens the list of TRANSPORT_LENGTH.
//

// The numbers of the controls.
enum transport_control {
	TRANSPORT_NOTHING,
	TRANSPORT_PREVIOUS,
	TRANSPORT_NEXT,
	TRANSPORT_BACK,
	TRANSPORT_FORWARD,
	TRANSPORT_LENGTH,
	TRANSPORT_CUE,
	TRANSPORT_PLAY,
};

struct transport {
	bool loaded;			// there is a track
	bool playing;
	bool cue_lit;
	const char *jump;		// how far the jumps are
	size_t jump_length;
	bool tips;
};

// What the user did.
struct transport_use {
	uint32_t clicked;		// enum transport_control, but not TRANSPORT_CUE
	bool cue_pressed;		// just now
	bool cue_held;			// it still is
};

struct transport_use transport_show(struct panel *p, struct rect r, const struct transport *t);
