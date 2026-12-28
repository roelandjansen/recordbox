#pragma once

#include "panel.h"

//
// The titles of the menus, at the top of the window. The program opens the menus. It draws one title and then its menu, so
// that the Tab key goes from a title into its open menu, and from there to the next title.
//

struct menubar_title {
	const char *s;
	size_t length;
};

// Draws title `n`, and gives its control the number n + 1.
void menubar_show(struct panel *p, struct rect r, const struct menubar_title *titles, uint32_t n);
