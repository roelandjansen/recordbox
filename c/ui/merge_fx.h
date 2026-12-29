#pragma once

#include "fx_parts.h"

//
// MERGE FX of PERFORMANCE: an effect that builds up and ends a track, for one deck of each side. The program opens the
// lists and the settings.
//

// The numbers of the controls of the left one; those of the right one are MERGE_FX_NEXT higher.
enum merge_fx_control {
	MERGE_FX_NOTHING,
	MERGE_FX_DECK,			// and the other deck
	MERGE_FX_SWITCH = 3,
	MERGE_FX_LIST,
	MERGE_FX_KNOB,
	MERGE_FX_NEXT = 16,
	MERGE_FX_VOLUME = 40,
	MERGE_FX_SETTINGS,
};

struct merge_fx_unit {
	bool on;
	bool upper;			// it is for deck 3 or 4
	uint32_t selected;		// from 0 to 3
	float value;			// of the knob, from 0 to 1
};

struct merge_fx {
	struct merge_fx_unit units[2];
	bool four_decks;
	float volume;			// of the samples, from -12 to 12 dB
	bool tips;
};

struct merge_fx_use {
	uint32_t clicked;
	uint32_t turned;		// the knob whose value was changed
};

struct merge_fx_use merge_fx_show(struct panel *p, struct rect r, struct merge_fx *f);
