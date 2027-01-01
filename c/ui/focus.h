#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "paint.h"

//
// Which control of a window the keyboard is for. The Tab key goes to the next one, in the order in which they are shown,
// and the arrow keys to the nearest one in their direction. The rules are those of egui 0.31, see
// app/THIRD-PARTY-NOTICES.md.
//
// One struct focus is for one window. Controls are known by a number, which is never 0.
//

enum focus_key {
	FOCUS_NEXT,			// Tab
	FOCUS_BACK,			// with Shift
	FOCUS_UP,
	FOCUS_RIGHT,
	FOCUS_DOWN,
	FOCUS_LEFT,
	FOCUS_NONE,			// Escape
};

// Keys that the control itself wants, so that they do not go to another one.
#define FOCUS_KEEP_TAB 1u
#define FOCUS_KEEP_SIDEWAYS 2u		// left and right
#define FOCUS_KEEP_UPRIGHT 4u		// up and down
#define FOCUS_KEEP_ESCAPE 8u

struct focus;

struct focus *focus_new(void);
void focus_free(struct focus *f);

// A new picture. `keys` were pressed since the last one.
void focus_begin(struct focus *f, const uint32_t *keys, size_t count);

// For each control that can have the keyboard, when it is shown. One that is behind a dialog keeps it, but is not
// `reached` with these keys.
void focus_wants(struct focus *f, uint64_t id, struct rect r, bool reached);

// After the last control. One that did not show any more loses the keyboard.
void focus_end(struct focus *f);

// The control that has it; 0: none.
uint64_t focus_now(const struct focus *f);

// The one that had it when the last picture was done.
uint64_t focus_before(const struct focus *f);

void focus_ask(struct focus *f, uint64_t id);

// Nothing changes if another has it.
void focus_leave(struct focus *f, uint64_t id);

// Only from the second picture on that the control has the keyboard, as the first key may still be for its neighbour.
void focus_keep(struct focus *f, uint64_t id, uint32_t keep);
