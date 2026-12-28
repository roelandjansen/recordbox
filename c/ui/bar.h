#pragma once

#include "paint.h"

//
// What shows how far something is, or that one has to wait. Looks as in egui 0.31, see app/THIRD-PARTY-NOTICES.md.
//

// `done` goes from 0 to 1. At 0 there is a round spot.
void bar_draw(const struct paint *p, struct rect r, float done, struct color back, struct color fill);

// A part of a circle that turns, in a square. `time` is in seconds.
void bar_wait(const struct paint *p, struct rect r, double time, struct color color);
