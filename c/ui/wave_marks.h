#pragma once

#include "fx_parts.h"

//
// What is over the enlarged waveform of a deck in PERFORMANCE while the slicer, ACT. CENSOR, Automix or a capture is at
// work. Times are in seconds.
//

#define WAVE_SLICES 8

struct wave_span {
	double from;
	double to;			// not after `from`: there is none
};

struct wave_marks {
	//
	// The waveform
	//
	bool down;			// the time runs down, otherwise to the right
	double position;		// what is in its middle
	double scale;			// points per second

	//
	// The slicer
	//
	const double *slices;		// where they begin, and the end of the last one; NULL: it is off
	uint32_t slice;			// the one that sounds, from 1; 0: none
	bool again;			// it is held
	double behind;			// where the track would be without that; below 0: not shown

	//
	// ACT. CENSOR
	//
	const struct wave_span *censored;
	size_t censored_count;
	bool censors;
	double censor_from;		// of one that has no end yet; below 0: there is none

	//
	// Automix
	//
	struct wave_span fade_in;
	struct wave_span fade_out;

	//
	// What can be dragged to the sampler, and to GROOVE CIRCUIT
	//
	bool cuts;
	struct wave_span cut;
	struct wave_span drums;
};

enum wave_marks_use {
	WAVE_MARKS_NOTHING,
	WAVE_MARKS_NO_CUT,		// a click, but there is nothing to drag
	WAVE_MARKS_CUT,			// dragging it begins
	WAVE_MARKS_DRUMS,		// the same
};

uint32_t wave_marks_show(struct panel *p, struct rect r, const struct wave_marks *m);

// What is at the mouse while a part is dragged. For GROOVE CIRCUIT it has no text.
struct rect wave_drag_place(struct point mouse, bool drums);
void wave_drag_show(struct panel *p, struct point mouse, bool drums, struct fx_text s);
