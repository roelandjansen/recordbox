#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"

//
// Playing sound through ALSA, which PipeWire and PulseAudio take part in too. This needs the ALSA library.
//
// A name is one of sound_out_names(), or NULL for the one that the system uses. These functions can take long with some
// sound cards, so they are not for the thread of the windows.
//

// The names of what can play, also what is in use, each with a NUL behind it
void sound_out_names(struct buf *out);

#define SOUND_OUT_RATES 6

// What one can do, with the number of channels that it is opened with
struct sound_out_offer {
	uint32_t rate;				// that it is opened with when none is asked for
	uint32_t rates[SOUND_OUT_RATES];	// the usual ones that it has, in their order
	uint32_t rate_count;
	uint32_t channels;
	uint32_t buffer_least;		// in frames
	uint32_t buffer_most;
};

bool sound_out_ask(const char *name, struct sound_out_offer *offer, struct buf *error);

// How it was opened
struct sound_out_form {
	uint32_t rate;
	uint32_t channels;
	uint32_t buffer;			// in frames
	uint32_t bits;				// of a sample; 32 is also for float
};

struct sound_out;

// Opens one, and tells what it can do: some cannot be asked while they are in use. A rate or buffer that it does not have,
// and 0, give its usual one. NULL with an `error` when it does not work.
struct sound_out *sound_out_open(const char *name, uint32_t rate, uint32_t buffer, struct sound_out_form *form, struct sound_out_offer *offer,
	struct buf *error);

// Starts to play. `fill` is called from another thread, each time there is room: for `frames` frames with a number for
// each channel, from -1 to 1.
bool sound_out_start(struct sound_out *o, void (*fill)(void *context, float *out, size_t frames), void *context);

// Whether it stopped working, such as when its plug was pulled. It has to be closed then.
bool sound_out_lost(const struct sound_out *o);

// How often the sound was not ready in time
uint32_t sound_out_late(const struct sound_out *o);

// `fill` is not called any more when this returns. NULL does nothing.
void sound_out_close(struct sound_out *o);

//
// For the tests
//

enum sound_out_sample {
	SOUND_OUT_FLOAT,
	SOUND_OUT_16,
	SOUND_OUT_32,
	SOUND_OUT_24,				// in 4 bytes
	SOUND_OUT_24_PACKED,		// in 3 bytes
	SOUND_OUT_SAMPLES,
};

size_t sound_out_bytes(enum sound_out_sample kind);

// Each number as a sample. Those beyond -1 and 1 are cut off, but for float.
void sound_out_convert(enum sound_out_sample kind, const float *from, size_t count, uint8_t *to);
