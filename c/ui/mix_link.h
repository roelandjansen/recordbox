#pragma once

#include "fx_parts.h"

//
// MIX POINT LINK of PERFORMANCE, in place of the waveforms: at which point of a track the next one starts. First comes
// mix_link_show, then the program draws the waveforms of the lanes, and then mix_lane_show for each lane.
//

#define MIX_DECKS 4

// The numbers of the controls. Those of a lane are in a panel of its own.
enum mix_link_control {
	MIX_NOTHING,
	MIX_SET_IN,			// what a click on a waveform sets
	MIX_SET_OUT,
	MIX_BACK,			// to the cue before
	MIX_ON,
	MIX_SILENT,
	MIX_EDIT,
	MIX_MOVE,			// a drag on a waveform moves it
	MIX_LINK,
	MIX_OVERVIEW,
	MIX_CLEAR_IN,			// at the bottom
	MIX_CLEAR_OUT,
	MIX_GUIDE,
	MIX_MARK_IN = 16,		// and one more for each deck
	MIX_MARK_OUT = 20,		// the same
};

// Times are in seconds. Below 0: there is no such point.
struct mix_deck {
	bool there;			// it has a track
	bool free;			// it can be chosen
	double duration;
	double position;
	double in;			// where it starts when it is mixed in
	double out;			// where the next one starts
};

struct mix_link {
	struct mix_deck decks[MIX_DECKS];
	uint32_t deck_count;		// 2 or 4
	uint32_t selected;		// from 1; 0: none
	uint32_t in;			// the deck that is mixed in, the same way
	uint32_t out;
	bool sets_out;
	bool can_silence;
	bool silent;			// up to its point the deck does not sound
	bool edits;			// a click sets where that ends
	bool moves;
	bool ready;			// both points are set
	bool linked;
	bool times;
	double view;			// what is at the left of the lanes
	double span;			// how long they are
	struct fx_text guide;
	bool tips;
};

struct mix_link_use {
	uint32_t clicked;
	bool moved;			// `view` was changed, for all lanes
	bool on_times;			// the mouse is where its wheel changes `span`
};

float mix_link_height(uint32_t deck_count, bool times);

// Where the waveform of a deck is. `r`: of all of it.
struct rect mix_lane_place(struct rect r, uint32_t deck, uint32_t deck_count, bool times);

struct mix_link_use mix_link_show(struct panel *p, struct rect r, struct mix_link *m);

//
// What is over the waveform of a deck
//

struct mix_beat {
	double at;
	bool bar;			// one begins there
};

struct mix_cue {
	double at;
	struct color color;
};

struct mix_lane {
	double view;
	double scale;			// points per second
	const struct mix_beat *beats;
	size_t beat_count;
	const struct mix_cue *cues;
	size_t cue_count;
	double cue;			// the current one
	double in;
	double out;
	double silent;			// how long it does not sound
	double position;
	struct fx_text bars;		// to its point, once it is linked. NULL: not shown
	bool small;			// there are four
	bool moves;
};

struct mix_lane_use {
	bool clicked;
	bool on_cue;			// `at` is exactly that of a cue
	double at;
	float moved;			// in points
};

struct mix_lane_use mix_lane_show(struct panel *p, struct rect r, const struct mix_lane *l);
