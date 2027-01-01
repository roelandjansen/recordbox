#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "paint.h"

//
// The layers of a window: dialogs, menus, lists and tips, and behind them the window itself. What layer is before which
// other, where each is, and which one is under the mouse. The rules are those of egui 0.31, see
// app/THIRD-PARTY-NOTICES.md.
//
// One struct layers is for one window. Layers are known by a number, and by what kind they are of.
//

// From back to front.
enum layer_kind {
	LAYER_BACK,
	LAYER_MIDDLE,			// dialogs
	LAYER_FRONT,			// menus and lists
	LAYER_TIP,
	LAYER_DEBUG,
};

struct layer {
	uint64_t id;
	uint32_t kind;			// enum layer_kind
};

struct layer_ask {
	struct layer layer;

	//
	// Where: this corner of it is at `at`, or at the middle of the window and `at` further. It is moved into the window.
	//
	struct point at;
	struct point corner;		// 0: left or top, 1: right or bottom
	bool middle;
	bool stays;			// where it was, and `at` further; if it was never shown, at `at`
	struct point size;		// for as long as it is not known
	struct rect window;

	//
	// Now
	//
	double time;
	float picture;			// how long one takes
	float fade;			// how long it takes to come; 0: at once
	bool touched;			// it was clicked or is dragged, so it comes to the front
	bool pressed;			// a button of the mouse went down, at `mouse`
	struct point mouse;
};

struct layer_place {
	struct rect area;
	bool measures;			// its size is not known yet, so it must not show
	bool raised;			// it came to the front
	float shows;			// 0 to 1
};

struct layers;

struct layers *layers_new(void);
void layers_free(struct layers *l);

// A new picture. The window itself is layer `back`.
void layers_begin(struct layers *l, struct layer back, struct rect window);

// Before its contents are drawn. Without memory it shows, but is not kept.
struct layer_place layers_place(struct layers *l, const struct layer_ask *a);

// After that, with the size of the contents. Gives its area.
struct rect layers_drawn(struct layers *l, uint64_t id, struct point size);

// To the front of its kind, from the next picture on.
void layers_raise(struct layers *l, struct layer a);

// After the last one.
void layers_end(struct layers *l);

// Where it is or last was.
bool layers_find(const struct layers *l, uint64_t id, struct rect *area);

// The front one there that shows.
bool layers_under(const struct layers *l, struct point at, struct layer *found);

// From back to front: layer n, until there is none.
bool layers_get(const struct layers *l, size_t n, struct layer *a);
