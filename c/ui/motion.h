#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// Values that do not jump but go: light under the mouse, a list that scrolls, a panel that opens. Each has a number of
// its own. They go by time, so a fast screen shows the same as a slow one, and they end at exactly the value asked for.
// One struct motion is for one window; a zeroed one is a good start.
//

// How much may move. In reduced, colours still change slowly, but nothing changes its place that way.
enum motion_level {
	MOTION_FULL,
	MOTION_REDUCED,
	MOTION_OFF,
};

enum motion_kind {
	MOTION_FADE,				// a colour or opacity
	MOTION_MOVE,				// a place or size
};

// No change takes longer, in seconds.
#define MOTION_MAX 0.25f

struct motion_item {
	uint64_t id;
	uint64_t seen;				// in which picture it was last asked for
	double start;
	float from;
	float to;
	float time;
	bool used;
};

struct motion {
	//
	// The time of this picture, in seconds
	//
	double now;
	float step;					// since the one before it
	float lead;					// how far a change is in its first picture

	//
	// When this picture is on the screen: that goes by whole pictures, also when they are made unevenly
	//
	double shown;
	double shown_step;			// 0 in the first picture after standing still
	double period;

	uint64_t picture;
	uint32_t active;			// how many values are not there yet

	//
	// The values
	//
	struct motion_item *items;
	size_t count;
	size_t size;
};

// Before each picture. `usual` is the time between two pictures, for after standing still.
void motion_begin(struct motion *m, double now, float usual);
void motion_free(struct motion *m);

//
// What to show in this picture. A number that was not seen before is at its target. Without memory all are.
//

// Something that is on or off (1 or 0): `rise` seconds to come on, `fall` to go off. A part of the way takes a part of
// that.
float motion_toward(struct motion *m, uint64_t id, float target, float rise, float fall, enum motion_kind kind, enum motion_level level);

// A value that jumps
float motion_tween(struct motion *m, uint64_t id, float target, float time, enum motion_kind kind, enum motion_level level);

// The same, but for changes smaller than `jump`: those are shown at once, such as when it is dragged.
float motion_glide(struct motion *m, uint64_t id, float target, float jump, float time, enum motion_kind kind, enum motion_level level);

// A value that goes by itself, made smooth. In `time` seconds it covers 63 % of the way, and it is there when it is
// within `near`.
float motion_follow(struct motion *m, uint64_t id, float target, float time, float near, enum motion_kind kind, enum motion_level level);

// Is at this value at once.
void motion_set(struct motion *m, uint64_t id, float value);

// From 0 to 1, slow at both ends
float motion_ease(float part);
