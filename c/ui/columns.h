#pragma once

#include "fx_parts.h"

//
// The names of the columns over the list of tracks. A click sorts by one, dragging moves it, and its right edge makes it
// wider. The first one is that of the attributes: it has no name, and stays where it is.
//

#define COLUMNS_NONE UINT32_MAX

struct columns_item {
	uint32_t id;			// its own number, which it keeps when it moves
	struct fx_text name;
	float width;
};

struct columns {
	const struct columns_item *items;
	uint32_t count;
	uint32_t sorted;		// which one, or COLUMNS_NONE
	bool rising;
	bool attributes;		// the list can be filtered by them
	bool filtered;			// and is
};

// What the user did. A column is COLUMNS_NONE if it did not happen.
struct columns_use {
	uint32_t clicked;
	bool filter;			// the choice of the attributes was clicked

	//
	// Moving a column
	//
	uint32_t moved;			// it was let go, and goes
	uint32_t before;		// in front of this one, or at the end if this is the count
	uint32_t marked;		// it is still held: where it would go, as `before`
	float mark;			// the place of that

	//
	// The width of a column
	//
	uint32_t resized;
	float width;
	uint32_t resize_done;
	bool over_edge;			// the mouse is over the edge of one, or drags it
	float edge;			// the place of that
	float edge_shows;		// from 0 to 1
};

float columns_height(void);

// The controls of the column with this number. The first one has no edge.
uint32_t columns_control(uint32_t id);
uint32_t columns_edge(uint32_t id);

struct columns_use columns_show(struct panel *p, struct rect r, const struct columns *c);
