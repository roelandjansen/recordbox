#pragma once

#include "paint.h"

//
// The pictograms of the tiles beside the browser, on a grid of 18 x 18 as rekordbox's own.
//

enum icon {
	ICON_COLLECTION,
	ICON_PLAYLISTS,
	ICON_RELATED,
	ICON_SUGGESTION,
	ICON_SAMPLER,
	ICON_TAG_LIST,
	ICON_HOT_CUE_BANK,
	ICON_ITUNES,
	ICON_XML,
	ICON_EXPLORER,
	ICON_DEVICES,
	ICON_HISTORIES,
	ICON_RECORDINGS,
	ICON_MY_TAG,
	ICON_INFORMATION,
	ICON_SUB_BROWSER,
	ICON_AUTOMIX,
	ICON_COUNT
};

// In the middle of r, as large as fits. `back` is the colour behind it, for the parts that are cut out.
void icon_draw(const struct paint *p, struct rect r, enum icon icon, struct color color, struct color back);

// Two half circles with arrows, 18 x 12.
void icon_sync(const struct paint *p, struct rect r, struct color color);
