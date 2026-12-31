#pragma once

#include "fx_parts.h"
#include "overview.h"

//
// What belongs to the enlarged waveform of a player: beats, loops, cues, phrases, vocals and the line where it plays. The
// waveform itself is drawn by the program, over the back and under the rest. Times are in seconds.
//

enum wave_form {
	WAVE_WHOLE,			// both halves, with marks of the beats at the top and the bottom
	WAVE_GRID,			// the same with lines to set the beat grid by
	WAVE_UP,			// the upper half, for the upper one of two decks that touch
	WAVE_DOWN,			// the lower half, for the lower one: all of it upside down
	WAVE_UPRIGHT,			// the time runs down; at the left is what is at the top of WAVE_WHOLE
};

enum wave_state {
	WAVE_EMPTY,			// there is no track
	WAVE_LOADS,			// it has no waveform yet
	WAVE_ANALYZES,
	WAVE_COMES,			// one of only some parts, soon: nothing is told
	WAVE_READY,
};

enum wave_edge {
	WAVE_NO_EDGE,
	WAVE_LOOP_IN,
	WAVE_LOOP_OUT,
};

struct wave_beat {
	double time;
	bool bar;			// the first one of a bar
};

struct wave_view {
	uint32_t form;			// enum wave_form
	uint32_t state;			// enum wave_state

	//
	// Times
	//
	float middle;			// where it plays, across the window, or down if upright
	double position;		// what plays there
	double scale;			// points per second
	double length;
	bool steps;			// as it stands still, beats are at whole milliseconds and points after `zero`
	double zero;			// where the time 0 is

	const struct wave_beat *beats;	// those that show
	size_t beat_count;
	struct fx_text count;		// of bars and beats, beside that line

	//
	// The loop that is on, if its end is after its begin, and which end of it is being moved
	//
	double loop_in;
	double loop_out;
	uint32_t edge;			// enum wave_edge

	//
	// Cues
	//
	double cue;			// the place that CUE goes to
	const struct overview_cue *cues;
	size_t cue_count;

	const struct overview_phrase *phrases;
	size_t phrase_count;
	bool names;			// of all phrases, otherwise only of the one at the mouse

	//
	// How strong the vocals are, from 0 to 4
	//
	const uint8_t *vocals;
	size_t vocal_count;
	double vocal_step;		// seconds
};

// The only control. What the mouse does with it is for the program.
#define WAVE_CONTROL 1u

// `r`: from the marks of the beats at one side to those at the other; upright, all of its lane.
void wave_view_back_show(struct panel *p, struct rect r, const struct wave_view *v);
void wave_view_show(struct panel *p, struct rect r, const struct wave_view *v);

// The number of the cue whose mark is at this place, or UINT32_MAX.
uint32_t wave_view_cue_at(struct rect r, const struct wave_view *v, struct point at);
