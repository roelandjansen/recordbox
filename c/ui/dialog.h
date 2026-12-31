#pragma once

#include "panel.h"

//
// The window of a dialog: its sheet with a title, a cross to close it, and edges that can be pulled. The program draws
// what is in it, and moves it when it is dragged.
//

struct dialog {
	const char *title;		// NULL: no bar with a title at the top
	size_t title_length;
	struct color ground;
	float margin;			// around what is in it
	bool closes;			// it has a cross
	bool sizes;			// its edges can be pulled
};

//
// Places
//

// Where its contents begin if its left top is at `at`.
struct point dialog_inside(const struct dialog *d, struct point at);

// All of it, with contents of this size.
struct rect dialog_around(const struct dialog *d, struct point at, struct point size);

// How large its contents can be on this screen.
struct point dialog_room(const struct dialog *d, struct rect screen);

// How wide they are at least, so that the title has room.
float dialog_least(struct panel *p, const struct dialog *d);

// In the middle of the screen, or as far to the left and the top as needed to see its bar.
struct point dialog_middle(struct rect screen, struct point size);

//
// Pulling its edges
//

enum dialog_side {
	DIALOG_LEFT = 1,
	DIALOG_RIGHT = 2,
	DIALOG_TOP = 4,
	DIALOG_BOTTOM = 8,
};

#define DIALOG_GRIPS 8

// Where the mouse takes hold of r: number `n` below DIALOG_GRIPS, the corners last, as they lie over the others.
struct rect dialog_grip(struct rect r, uint32_t n, uint32_t *sides);

// These sides follow the mouse, as far as the screen goes and as long as it is not smaller than `least`.
struct rect dialog_pulled(struct rect r, uint32_t sides, struct point mouse, struct point least, struct rect screen);

//
// Drawing it
//

// Under its contents.
void dialog_back_show(const struct paint *p, struct rect r, const struct dialog *d, bool light);

// Over them: the title, the cross, and what shows that the edges can be pulled; `lit`, from 0 to 1, is for these sides,
// which the mouse is on. Returns whether the cross was clicked.
bool dialog_show(struct panel *p, struct rect r, const struct dialog *d, uint32_t sides, float lit);
