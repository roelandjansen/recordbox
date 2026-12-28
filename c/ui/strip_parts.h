#pragma once

#include "player_parts.h"

//
// What the parts of the strip below the waveform have in common, see strip.h: `r` of the view is all of the strip.
//
// Places were measured from rekordbox's in a window of 1512 points, where the strip is from 80 to 1300. They move apart
// as it gets wider; the sizes stay.
//

// In the middle between top and bottom.
struct point strip_place(const struct player_view *v, float x);

// Of a button.
struct rect strip_box(const struct player_view *v, float x, float w);

// Q and the button of the menu, which are at the right of most parts.
void strip_quantize_and_menu(struct player_view *v, bool quantize);
