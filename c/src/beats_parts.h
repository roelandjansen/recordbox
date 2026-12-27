#pragma once

#include <stdbool.h>
#include <stddef.h>

#include "beats.h"

//
// Shared by the files of beats_find().
//

struct beats_sound {
	const float *samples;
	size_t count;
	double rate;
};

// How strongly sounds begin at each moment, from 0 to 1.
struct beats_onsets {
	float *all;
	float *low;				// under 160 Hz, where the kick is
	float *both;			// all, with more weight for the low ones
	size_t count;
	double rate;			// about 200 for each second
	double start;			// time of the first, in seconds
};

// Between two of the numbers. 0 outside them.
float beats_between(const float *v, size_t count, double at);

float beats_largest(const float *v, size_t count);

// How much the music changes at beats with each remainder of 4: changes come at the start of a bar. All 0 with fewer than 40 beats.
bool beats_changes(const struct beats_sound *s, const double *times, size_t count, double votes[4]);

// The last of the largest.
size_t beats_best(const double *v, size_t count);

// Replaces the one anchor in `out` by more of them, when the tempo changes. The tempo is between `low` and `high`.
bool beats_follow(const struct beats_sound *s, const struct beats_onsets *o, double low, double high, struct beats *out);
