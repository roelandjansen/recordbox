#pragma once

#include "icons.h"
#include "panel.h"

//
// The columns of tiles beside the browser. At its left are the sources: what the tree and the list show.
//

// Their numbers are those of their icons.
#define SOURCES 13u

// Of the bits below: source n is 1u << n.
struct sources {
	uint32_t shown;
	uint32_t lit;
	uint32_t itunes;		// its own picture, see panel.h; PANEL_COLORS: there is none, and the icon shows
	bool strong;			// the tree was used last, not the list
	bool syncing;			// with rekordbox's library
	bool sub_browser;		// those of the sub-browser: smaller, and without the sign to sync
	bool tips;
};

// What was clicked, if anything: a source and 1, or the sign to sync.
#define SOURCES_SYNC 100u

uint32_t sources_show(struct panel *p, struct rect r, const struct sources *s);

//
// At its right are the windows that can be shown beside the list
//

enum side {
	SIDE_NONE,
	SIDE_MY_TAG,
	SIDE_RELATED,
	SIDE_SUGGESTION,
	SIDE_INFORMATION,
	SIDE_SUB_BROWSER,
	SIDE_AUTOMIX,
};

struct sides {
	uint32_t shown;			// enum side
	bool no_my_tag;			// it can't be used now
	bool automix;			// there is a tile for it
	bool automix_shown;
	bool tips;
};

// Returns what was clicked.
uint32_t sides_show(struct panel *p, struct rect r, const struct sides *s);
