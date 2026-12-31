#pragma once

#include "fx_parts.h"

//
// The column browser over the list of tracks: three lists beside each other, of genres, artists and albums. What is chosen
// in one narrows those at its right, and the tracks. The program scrolls their rows.
//

#define BROWSE_LISTS 3u

struct browse_row {
	struct fx_text name;
	uint32_t tracks;		// how many it has, which shows after its name
	bool chosen;
};

float browse_height(void);
float browse_row_height(void);

// Where the rows of a list go.
struct rect browse_place(struct rect r, uint32_t list);

// All but the rows.
void browse_show(struct panel *p, struct rect r);

// From the top of r. `first`: the number of the first one, from 0. Returns the row that was clicked, or UINT32_MAX.
uint32_t browse_rows_show(struct panel *p, struct rect r, const struct browse_row *rows, uint32_t count, uint32_t first);
