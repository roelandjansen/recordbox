#pragma once

#include "panel.h"

//
// The row at the top of the window, below the menus: the mode, what goes with it, and at the right what all modes have.
// The program opens the lists of HEADER_MODE and HEADER_LAYOUT.
//

enum header_mode {
	HEADER_EXPORT,
	HEADER_PERFORMANCE,
	HEADER_EDIT,
};

// The numbers of the controls.
enum header_control {
	HEADER_NOTHING,
	HEADER_MODE,
	HEADER_LAYOUT,			// not in EDIT
	HEADER_RECORDER,		// in EXPORT
	HEADER_NEW,			// in EDIT, up to HEADER_RENDER
	HEADER_SAVE,
	HEADER_RENDER,
	HEADER_LINK,			// in PERFORMANCE, up to HEADER_MIDI
	HEADER_PAD,
	HEADER_MIDI,
	HEADER_ABOUT,
	HEADER_PREFERENCES,
	HEADER_VOLUME,
	HEADER_DROPOUTS,
	HEADER_PANEL,			// and one more for each kind of panel
};

// The panels of PERFORMANCE that can be shown and hidden.
enum header_panel {
	HEADER_FX,
	HEADER_MIX_POINT,
	HEADER_SAMPLER,
	HEADER_MIXER,
	HEADER_REC,
	HEADER_GROOVE,
	HEADER_PANELS
};

struct header_tile {
	uint32_t kind;			// enum header_panel
	uint32_t picture;		// PANEL_COLORS: there is none
	bool lit;
	bool there;			// this layout has such a panel
	bool dim;			// it does nothing now
};

struct header {
	uint32_t mode;			// enum header_mode
	uint32_t layout;		// enum mark_layout, or in PERFORMANCE enum mark_decks

	//
	// Pictures, see panel.h. Without them something plain shows.
	//
	uint32_t layout_picture;
	uint32_t about_picture;
	uint32_t edit_pictures[3];	// new, save, render

	//
	// What is on
	//
	struct header_tile tiles[HEADER_PANELS];	// from left to right
	uint32_t tile_count;
	bool recorder;			// its panel shows
	bool project;			// one is open to edit
	bool pad_editor;		// the window shows
	bool midi;			// a controller is connected
	bool midi_window;

	//
	// At the right, and whether tips are wanted anywhere
	//
	float volume;			// from 0 to 1
	float levels[2];		// left and right, in dB
	float dropouts;			// from 0 to 1
	bool tips;
	const char *clock;
	size_t clock_length;
};

// What the user did.
struct header_use {
	uint32_t clicked;		// enum header_control
	float volume;			// the new one, or the same
};

struct header_use header_show(struct panel *p, struct rect r, const struct header *h);
