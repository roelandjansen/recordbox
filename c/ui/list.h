#pragma once

#include <stdint.h>

#include "paint.h"

//
// Lists to choose from, which open above or below a field or button: which one is open, and when it closes. The rules are
// those of egui 0.31, see app/THIRD-PARTY-NOTICES.md. Items look as those of menus do, see menu.h, on a face, see controls.h.
//

#define LIST_LEVELS 4

// For all windows. Set to zero, none is open. A list can have fields that open another one, for as long as it is open itself;
// of those that are not in each other, only one is open.
struct list {
	uint64_t open[LIST_LEVELS];	// from the outer one
	uint32_t count;
	bool keep;			// the click or key was for a list in the one that ends next
};

// `around` is the list that the field is in, or 0.
void list_open(struct list *l, uint64_t around, uint64_t id);

// Opens it, or closes it if it is open.
void list_toggle(struct list *l, uint64_t around, uint64_t id);

// With what is open in it.
void list_close(struct list *l, uint64_t id);

void list_close_all(struct list *l);

bool list_is_open(const struct list *l, uint64_t id);

// Whether a list of this height fits below a field that is at `top`.
bool list_fits_below(float top, float field_height, float height, struct rect screen);

// Something that a click can be on.
struct list_part {
	struct rect area;
	bool under_mouse;		// the mouse is on it, or near enough
};

struct list_input {
	bool clicked;			// a button of the mouse was released where it was pressed
	bool has_at;
	struct point at;
	bool escape;
	bool stays;			// a click in the list does not close it, only one elsewhere
	struct list_part field;
	struct list_part list;
};

// After an open list was drawn, the inner one first: closes it if it is to go.
void list_end(struct list *l, uint64_t id, const struct list_input *in);
