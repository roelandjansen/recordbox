#pragma once

#include "paint.h"

//
// How the controls of Preferences and of the dialogs look: switches, radio buttons, check boxes,
// sliders, buttons. Without their texts. Sizes and colours are measured from rekordbox's own.
// Amounts go from 0 to 1, so that a change can be shown as a movement.
//

struct look {
	struct paint paint;
	bool light;			// the light appearance
	bool enabled;
};

// At the left top of a row of height h: twice as wide as high, 0.85 h high. `on` moves the knob to the right.
void control_switch(const struct look *l, struct point at, float h, float on, float hovered);

// The same row; the disc is 0.85 h across.
void control_radio(const struct look *l, struct point at, float h, float on);

// A square of this size.
void control_check(const struct look *l, struct point at, float size, float on);

// `x` is the left of the handle, 5 points wide.
void control_slider(const struct look *l, struct rect track, float x, float hovered);

void control_button(const struct look *l, struct rect r, float hovered, float pressed);

// The arrow of a drop-down list whose field ends at the right of r, less `padding`. `dimmed`: the list does nothing.
void control_arrow(const struct look *l, struct rect r, float padding, bool dimmed);

// The box around the "?" of a heading.
void control_hint(const struct look *l, struct rect r);
