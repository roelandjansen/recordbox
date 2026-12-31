#pragma once

#include "edit_panel.h"
#include "overview.h"

//
// The two waveforms of EDIT mode: what is made of the track, all of it in small and a part of it enlarged. The waveforms
// themselves are drawn by the program, over the back and under the rest. All places are in beats from the begin.
//

struct edit_range {
	double from;
	double to;
};

enum edit_choice {
	EDIT_NO_CHOICE,
	EDIT_POINT,			// only `from`
	EDIT_RANGE,
};

struct edit_chosen {
	uint32_t kind;			// enum edit_choice
	struct edit_range at;
};

//
// All of it
//

struct edit_whole {
	double length;
	double play;
	struct edit_range shows;	// in the enlarged one; none if `to` is not after `from`
	struct edit_chosen chosen;
};

void edit_whole_back_show(struct panel *p, struct rect r, const struct edit_whole *w);

// One control: 1.
void edit_whole_show(struct panel *p, struct rect r, const struct edit_whole *w);

//
// A part of it
//

enum edit_wave_control {
	EDIT_WAVE_RULER = 1,		// is dragged
	EDIT_WAVE,			// what the mouse does with it is for the program
};

struct edit_wave {
	double length;
	double play;
	double from;			// at the left edge
	double scale;			// points for a beat
	int32_t bar;			// beats before the first bar
	double bpm;
	struct edit_chosen chosen;

	const struct edit_range *silent;
	size_t silent_count;
	const struct overview_cue *cues;
	size_t cue_count;

	bool drops;			// what is dragged would be put at `drop`
	double drop;
};

// Returns where the waveform is: under the numbers of the bars.
struct rect edit_wave_back_show(struct panel *p, struct rect r, const struct edit_wave *w);
void edit_wave_show(struct panel *p, struct rect r, const struct edit_wave *w);

//
// The zoom, over the left bottom of the enlarged one
//

enum edit_zoom_control {
	EDIT_ZOOM_CLOSER = 1,
	EDIT_ZOOM_RESET,
	EDIT_ZOOM_FARTHER,
	EDIT_ZOOM_FOLD,
};

struct edit_zoom {
	struct edit_look look;
	bool open;
	bool closer;			// it goes further
	bool farther;
};

void edit_zoom_show(struct panel *p, struct rect r, const struct edit_zoom *z);
