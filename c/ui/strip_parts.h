#pragma once

#include "panel.h"

//
// What the parts of the strip below the waveform have in common, see strip.h: places, colours and buttons.
//

struct strip_view {
	struct panel *p;
	struct rect r;			// of the strip
	bool tips;
	uint32_t clicked;		// the control that was
};

//
// Places. They were measured from rekordbox's in a window of 1512 points, where the strip is from 80 to 1300. They move
// apart as it gets wider; the sizes stay.
//

// In the middle between top and bottom.
struct point strip_place(const struct strip_view *v, float x);

struct rect strip_around(struct point at, float w, float h);

// Of a button.
struct rect strip_box(const struct strip_view *v, float x, float w);

struct point strip_middle(struct rect r);

//
// Drawing
//

struct color strip_gray(const struct strip_view *v, uint32_t rgb);
struct color strip_color(const struct strip_view *v, enum theme_color c);

// As something shows under the mouse.
struct color strip_lighter(struct color c);

void strip_fill(const struct strip_view *v, struct rect r, float radius, struct color c);

void strip_write(const struct strip_view *v, struct point at, enum panel_font font, float size, struct color c, const char *s, size_t length);

// In capitals. `align`: 0.5, or 0 for one that begins at `at`.
void strip_caption(const struct strip_view *v, struct point at, float align, struct color c, const char *s);

//
// Controls
//

void strip_tip(const struct strip_view *v, uint32_t id, const char *s);

struct panel_use strip_react(struct strip_view *v, uint32_t id, struct rect r);

// The face of a button that has this colour at rest.
void strip_face(const struct strip_view *v, struct rect r, float radius, const struct panel_use *a, struct color rest, struct color down);

// Without its text.
void strip_button(struct strip_view *v, uint32_t id, struct rect r, struct color rest);

// One with a sign, which is drawn with what this returns.
struct paint strip_sign(struct strip_view *v, uint32_t id, struct rect r, struct color rest, const char *what);

// It stays on: blue, or only an edge.
void strip_toggle(struct strip_view *v, uint32_t id, struct rect r, bool on, const char *label, const char *what);

// Q and the button of the menu, which are at the right of most parts.
void strip_quantize_and_menu(struct strip_view *v, bool quantize);
