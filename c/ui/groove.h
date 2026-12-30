#pragma once

#include "fx_parts.h"

//
// GROOVE CIRCUIT of PERFORMANCE: under each deck a row with four loops of drums that can play in place of its own, and
// one with what they share. Also DRUM CAPTURE, which takes such a loop from a track. The program opens the lists and the
// menus.
//

#define GROOVE_SLOTS 4
#define GROOVE_HEIGHT 53.0f

// The numbers of the controls.
enum groove_control {
	GROOVE_NOTHING,
	GROOVE_BANK,			// and the second one
	GROOVE_SINGLE = 3,
	GROOVE_MULTI,
	GROOVE_GAIN,
	GROOVE_LOAD,
	GROOVE_SAVE,
	GROOVE_EFFECT,
	GROOVE_EFFECT_LIST,
	GROOVE_SHORTER,
	GROOVE_LONGER,
	GROOVE_SLOT = 16,		// for DRUM CAPTURE; and one more for each slot
	GROOVE_PLAY = 20,		// the same
	GROOVE_EJECT = 24,
	GROOVE_SLOT_GAIN = 28,
	GROOVE_INFO = 32,
};

struct groove_slot {
	bool ready;			// its loop has been read
	bool playing;
	bool waiting;			// for the beat
	float played;			// of the loop, from 0 to 1
	float level;			// in dB
	struct fx_text name;		// NULL: there is no loop
	float bpm;			// 0: it is not known
	uint32_t beats;
	const uint8_t *wave;		// how loud it is from left to right; NULL: not known
	size_t wave_length;
	float gain;			// from 0 to 100, in steps of 1
	struct fx_text shown;		// how the gain is written
};

struct groove {
	struct groove_slot slots[GROOVE_SLOTS];	// of the bank that shows
	bool second_bank;
	bool multi;
	float gain;			// as that of a slot
	float rest;			// how far a knob is turned past a step. For the next time; 0 at first
	struct fx_text effect;		// that ends the drums
	struct fx_text length;
	bool names;
	bool capturing;			// a press on a slot takes a loop for it
	bool catching;			// the part to take is being dragged
	bool loading;			// a track is being dragged
	bool tips;
};

struct groove_use {
	uint32_t clicked;		// GROOVE_PLAY and GROOVE_SLOT: as soon as the button goes down
	uint32_t turned;		// the knob whose value was changed
	uint32_t settled;		// the one that was let go
	bool held;			// GROOVE_EFFECT is
	uint32_t open;			// the slot that shows its buttons, from 1; 0: none
};

// Where a slot is. `r`: of the panel, GROOVE_HEIGHT high at the bottom of a deck.
struct rect groove_slot_place(struct rect r, uint32_t slot);

struct groove_use groove_show(struct panel *p, struct rect r, struct groove *g);

//
// DRUM CAPTURE: a column over the left of the waveforms, 22 wide
//

enum drum_capture_control {
	DRUM_CAPTURE_LENGTH = 1,
	DRUM_CAPTURE_DECK = 8,		// and one more for each
};

struct drum_capture {
	uint32_t decks;
	uint32_t on;			// the deck it is on for, from 1; 0: none
	uint32_t beats;
	bool tips;
};

// Returns the button that was clicked, if there is.
uint32_t drum_capture_show(struct panel *p, struct rect r, const struct drum_capture *d);
