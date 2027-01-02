#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// Listening to a track from the list of tracks: a part of it at a time, for the sound card.
//

struct preview {
	const float *samples;		// left and right after each other
	size_t frames;
	uint32_t rate;				// of the samples, in a second
	double at;					// in frames; goes on with what was played
	float gain;
	bool playing;				// false from the end of the track on
};

// Fills `out`, for a sound card with this many channels and frames in a second. Silence when nothing is playing.
void preview_fill(struct preview *p, float *out, size_t len, size_t channels, uint32_t rate);
