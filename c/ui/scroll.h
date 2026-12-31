#pragma once

#include "panel.h"

//
// The scroll bar at the right of the list of tracks. It stays where it is while the columns are scrolled sideways.
//

struct scroll {
	float top;			// how much of r is beside the names of the columns
	float shown;			// the height of what shows of the rows,
	float all;			// and of all of them
	float at;			// how far they are scrolled
	float held;			// where its handle is held, from its top; kept by the program from picture to picture
};

// Returns whether the mouse has moved it: then `at` is new.
bool scroll_show(struct panel *p, struct rect r, struct scroll *s);
