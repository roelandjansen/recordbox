#pragma once

#include <stdbool.h>
#include <stdint.h>

#include "paint.h"

//
// Where the next control goes: after the last one, across or down. The rules, and so every place, are those of egui 0.31,
// see app/THIRD-PARTY-NOTICES.md.
//
// A control gets a frame: in a row it has the height of the row, in a column with everything in the middle the width of it.
// In that frame it has its place.
//

enum layout_align {
	LAYOUT_START,
	LAYOUT_MIDDLE,
	LAYOUT_END,
};

struct layout_way {
	bool across;			// to the right; else down
	bool wraps;			// across only: goes on in a new row if there is no room left
	bool fills;			// controls take all of the other direction
	bool whole;			// and all of their own direction: for only one
	uint32_t align;			// in the other direction
};

struct layout {
	struct layout_way way;
	struct rect used;		// what the controls take
	struct rect room;		// what they may take; it grows if they take more
	struct rect next;		// where the next one can be; without an end in the direction
};

struct layout layout_new(struct rect room, struct layout_way way);

// What is left, if the next one does not go to a new row.
struct rect layout_left(const struct layout *p);

// The same, or that of a new row.
struct point layout_left_size(const struct layout *p);

// The frame for a control of that size. `gap`: between two.
struct rect layout_frame(const struct layout *p, struct point size, struct point gap);

// The place of a control in its frame. It can be larger than `size`, if controls fill.
struct rect layout_in(const struct layout_way *way, struct rect frame, struct point size);

// The place for that size in `r`, never larger.
struct rect layout_align_in(const struct layout_way *way, struct rect r, struct point size);

// Where the next one of no size would be.
struct point layout_at(const struct layout *p);

// It is there, so the next one comes after it.
void layout_took(struct layout *p, struct rect frame, struct rect control, struct point gap);

// Some room without a control.
void layout_skip(struct layout *p, float amount);

void layout_set_most(struct layout *p, bool width, float size);
void layout_set_least(struct layout *p, bool width, float size);
void layout_include(struct layout *p, struct rect r);
