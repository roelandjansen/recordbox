#pragma once

#include <stdbool.h>

#include "paint.h"

//
// The panels of the main window: from the top the menu bar, the header, the recorder (EXPORT), and the players or the
// editor; at the bottom the footer; and what is left is for the browser.
//

enum {
	MAIN_MENUBAR = 22,		// high
	MAIN_HEADER = 28,
	MAIN_RECORDER = 44,
};

enum main_screen {
	MAIN_EXPORT,
	MAIN_PERFORMANCE,
	MAIN_EDIT,
};

struct main_view {
	struct rect window;
	enum main_screen screen;
	bool browse;			// PERFORMANCE: one of the layouts that are mostly browser
	bool recorder;			// it is open in PERFORMANCE
	bool recorder_export;		// it is open in EXPORT
	bool browser_only;		// EXPORT without a player
	bool browser;			// EDIT: the browser shows as well
	float player;			// high
};

// A panel that does not show has no height.
struct main_places {
	struct rect menubar;
	struct rect header;
	struct rect recorder;
	struct rect player;		// or the editor
	struct rect browser;
	struct rect footer;
};

void main_view_place(const struct main_view *v, struct main_places *to);
