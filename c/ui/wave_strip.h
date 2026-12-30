#pragma once

#include "fx_parts.h"

//
// What is over the enlarged waveforms of PERFORMANCE: a strip with buttons at their left, or at the top where the time
// runs down, and the numbers and beats of the decks.
//

// The numbers of the controls.
enum wave_strip_control {
	WAVE_NOTHING,
	WAVE_PREVIOUS,			// of the three pages
	WAVE_NEXT,
	WAVE_FOLD,			// open or close it
	WAVE_ZOOM_IN,
	WAVE_ZOOM_BACK,
	WAVE_ZOOM_OUT,
	WAVE_MATCH,
	WAVE_CUT,			// a part of a waveform can be dragged to the sampler
	WAVE_DRUMS,			// does nothing
};

struct wave_strip {
	bool across;			// it is at the top
	bool open;
	uint32_t page;			// 0: zoom, 1: match and cut, 2: DRUM CAPTURE
	bool pair;			// there are two decks: their tracks can be a match
	bool match;
	bool cut;
	bool drums;			// the last page is empty, for drum_capture_show
	bool tips;
};

// `area`: of all the waveforms.
struct rect wave_strip_place(struct rect area, bool across, bool open);

// Returns the control that was clicked.
uint32_t wave_strip_show(struct panel *p, struct rect area, const struct wave_strip *s);

//
// The decks
//

struct wave_letter {
	float x;			// its middle
	char letter;
	struct color color;		// behind it
};

// Over a waveform whose time runs to the right: its hot cues and, at the playhead in the middle, its beats.
void wave_lane_show(struct panel *p, struct rect r, const struct wave_letter *letters, size_t count, struct fx_text beats);

struct wave_deck {
	uint32_t number;		// from 1
	bool loaded;
	struct fx_text beats;		// only for wave_columns_show
};

// Four waveforms above each other, which begin and end 12 further inside: their numbers are at both sides.
void wave_numbers_show(struct panel *p, struct rect area, const struct wave_deck decks[4]);

// Two or four side by side: their beats below them, and with four the numbers of the outer ones above.
void wave_columns_show(struct panel *p, struct rect area, const struct wave_deck *decks, uint32_t count);
