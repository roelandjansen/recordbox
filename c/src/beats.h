#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// Finds the tempo of music and where its beats are, with a method of the app's own. The analysis that gives the same grids
// as rekordbox is not here: the app has that in Rust.
//

// From here on the beats follow each other at this tempo.
struct beats_anchor {
	double time;			// of a beat, in seconds
	double bpm;
	uint8_t beat;			// its place in the bar, 1 to 4
};

struct beats {
	double bpm;				// of the first anchor; 0 when nothing was found
	struct beats_anchor *anchors;
	size_t count;
};

// From one channel, of 4 seconds or more; the tempo is looked for between `low` and `high` BPM. With `follow` there can be more
// than one anchor, when the tempo changes; without it there is one. False without memory. `out` can be freed in any case.
bool beats_find(const float *samples, size_t count, double rate, double low, double high, bool follow, struct beats *out);
void beats_free(struct beats *b);

//
// A stretch of beats at one tempo. For beats_find(), and the tests of it.
//

struct beats_run {
	size_t first;
	size_t last;
	double period;
	double time;			// of the first beat, from the line through all of them
};

// Divides beats into runs, in which each beat is within `most` seconds of its place. `runs` has a place for each beat. Returns the number of runs.
size_t beats_divide(const double *times, size_t count, double most, struct beats_run *runs);
