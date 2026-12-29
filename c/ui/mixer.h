#pragma once

#include "panel.h"

//
// The mixer of PERFORMANCE: for each deck the knobs TRIM, HIGH, MID and LOW, CUE for the headphones, a fader and a meter.
// STEM makes three of the knobs those of the vocals, the instruments and the drums. A click on TRIM makes it A-GAIN, the
// loudness that belongs to the track. The program shows the values of knobs and faders beside them while they are used.
//

#define MIXER_DECKS 4
#define MIXER_KNOBS 3

enum mixer_layout {
	MIXER_TWO,			// decks, beside the mixer
	MIXER_TWO_HIGH,			// the waveforms go from top to bottom
	MIXER_FOUR,
	MIXER_FOUR_HIGH,
};

//
// Where things are, from the left top. The program knows it for its scripted runs.
//

// From left to right: the middles, and the left of the meter.
struct mixer_column {
	uint32_t deck;			// from 0
	float knobs;
	float trim;
	float fader;			// and CUE and STEM
	float meter;
};

struct mixer_places {
	struct mixer_column columns[MIXER_DECKS];
	uint32_t count;

	//
	// From top to bottom, the middles
	//
	float number;			// 0: it does not show
	float trim;
	float knobs[MIXER_KNOBS];
	float label;			// from the knob on
	float cue;
	float stem;

	//
	// The ends
	//
	float fader_top;
	float fader_bottom;
	float meter_top;
	float meter_bottom;
};

struct mixer_places mixer_places(uint32_t layout);

// The numbers of the controls: these for the first deck, then MIXER_CONTROLS more for each.
enum mixer_control {
	MIXER_TRIM = 1,
	MIXER_TRIM_NAME,		// makes it A-GAIN and back
	MIXER_GAIN,			// in place of MIXER_TRIM
	MIXER_KNOB,			// from top to bottom
	MIXER_KNOB_NAME = MIXER_KNOB + MIXER_KNOBS,	// to 0, or to the middle
	MIXER_CUE = MIXER_KNOB_NAME + MIXER_KNOBS,
	MIXER_FADER,
	MIXER_STEM,
	MIXER_CONTROLS
};

// Knobs and faders go from 0 to 1.
struct mixer_deck {
	float trim;
	float knobs[MIXER_KNOBS];	// HIGH, MID and LOW, or with `stem` the vocals, the instruments and the drums
	float fader;
	float level;			// in dB
	bool cue;
	bool stem;

	//
	// A-GAIN
	//
	bool gain_shows;
	bool loaded;			// there is a track; without one the knob does nothing
	float gain;

	//
	// What TRIM or A-GAIN says while the mouse is on it
	//
	const char *amount;
	size_t amount_length;

	float fader_at;			// mixer_show tells where the handle is, from the top of the window
};

struct mixer {
	uint32_t layout;		// enum mixer_layout
	struct mixer_deck decks[MIXER_DECKS];
	float gain_rest;		// where A-GAIN does nothing
	bool stems;			// the buttons for STEM show
	bool bass_apart;		// the bass is not one of the instruments
	bool headphones;		// there is an output for them
};

// Changes the values that the user does, and returns whether there were any.
bool mixer_show(struct panel *p, struct rect r, struct mixer *m);
