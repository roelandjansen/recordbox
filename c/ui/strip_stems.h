#pragma once

#include "panel.h"

//
// What STEMS shows in the strip below the waveform, see strip.h: the parts of the track that sound, and what goes on with
// them. The program opens the list of STRIP_STEMS_EXPORT.
//

enum strip_stem {
	STRIP_VOCAL,
	STRIP_INST,
	STRIP_BASS,
	STRIP_DRUMS,
	STRIP_STEM_COUNT
};

// The numbers of the controls. They are not those of enum strip_control, as both are in one strip.
enum strip_stems_control {
	STRIP_STEMS_PART = 96,		// and one more for each, enum strip_stem
	STRIP_STEMS_ABOUT = STRIP_STEMS_PART + STRIP_STEM_COUNT,
	STRIP_STEMS_STOP,
	STRIP_STEMS_SEPARATE,
	STRIP_STEMS_EXPORT,
	STRIP_STEMS_BACK,
};

struct strip_stems {
	bool loaded;			// there is a track
	bool solo;			// a click on a part is for it alone
	bool no_bass;			// that is with the instruments
	bool lit[STRIP_STEM_COUNT];	// they sound
	bool busy;			// it can be stopped
	bool separated;
	bool error;			// something went wrong

	const char *status;		// what goes on
	size_t status_length;
	const char *about;		// of what does the work, for the tip; NULL: nothing
	size_t about_length;
	bool tips;
};

// Returns the control that was clicked.
uint32_t strip_stems_show(struct panel *p, struct rect r, const struct strip_stems *s);
