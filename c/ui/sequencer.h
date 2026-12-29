#pragma once

#include "player_parts.h"

//
// The sequencer of the sampler, a line at the right below its slots, see sampler.h: a pattern of samples is recorded,
// played and saved. The program shows the menu and the field for the name, opens the list of lengths, and lets the
// pattern be dragged to a deck.
//

#define SEQUENCER_WIDTH 590
#define SEQUENCER_HEIGHT 30

enum sequencer_control {
	SEQUENCER_NOTHING,
	SEQUENCER_RECORD,
	SEQUENCER_PLAY,
	SEQUENCER_SAVE,
	SEQUENCER_PREVIOUS,
	SEQUENCER_NEXT,
	SEQUENCER_NAME,
	SEQUENCER_DELETE,
	SEQUENCER_LENGTH,
	SEQUENCER_BEATS,
	SEQUENCER_MUTE,
	SEQUENCER_ERASE,
	SEQUENCER_METRONOME,
	SEQUENCER_VOLUME,
};

struct sequencer {
	bool recording;
	bool playing;
	float position;			// in the pattern, from 0 to 1
	uint32_t bars;			// 1, 2 or 4

	//
	// The pattern, or the one that comes after this bar
	//
	const char *name;
	size_t name_length;
	bool typing;			// the program shows a field in place of the name
	bool bright;			// the name: it is saved
	bool unsaved;			// it was recorded and is not saved yet
	bool can_save;
	bool can_delete;

	uint32_t mode;			// of the slots, as enum sampler_mode
	bool metronome;
	uint32_t volume;		// of the metronome, from 0 to 2
	bool tips;
};

// Returns what was clicked. SEQUENCER_MUTE and SEQUENCER_ERASE also while it does not play.
uint32_t sequencer_show(struct panel *p, struct rect r, const struct sequencer *s);
