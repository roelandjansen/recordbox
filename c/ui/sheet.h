#pragma once

#include "paint.h"

//
// What lies over the rest of the window, with a shadow: a list, a tip, a dialog.
//

enum sheet_kind {
	SHEET_LIST,			// also a tip
	SHEET_DIALOG,			// it is higher up, so its shadow is larger
};

#define SHEET_EDGE 1.0f

// The colour of its edge is that of the theme; `ground` is behind what is on it.
void sheet_show(const struct paint *p, struct rect r, enum sheet_kind kind, float radius, struct color ground, bool light);
