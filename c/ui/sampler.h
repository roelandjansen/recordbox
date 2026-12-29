#pragma once

#include "player_parts.h"

//
// The sampler of PERFORMANCE: 16 slots, eight on each side, with the sampler's own controls in between and below. The
// line at the right below them is in sequencer.h. The program shows the menus and what is dragged.
//

#define SAMPLER_PADS 16

// The numbers of the controls of all slots. Those of slot n are the first one of each kind, and n.
enum sampler_slot_control {
	SAMPLER_NOTHING,
	SAMPLER_EMPTY = 16,		// a slot without a sample
	SAMPLER_WAVE = 32,		// is dragged to another slot
	SAMPLER_PLAY = 48,
	SAMPLER_MUTE = 64,
	SAMPLER_ERASE = 80,
	SAMPLER_EJECT = 96,
	SAMPLER_EDIT = 112,
	SAMPLER_NAME = 128,		// only when it is too long
};

struct sampler_slot {
	const char *name;		// NULL: it is empty
	size_t name_length;
	const uint8_t *wave;		// its loudness from left to right; NULL: it was not read yet
	size_t wave_length;
	bool loading;
	bool playing;
	float position;			// from 0 to 1
	float level;			// of the meter, from 0 to 1
	struct color color;
	bool muted;
	bool editing;
};

// What the buttons of the sequencer make of the slots.
enum sampler_mode {
	SAMPLER_PLAIN,
	SAMPLER_MUTES,			// all show whether they are muted
	SAMPLER_ERASES,			// all have a button that takes them out of the pattern
};

struct sampler_slots {
	const struct sampler_slot *slots;	// SAMPLER_PADS of them
	uint32_t count;			// that are in use
	uint32_t mode;			// of enum sampler_mode
	bool recording;			// so that none is dragged
	bool tips;
};

// Where slot n is. In a narrow window they are less wide.
struct rect sampler_slot_place(struct rect r, uint32_t n);

// `r`: all of the sampler. Returns the button that was used: SAMPLER_PLAY once it is pressed, the others after a click.
uint32_t sampler_slots_show(struct panel *p, struct rect r, const struct sampler_slots *s);

//
// Its controls
//

enum sampler_control {
	SAMPLER_GAIN = 1,
	SAMPLER_CUE,
	SAMPLER_VOLUME,
	SAMPLER_BPM,			// the program changes it when it is dragged or clicked twice, or by the mouse wheel
	SAMPLER_FASTER,			// these two go on while they are held
	SAMPLER_SLOWER,
	SAMPLER_BANK,			// and the three after it
	SAMPLER_QUANTIZE = 16,
	SAMPLER_SYNC,
	SAMPLER_MASTER,
	SAMPLER_OUTPUT,
};

struct sampler {
	float gain;			// from 0 to 1
	float volume;			// the same
	bool cue;
	bool headphones;		// there are some
	bool to_headphones;		// it is heard there and not in the master
	float bpm;
	bool follows;			// the BPM is that of the master deck
	bool typing;			// the program shows a field in place of the BPM
	uint32_t bank;			// from 0 to 3
	bool quantize;
	bool sync;
	bool master;
	bool tips;
};

struct sampler_use {
	uint32_t clicked;		// or pressed, if it is SAMPLER_FASTER, SAMPLER_SLOWER or a bank
	bool changed;			// `gain` or `volume` was
};

struct sampler_use sampler_show(struct panel *p, struct rect r, struct sampler *s);

//
// The panel beside a slot, for its sample
//

enum sampler_edit_control {
	SAMPLER_EDIT_BACK = 1,
	SAMPLER_EDIT_ONCE,
	SAMPLER_EDIT_LOOP,
	SAMPLER_EDIT_GATE,
	SAMPLER_EDIT_TEMPO,		// it keeps its pitch
	SAMPLER_EDIT_SYNC,
	SAMPLER_EDIT_GAIN,
	SAMPLER_EDIT_EARLIER,
	SAMPLER_EDIT_LATER,
	SAMPLER_EDIT_HALF,
	SAMPLER_EDIT_DOUBLE,
};

struct sampler_edit {
	bool looped;
	bool gate;
	bool tempo;
	bool sync;
	float gain;			// from 0 to 1
	float bpm;			// 0: not known
	bool tips;
};

// SAMPLER_EDIT_GAIN: `gain` was changed.
uint32_t sampler_edit_show(struct panel *p, struct rect r, struct sampler_edit *s);
