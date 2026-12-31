#pragma once

#include "paint.h"

//
// Something larger than its place, that is scrolled in one direction. The program shows the content itself; this is where
// it is, how it moves, and its bar. It feels as that of egui 0.31, see app/THIRD-PARTY-NOTICES.md.
//

// Kept by the program from picture to picture; all 0 at first.
struct area {
	//
	// How far it is scrolled, in points
	//
	float at;
	float speed;		// after it was let go, per second

	//
	// On its way to somewhere else
	//
	bool moving;
	float to;
	double starts;
	double ends;

	//
	// Its bar
	//
	bool holding;
	float held;		// where its handle is held, from the start of the handle

	//
	// What the last picture was like
	//
	bool barred;		// it had a bar
	bool large;		// not all of the content fitted
};

//
// Before the content is shown
//

struct area_hand {
	//
	// The content itself is dragged, when nothing in it wants to be
	//
	bool dragged;
	bool let_go;
	float moved;
	float speed;

	//
	// In seconds
	//
	double now;
	float passed;		// since the last picture
};

// Returns whether it goes on moving by itself, so that another picture is needed.
bool area_go(struct area *a, const struct area_hand *h);

// Of rows that are all as high, with `gap` between them: those that show, up to but without `end`.
struct area_rows {
	uint32_t first;
	uint32_t end;
};

struct area_rows area_rows_shown(float at, float shown, float height, float gap, uint32_t count);

//
// After it
//

// From `start` to `end` should show, where `from` to `until` does now, with `gap` beside it. It goes there in a moment.
// Returns whether that is needed.
bool area_reveal(struct area *a, float start, float end, float from, float until, float gap, double now);

// The wheel was turned; `room` is how far it can be scrolled. Returns whether it moved, and else something around it may.
bool area_wheel(struct area *a, float turned, float room);

//
// Its bar
//

struct area_bar {
	float from;		// where it starts and ends, along the way it is scrolled
	float until;
	float shown;		// how much of the content shows
	float all;		// how large that is
	float least;		// the least length of the handle
};

struct area_handle {
	float from;
	float until;
};

struct area_handle area_handle_place(const struct area *a, const struct area_bar *b);

// The mouse is held on the bar, at `mouse`. The handle goes with it; beside the handle, its middle goes there first.
void area_pull(struct area *a, const struct area_bar *b, float mouse);
void area_release(struct area *a);

// Not before its start or past its end.
void area_limit(struct area *a, float room);

//
// Where it lies across, and how strong it is. One that floats lies over the content, and is only there while the mouse is
// near; the parts of 1 are how far that has come.
//

struct area_look {
	bool floats;
	float width;
	float before;		// free between the content and the bar
	float after;		// and between the bar and the edge
};

struct area_across {
	float from;
	float until;
};

struct area_place {
	float content;		// the end of the content across
	float edge;		// the edge of its place
	float visible;		// nothing past this shows
	float there;		// how much of the bar is there
	float wide;		// and how far one that floats is widened
};

// How much of the place it takes from the content.
float area_bar_use(const struct area_look *k);
struct area_across area_bar_across(const struct area_look *k, const struct area_place *l);

struct area_bar_colors {
	struct color ground;
	struct color handle;
};

// `used`: the mouse is on the bar or holds it; `under`: it is over the content or the bar, `near` how far that has come.
struct area_bar_colors area_bar_shown(const struct area_look *k, struct area_bar_colors c, bool used, bool under, float near);

// The handle must be in r.
void area_bar_draw(const struct paint *p, struct rect r, struct rect handle, float radius, struct color ground, struct color color);
