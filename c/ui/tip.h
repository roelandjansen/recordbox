#pragma once

#include <stdint.h>

#include "paint.h"

//
// Tips, the short texts that show while the mouse rests on something: when, and where. The rules are those of egui 0.31,
// see app/THIRD-PARTY-NOTICES.md.
//

#define TIPS_MAX 64

struct tip {
	uint64_t window;
	uint64_t layer;			// the menu, panel or window in it that the control is on
	uint64_t id;			// the control, or 0: a menu or list is open there, which hides the tips of that layer
	uint32_t count;			// tips that it shows; more than one are placed around each other
	struct rect area;		// of the control and its tips
	bool before;			// in the picture before, not in this one
};

// For all windows. Set to zero, there are none.
struct tips {
	struct tip shown[TIPS_MAX];
	uint32_t count;
	bool ever;
	double last;			// when the last one was seen, in seconds
};

// The mouse and what it is on.
struct tip_mouse {
	double time;
	float since_click;		// seconds
	float since_move;
	float since_scroll;
	bool still;
	bool dragging;
	bool hovered;			// for a control that is not enabled: just that the mouse is on it
	bool inside;			// the mouse is in its area, whatever lies over it
	float delay;			// before the first one shows
	float again;			// shorter than this after another one: at once
};

// The order: tips_begin; for each control tips_wanted, and if it is, tips_place, draw it, tips_drawn.

// Before each picture of a window.
void tips_begin(struct tips *t, uint64_t window);

// `wait`: when to look again if nothing happens, in seconds; below 0: no need.
bool tips_wanted(const struct tips *t, uint64_t window, uint64_t layer, uint64_t id, const struct tip_mouse *mouse, float *wait);

// Where to put a tip.
struct tip_place {
	struct point at;
	bool right;			// `at` is its right edge, else its left one
	bool bottom;			// `at` is its bottom, else its top
	uint32_t number;		// 0 for the first one of this control
};

// A menu or list was drawn that belongs to this layer.
void tips_menu(struct tips *t, uint64_t window, uint64_t layer);

// `size` is that of the picture before, or a guess. Not below the control if there may be a finger.
struct tip_place tips_place(struct tips *t, uint64_t window, uint64_t layer, uint64_t id, double time, struct rect control, struct point size,
	struct rect screen, bool finger);

// After it was drawn.
void tips_drawn(struct tips *t, uint64_t window, uint64_t id, struct rect area);
