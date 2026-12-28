#pragma once

#include "controls.h"

//
// A slider: a round knob on a rail. What it does and how it looks are as in egui 0.31, see app/THIRD-PARTY-NOTICES.md.
//

struct slider {
	double least;			// at the left end
	double most;
	double step;			// 0: any value
	struct rect area;
};

struct slider_look {
	struct color rail;
	float rail_height;
	float rail_radius;
	struct faces knob;		// `radius` does not count
};

// The nearest value that it can have.
double slider_nearest(const struct slider *s, double value);

// Where the middle of the knob is for this value.
float slider_place(const struct slider *s, double value);

// The value for the mouse at `x`. The one with the fewest digits within `near` points of it is taken; 0: the exact one.
double slider_value(const struct slider *s, float x, float near);

// How much one point is worth there.
double slider_speed(const struct slider *s, double value);

// Moved by the arrow keys, this many times to the right, or to the left if below 0.
double slider_keys(const struct slider *s, double value, int times);

void slider_draw(const struct paint *p, const struct slider *s, double value, const struct slider_look *look);
