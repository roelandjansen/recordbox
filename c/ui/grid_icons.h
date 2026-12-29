#pragma once

#include "panel.h"

//
// The signs of the buttons that change the beats, on a grid of 30 x 30 as rekordbox's own.
//

enum grid_icon {
	GRID_ICON_LEFT,			// these four: `state` 1 is for faster
	GRID_ICON_RIGHT,
	GRID_ICON_EXPAND,
	GRID_ICON_SHRINK,
	GRID_ICON_DOUBLE,
	GRID_ICON_HALVE,
	GRID_ICON_FIRST_BEAT,
	GRID_ICON_CENTER,		// a beat here
	GRID_ICON_WHOLE,
	GRID_ICON_PARTIAL,
	GRID_ICON_UNDO,
	GRID_ICON_REDO,
	GRID_ICON_METRONOME,		// `state`: whether it ticks
	GRID_ICON_VOLUME,		// `state`: how many of its three bars are lit
	GRID_ICON_LOCK,			// `state`: whether it is closed
};

// `k` points for a step of the grid. `enabled`: false for one that does nothing now.
void grid_icon_draw(struct panel *p, struct point at, float k, enum grid_icon icon, uint32_t state, bool enabled);
