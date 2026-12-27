#pragma once

#include <stddef.h>
#include <stdint.h>

//
// The waveform that the app shows: 150 columns for each second.
//

#define WAVEFORM_RATE 150

struct waveform_column {
	//
	// Of all sound, and of the sound below 200 Hz, between, and above 2500 Hz
	//
	uint8_t peak[4];		// 255 is full scale
	uint8_t mean[4];		// the root of the mean square; 255 is half of full scale
};

// How many columns `count` samples give. The last one can have fewer samples.
size_t waveform_columns(size_t count, double rate);

// Fills all columns, from one channel.
void waveform_make(const float *samples, size_t count, double rate, struct waveform_column *out);
