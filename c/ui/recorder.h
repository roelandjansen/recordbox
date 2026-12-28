#pragma once

#include "panel.h"

//
// The strip with which one records: what is recorded, its level, the button and the time. In EXPORT it is a row of its
// own, in PERFORMANCE it is at the right of the row under the decks. The program opens the list of RECORDER_SOURCE.
//

// Of its indicator.
#define RECORDER_SEGMENTS 88u

// The numbers of the controls.
enum recorder_control {
	RECORDER_NOTHING,
	RECORDER_SOURCE,
	RECORDER_LEVEL,
	RECORDER_INDICATOR,
	RECORDER_BUTTON,
	RECORDER_TIME,
};

struct recorder {
	bool wide;			// that of EXPORT
	bool lit;			// the button: it records, or blinks while it waits for sound
	bool tips;
	float level;			// of the knob, from -1 to 1

	//
	// The indicator, left and right: how many segments are lit, and which one stays after a peak (from 1, 0 is none)
	//
	uint32_t shown[2];
	uint32_t held[2];

	//
	// In seconds
	//
	uint64_t recorded;
	uint64_t left;
};

// What the user did.
struct recorder_use {
	float level;			// the new one, or the same
	bool level_set;			// the knob was let go: now it can be saved
	bool pressed;			// the button
};

struct recorder_use recorder_show(struct panel *p, struct rect r, const struct recorder *rec);

struct color recorder_segment(uint32_t n);
