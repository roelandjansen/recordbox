#pragma once

#include "fx_parts.h"

//
// The row above the list of tracks: its title, Traffic Light, the ways to show the list, and the place of the search.
//

// The numbers of its controls.
enum list_title_control {
	LIST_TITLE_NOTHING,
	LIST_TITLE_FOLDERS,		// opens the folders that the playlist is in
	LIST_TITLE_TRAFFIC,
	LIST_TITLE_TARGET,		// opens the choice of its deck
	LIST_TITLE_SCOPE,		// opens the choice of what is searched
	LIST_TITLE_VIEW,		// the first one of enum list_title_view
	LIST_TITLE_PALETTE = LIST_TITLE_VIEW + 4,
};

enum list_title_view {
	LIST_TITLE_ART_PART,
	LIST_TITLE_ART_ALL,
	LIST_TITLE_COLUMNS,
	LIST_TITLE_SUB,
	LIST_TITLE_VIEWS
};

struct list_title {
	struct fx_text title;
	bool sub;			// of the sub-browser
	bool idle;			// there is no list: only the title, and nothing can be used
	bool folders;			// it is a playlist, whose folders can be shown
	bool tips;
	bool traffic;			// Traffic Light is on
	struct fx_text target;		// its deck
	struct fx_text target_tip;
	bool lit[LIST_TITLE_VIEWS];
};

float list_title_height(void);

// Where the field to type in goes, for a row that is `sub` or not. Without room it is at the right of the row.
struct rect list_title_field(struct rect r, bool sub);

// Returns the control that was clicked.
uint32_t list_title_show(struct panel *p, struct rect r, const struct list_title *t);

// The tile that opens the palette of playlists, in the strip at the right. `r`: the window from the top of the row on.
uint32_t list_title_palette_show(struct panel *p, struct rect r, bool open, bool tips);
