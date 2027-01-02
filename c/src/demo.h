#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// The demo loops: made once, so that a new library has something to play, analyse and export.
//

struct demo_loop {
	const char *name;
	double tempo;
	int root;					// 0 is C, 1 is C#
	bool minor;
	bool breaks;				// with a kick in the quiet part too
	size_t bars;
};

// NULL from the last one on.
const struct demo_loop *demo_loop(size_t number);

// How many frames it has, with a second at the end
size_t demo_frames(const struct demo_loop *d, uint32_t rate);

// Makes its sound: one channel, loudest just below 1. `out` has room for the frames.
void demo_make(const struct demo_loop *d, uint32_t rate, float *out);
