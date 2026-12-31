#pragma once

#include "fx_parts.h"
#include "panel.h"

//
// Two parts of the filter over the list of tracks: which rating and which colours to show.
//

#define FILTER_STARS 5
#define FILTER_COLORS 8

#define FILTER_STARS_WIDTH 67.0f
#define FILTER_COLORS_WIDTH 147.0f

// `rating`: 0 to 5. Returns the star that was clicked, from 1, or 0.
uint32_t filter_stars_show(struct panel *p, struct rect r, uint32_t rating);

struct filter_colors {
	struct color colors[FILTER_COLORS];
	struct fx_text names[FILTER_COLORS];	// their tips, if there are any
	bool chosen[FILTER_COLORS];		// if none is, all of them show
};

// Returns the one that was clicked, from 1, or 0.
uint32_t filter_colors_show(struct panel *p, struct rect r, const struct filter_colors *f);
