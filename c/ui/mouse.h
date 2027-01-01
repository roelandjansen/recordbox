#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "paint.h"

//
// What the mouse did since the last picture, and the time. Which control it was meant for: see react.h. How long a click
// may take, how speed is measured and how the wheel is smoothed are as in egui 0.31, see app/THIRD-PARTY-NOTICES.md.
//
// One struct mouse is for one window. Times are in seconds.
//

enum mouse_event_kind {
	MOUSE_MOVE,
	MOUSE_BUTTON,
	MOUSE_LEAVE,			// it left the window
	MOUSE_WHEEL,
	MOUSE_ZOOM,			// `by.x` times as large
};

enum mouse_unit {
	MOUSE_POINTS,			// as from a touch pad
	MOUSE_LINES,
	MOUSE_PAGES,
};

#define MOUSE_BUTTONS 5

struct mouse_event {
	uint32_t kind;
	struct point at;
	uint32_t button;		// 0: the left one, 1: the right one, 2: the middle one
	bool pressed;

	//
	// The wheel
	//
	struct point by;
	uint32_t unit;
	bool sideways;			// with Shift
	bool zooms;			// with Ctrl
};

struct mouse_picture {
	double time;
	float expected;			// how long a picture should take
	bool at_once;			// this picture was asked for in the last one, without a wait
	float page;			// the height of the window
};

struct mouse_now {
	//
	// The time
	//
	double time;
	float passed;			// since the last picture
	float steady;			// the same, but `expected` after a pause
	float expected;

	//
	// Where the mouse is
	//
	bool here;			// it is in the window, at `last`
	struct point last;
	bool known;			// at `at`: also in the picture in which it leaves the window
	struct point at;
	struct point moved;		// since the last picture
	struct point speed;		// points for each second; 0: it is still
	struct point heading;		// of length 1, or 0

	//
	// Its buttons, a bit for each
	//
	uint32_t down;
	uint32_t pressed;
	uint32_t released;
	bool clicked;			// with any of them
	bool held;			// from `from` on, since `held_since`
	struct point from;
	double held_since;

	//
	// How long ago; infinite: never
	//
	float since_click;
	float since_move;
	float since_wheel;

	//
	// The wheel
	//
	struct point turned;		// in this picture
	struct point scroll;		// the same spread over a few pictures
	float zoom;			// 1: none

	bool goes_on;			// it moved, or the wheel is not done yet: another picture is needed
};

struct mouse;

struct mouse *mouse_new(void);
void mouse_free(struct mouse *m);

// A new picture, and what happened since the last one.
void mouse_begin(struct mouse *m, const struct mouse_picture *p, const struct mouse_event *events, size_t count);

const struct mouse_now *mouse_now(const struct mouse *m);
