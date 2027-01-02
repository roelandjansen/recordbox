#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sound_read_mp4.h"

//
// Apple Lossless in MP4 files. Only for sound_read.c.
//

#define ALAC_BLOCK_MAX 65536

struct alac {
	uint32_t rate;
	uint16_t channels;
	uint16_t bits;
	uint64_t frames;
	//
	// What the encoder chose
	//
	uint32_t block;				// frames in all blocks but the last
	unsigned mean;
	unsigned change;
	unsigned most;
	//
	// Sound: ALAC_BLOCK_MAX for each channel
	//
	int32_t *samples;
	int32_t *rest;
	size_t damaged;
};

// Whether a file has such a track, as its first one with sound. `damaged` when it has, but makes no sense.
bool alac_look(struct alac *a, const struct mp4 *m, bool *damaged);

// Room for the sound
bool alac_begin(struct alac *a);

// The sound of a block: how many frames. A damaged one is silent; `data` can be NULL for such a one.
uint32_t alac_read(struct alac *a, const uint8_t *data, size_t len);

void alac_free(struct alac *a);
