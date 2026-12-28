#pragma once

#include "panel.h"

//
// The row at the foot of the window: the logo, what goes on, and how much is in the list.
//

enum footer_line {
	FOOTER_QUIET,			// nothing to tell
	FOOTER_MESSAGE,
	FOOTER_ERROR,
	FOOTER_WORK,			// something is being done; `stop` can end it
};

struct footer {
	//
	// Pictures, see panel.h
	//
	uint32_t logo;
	uint32_t split_picture;		// PANEL_COLORS: there is none, so a frame shows in its place

	//
	// What goes on
	//
	uint32_t line;			// enum footer_line
	const char *message;
	size_t message_length;
	const char *stop;		// what a button at the right of the message says; empty: none
	size_t stop_length;
	float shown;			// from 0 to 1, as a message comes up

	//
	// All tracks of the list
	//
	uint64_t tracks;
	double seconds;
	uint64_t bytes;

	bool split;			// there is a button for Split Screen
	bool tips;
};

// What the user did.
#define FOOTER_SPLIT 1u
#define FOOTER_STOP 2u

uint32_t footer_show(struct panel *p, struct rect r, const struct footer *f);
