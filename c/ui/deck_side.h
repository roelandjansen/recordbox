#pragma once

#include "panel.h"

//
// What each of two decks has at the left of its waveforms in EXPORT: CUE and PLAY. In the Dual Player there are also
// jumps by some beats, A-GAIN and the three switches for the highs, the mids and the lows. What both decks share there is
// in decks.h. The program opens the list of DECK_SIDE_LENGTH, and turns the knob.
//

#define DECK_SIDE_BANDS 3

// The numbers of the controls.
enum deck_side_control {
	DECK_SIDE_NOTHING,
	DECK_SIDE_CUE,
	DECK_SIDE_PLAY,
	DECK_SIDE_BACK,			// the Dual Player has what follows
	DECK_SIDE_FORWARD,
	DECK_SIDE_LENGTH,
	DECK_SIDE_GAIN,
	DECK_SIDE_HIGH,
	DECK_SIDE_MID,
	DECK_SIDE_LOW,
};

struct deck_side {
	bool lower;			// the second deck, whose places are other ones
	bool dual;
	bool loaded;			// there is a track
	bool playing;
	bool cue_lit;
	const char *jump;		// how far the jumps are
	size_t jump_length;
	double gain;			// in dB
	float gain_angle;		// of the knob, in degrees from straight up
	bool off[DECK_SIDE_BANDS];	// the highs, the mids and the lows
	bool tips;
};

// What the user did.
struct deck_side_use {
	uint32_t clicked;		// enum deck_side_control, but not DECK_SIDE_CUE
	bool cue_pressed;		// just now
	bool cue_held;			// it still is
};

// `r` is that of both decks.
struct deck_side_use deck_side_show(struct panel *p, struct rect r, const struct deck_side *d);
