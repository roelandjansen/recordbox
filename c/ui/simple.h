#pragma once

#include "panel.h"
#include "title.h"

//
// The simple player of EXPORT, one line over the list: PLAY, the artwork, the title, the artist, the times, the key and
// the tempo. The program draws the waveform and the sheet with the rating, the colour and the comment over it.
//

// The numbers of the controls.
enum simple_control {
	SIMPLE_NOTHING,
	SIMPLE_PLAY,
	SIMPLE_ARTWORK,			// to unload the track
	SIMPLE_TIME,			// to switch which of the times is the bright one
	SIMPLE_NAME,			// only for the tip of a long one
	SIMPLE_ARTIST,
};

struct simple {
	struct title track;
	bool playing;
};

// Returns the control that was clicked.
uint32_t simple_show(struct panel *p, struct rect r, const struct simple *s);
