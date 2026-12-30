#pragma once

#include "fx_parts.h"

//
// The beat effects of PERFORMANCE: FX1 and FX2, each with up to three effects or one with more controls, an effect that is
// on while its button is held, and the tempo. The program opens the lists.
//

#define BEAT_FX_UNITS 2
#define BEAT_FX_SLOTS 4			// the last one is that of the mode with one effect

// The numbers of the controls of a unit; those of the second one are BEAT_FX_NEXT higher. After both are those of the
// button and the tempo that they share.
enum beat_fx_control {
	BEAT_FX_NOTHING,
	BEAT_FX_ASSIGN,			// and the five after it: decks 1 and 2, the sampler, decks 3 and 4, the master
	BEAT_FX_MULTI = 7,
	BEAT_FX_SINGLE,
	BEAT_FX_NAME = 10,		// for each slot 5 further on, as the four after it
	BEAT_FX_LIST,
	BEAT_FX_LEVEL,
	BEAT_FX_LESS,
	BEAT_FX_MORE,
	BEAT_FX_KNOB = 32,		// and one more
	BEAT_FX_BUTTON = 34,		// and one more
	BEAT_FX_KEEP = 36,
	BEAT_FX_RELEASE = 40,		// is held
	BEAT_FX_RELEASE_LIST,
	BEAT_FX_RELEASE_LESS,
	BEAT_FX_RELEASE_MORE,
	BEAT_FX_AUTO,
	BEAT_FX_TAP,			// as it is pressed
	BEAT_FX_NEXT = 64,
};

struct beat_fx_slot {
	struct fx_text name;
	struct fx_text value;		// its beats or percents
	bool on;
	bool less;			// there is a lower value
	bool more;
	bool beats;			// what the value is
	bool percent;
	float level;			// from 0 to 1
};

// Of the effect alone.
struct beat_fx_knob {
	struct fx_text name;		// without one there is no knob
	struct fx_text shown;		// its value, while the mouse is on it
	float value;			// from 0 to 1
	bool middle;			// it rests there
	struct fx_text button;		// beside it; without a name there is none
	bool on;			// that
};

struct beat_fx_release {
	struct fx_text name;
	struct fx_text value;
	bool held;			// also by a key or a controller
	bool less;
	bool more;
	bool automatic;			// the tempo
	float bpm;			// the one that was tapped
};

struct beat_fx_unit {
	uint32_t assigned;		// a bit for each of the six
	bool single;
	struct beat_fx_slot slots[BEAT_FX_SLOTS];
	struct beat_fx_knob knobs[2];
	bool kept;			// the knobs and buttons are as they were kept
	struct beat_fx_release release;
};

struct beat_fx {
	struct beat_fx_unit units[BEAT_FX_UNITS];
	bool shared;			// both have one button and tempo for releasing, and each its own tempo
	struct beat_fx_release release;	// that
	bool four_decks;
	bool tips;
};

struct beat_fx_use {
	uint32_t clicked;
	uint32_t turned;		// the knob whose value was changed
};

// If r is higher than 49 it has more room, and what the knobs are for is above them.
struct beat_fx_use beat_fx_show(struct panel *p, struct rect r, struct beat_fx *f);
