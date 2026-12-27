#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// What the network for the key looks at: the spectrum that the released MusicalKeyCNN computes
// (github.com/a1ex90/MusicalKeyCNN), with 24 bands to an octave from 65 Hz on, and 5 columns a second.
//

#define KEY_RATE 44100
#define KEY_BANDS 105

// More bands at each end of the wide spectrum: half an octave.
#define KEY_MARGIN 12

struct key_samples {
	float *data;
	size_t count;
};

void key_samples_free(struct key_samples *s);

// One channel at 44.1 kHz, of `count` samples for each of `channels`, interleaved. A rate of 0 is taken as 44.1 kHz.
// False without memory.
bool key_mono(const float *samples, size_t count, unsigned channels, uint32_t rate, struct key_samples *out);

// The filters. They are only read once they are made, so threads can share them.
struct key_filters;

struct key_filters *key_filters_new(void);
void key_filters_free(struct key_filters *f);

struct key_spectrum {
	float *data;			// one band after the other, from low to high
	size_t bands;
	size_t frames;			// columns
};

void key_spectrum_free(struct key_spectrum *s);

// From what key_mono() gives. False when it is too short for one column, or without memory.
bool key_spectrum(const struct key_filters *f, const float *mono, size_t count, bool wide, struct key_spectrum *out);

// The same, but uses the memory of the samples for its work.
bool key_spectrum_from(const struct key_filters *f, struct key_samples *mono, bool wide, struct key_spectrum *out);
