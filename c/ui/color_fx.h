#pragma once

#include "fx_parts.h"

//
// The colour effects of PERFORMANCE: a knob for each channel, and one effect for all of them or one for each. The program
// opens the lists.
//

#define COLOR_FX_CHANNELS 6

enum color_fx_control {
	COLOR_FX_NOTHING,
	COLOR_FX_MULTI,
	COLOR_FX_SINGLE,
	COLOR_FX_DEFAULT,
	COLOR_FX_USER,
	COLOR_FX_EFFECT,		// opens the list of effects
	COLOR_FX_PARAM,
	COLOR_FX_KNOB = 16,		// for each channel, as those after it
	COLOR_FX_NAME = 32,
	COLOR_FX_LIST = 48,
};

struct color_fx_channel {
	bool there;
	float value;			// from 0 to 1; 0.5: off
	bool on;			// its own effect
	struct fx_text name;		// of that
};

struct color_fx {
	bool multi;			// each channel has its own effect
	bool user;			// the effect is chosen here, and not that of the mixer
	struct fx_text name;		// of the effect for all
	float param;			// from 0 to 1
	struct color_fx_channel channels[COLOR_FX_CHANNELS];	// the sampler, deck 3, 1, 2, 4, and the master
	bool tips;
};

struct color_fx_use {
	uint32_t clicked;
	uint32_t turned;		// the knob whose value was changed
};

// 24 high, or more with larger knobs.
struct color_fx_use color_fx_show(struct panel *p, struct rect r, struct color_fx *f);
