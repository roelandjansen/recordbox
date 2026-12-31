#pragma once

#include "paint.h"

//
// Small signs of the browser. `back` is the colour behind one, for the parts that are cut out.
//

// The arrow above the tree that would close it; fills r, of 6 x 10.
void sign_fold(const struct paint *p, struct rect r, struct color color);

// A window with a second one at the bottom, in r of 16 x 16.
void sign_two_windows(const struct paint *p, struct rect r, struct color color, struct color back);

// A list behind a magnifying glass, in r of 23 x 23.
void sign_search_list(const struct paint *p, struct rect r, struct color color, struct color back);

// A plus cut out of a disc: for a new playlist (12 wide), and for a new My Tag (11 wide).
void sign_plus(const struct paint *p, struct point center, struct color color, struct color back);
void sign_plus_small(const struct paint *p, struct point center, struct color color, struct color back);

// Two arrows that go around: reads a library again.
void sign_again(const struct paint *p, struct rect r, struct color color);

void sign_cross(const struct paint *p, struct rect r, float width, struct color color);

// Of a USB stick.
void sign_eject(const struct paint *p, struct point center, struct color color);

// A sheet with a tick: the Tag List.
void sign_tag_list(const struct paint *p, struct point center, struct color color, struct color lines);

//
// Marks in lists
//

// The box of a My Tag, 12 x 12, with its middle left at `at`: on none, some or all of the chosen tracks.
enum sign_tagged {
	SIGN_TAG_NONE,
	SIGN_TAG_SOME,
	SIGN_TAG_ALL
};

void sign_tag_box(const struct paint *p, struct point at, enum sign_tagged tagged, bool light);

// One of the colours to choose from, or if !color.a the field for none.
void sign_color(const struct paint *p, struct rect r, struct color color, struct color none);

// Preview: the part that has been played is dimmed, up to a line at x.
void sign_played(const struct paint *p, struct rect r, float x, struct color line);
