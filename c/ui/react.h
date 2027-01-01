#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "paint.h"

//
// What controls do when the mouse is over them, or a button is pressed there: which one is meant, what is a click and
// what is dragging. The rules, and so the feel, are those of egui 0.31, see app/THIRD-PARTY-NOTICES.md.
//
// One struct react is for one window. Each control says with react_shows where it is. As what the user saw was the picture
// before, react_begin takes those for the next one, and what the mouse has done since.
//

#define REACT_CLICK 1u
#define REACT_DRAG 2u

struct react_control {
	uint64_t id;
	struct rect area;		// what can be seen of it
	struct rect whole;
	uint64_t layer;			// see layers.h
	uint32_t senses;		// REACT_CLICK, REACT_DRAG, or both; 0: only whether the mouse is over it
	bool enabled;
};

enum react_event_kind {
	REACT_MOVE,
	REACT_BUTTON,
	REACT_LEAVE,			// the mouse left the window
	REACT_STOP,			// Escape: ends dragging
};

#define REACT_BUTTONS 5

struct react_event {
	uint32_t kind;
	struct point at;
	uint32_t button;		// 0: the left one, 1: the right one, 2: the middle one
	bool pressed;
};

// All of it is about this picture.
struct reaction {
	bool inside;			// the mouse is over it, whatever else goes on
	bool hovered;			// the control that the mouse is for
	bool held;			// a button was pressed on it, and still is
	bool clicked;			// which button: see react_clicks
	bool key_clicked;		// with the keyboard
	bool drag_started;
	bool dragged;
	bool drag_stopped;
	bool has_at;			// something was done with it, at this place
	struct point at;
	bool loses_focus;		// as a button was pressed somewhere else, or it takes no keys
};

// The control that asks.
struct react_who {
	uint64_t id;
	uint32_t senses;
	bool enabled;
	bool focused;			// the keyboard is for it
	bool enter;			// Enter or the space bar was pressed
};

struct react;

struct react *react_new(void);
void react_free(struct react *r);

// For the next picture. More than once for the same one: the last place, and all that it senses. False: no memory; then it does
// not react.
bool react_shows(struct react *r, const struct react_control *c);

// A new picture. `layers` go from back to front; others are behind them. `time` is in seconds. False: no memory; then nothing
// reacts.
bool react_begin(struct react *r, double time, const uint64_t *layers, size_t layer_count, const struct react_event *events,
	size_t event_count);

struct reaction react_to(const struct react *r, struct react_who who);

// Where it is in this picture, or if it does not show in it yet, in the one before.
bool react_find(const struct react *r, uint64_t id, struct react_control *c);

// Whether this button made a click (`count` 1), the second one of a double click (2) or the third of a triple one (3).
bool react_clicks(const struct react *r, uint32_t button, unsigned count);

// The control that is being dragged; 0: none.
uint64_t react_dragged(const struct react *r);

// Whether a button is down with which the mouse moved too far for a click.
bool react_dragging(const struct react *r);
