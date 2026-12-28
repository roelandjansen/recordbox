#pragma once

#include "panel.h"

//
// The top of the player in EXPORT: the artwork, the title, the artist, the times, the key and the tempo; and the zoom
// buttons, which are over the left of the enlarged waveform. The rest is for the waveforms, which the program draws first.
//

// The numbers of the controls.
enum title_control {
	TITLE_NOTHING,
	TITLE_ZOOM_IN,
	TITLE_ZOOM_RESET,
	TITLE_ZOOM_OUT,
	TITLE_TIME,			// to switch which of the times is the bright one
	TITLE_ARTWORK,			// to unload the track
	TITLE_NAME,			// only for the tip of a long one
	TITLE_ARTIST,
};

struct title_text {
	const char *s;
	size_t length;
};

struct title {
	bool loaded;			// there is a track; without one the texts do not show
	struct title_text name;
	struct title_text artist;
	struct title_text key;
	double bpm;			// 0: not known

	//
	// Times, in seconds
	//
	double elapsed;
	double remaining;
	bool remaining_first;		// that is the bright one

	//
	// The picture
	//
	uint32_t artwork;		// 0: none
	struct point artwork_size;
	struct color artwork_tint;

	bool tips;
};

// Returns the control that was clicked.
uint32_t title_show(struct panel *p, struct rect r, const struct title *t);
