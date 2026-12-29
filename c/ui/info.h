#pragma once

#include "panel.h"

//
// What INFO shows beside the players in EXPORT, see cues.h: the rating, the colour, the comment and the tags of the track.
// The program draws the field for the comment over it.
//

#define INFO_STARS 5
#define INFO_COLORS 9

// The numbers of the controls.
enum info_control {
	INFO_NOTHING,
	INFO_STAR,			// the first, and one more for each
	INFO_COLOR = 16,		// the same; the first is for none
	INFO_TAGS = 32,			// only for the tip of long ones
};

struct info_text {
	const char *s;
	size_t length;
};

struct info {
	bool loaded;			// there is a track; without one only the lines show
	uint32_t rating;		// 0 to 5
	uint32_t color;			// 0: none
	struct color colors[INFO_COLORS];
	struct info_text names[INFO_COLORS];	// of the colours
	struct info_text tags;
	struct info_text format;	// of the file; shows while the mouse is on the panel
};

// Returns the control that was clicked.
uint32_t info_show(struct panel *p, struct rect r, const struct info *i);

// The row with the colour. While the mouse is there it has all of them to choose from.
struct rect info_color_row(struct rect r);

struct rect info_field(struct rect r);
