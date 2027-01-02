#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// The blocks of a FLAC file. Only for sound_read.c.
//

#define FLAC_CHANNELS 8
#define FLAC_BLOCK_MAX 65536

struct flac {
	const uint8_t *data;			// the whole file
	size_t len;
	size_t at;				// where the next block begins
	uint16_t channels;
	uint16_t bits;
	uint32_t block;				// how long all blocks but the last are
	uint64_t total;				// frames in the file; 0 when that is not known
	uint64_t done;				// frames that came so far
	size_t damaged;
	bool damage;				// the last block that did not work is not only cut off
	int32_t *samples;			// FLAC_BLOCK_MAX for each channel
};

// Finds the next block that is not damaged. Before its `frames` come `*gap` that got lost. 0 at the end.
size_t flac_next(struct flac *f, uint64_t *gap, unsigned *bits);
