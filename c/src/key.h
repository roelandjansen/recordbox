#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "key_spectrum.h"

//
// The Enhanced key of a track. A network (Korzeniowski and Widmer 2018, "Genre-agnostic key classification with
// convolutional neural networks") looks at the spectrum of the whole track. Its numbers are those of
// MusicalKeyCNN (A. Sommer, MIT licence); its file is not a part of this library.
//

#define KEYS 24

struct key_detector;

// From the bytes of MusicalKeyCNN's keynet.pt, which are not used afterwards. NULL on an error; `error` then gets
// the text of it, unless it is NULL. Threads can share a detector.
struct key_detector *key_detector_new(const uint8_t *model, size_t len, struct buf *error);
void key_detector_free(struct key_detector *d);

struct key_answer {
	int32_t key;			// 0 to 11 for 1A to 12A, 12 to 23 for 1B to 12B
	float sure;				// how likely it is, from 0 to 1
	//
	// The same from the track in all 12 keys, when that was asked for
	//
	bool checked;
	int32_t checked_key;
	float checked_sure;
};

// `count` samples for each of `channels`, interleaved. False when it is too short (1.8 s), or without memory.
bool key_detect(const struct key_detector *d, const float *samples, size_t count, unsigned channels, uint32_t rate, bool check, struct key_answer *out);

//
// The steps of it
//

const struct key_filters *key_detector_filters(const struct key_detector *d);

// How likely each key is, from KEY_BANDS bands. False with fewer than 8 frames, or without memory.
bool key_likelihoods(const struct key_detector *d, const float *spectrum, size_t frames, double out[KEYS]);
