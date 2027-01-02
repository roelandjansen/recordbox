#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// Apple Lossless in MP4 files. Only for sound_read.c.
//

#define ALAC_BLOCK_MAX 65536

struct alac {
	uint8_t *moov;				// the part of the file that describes it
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
	// Where the blocks are: how many follow each other in which chunk, where the chunks begin, and how long each block is
	//
	const uint8_t *runs;
	const uint8_t *chunks;
	const uint8_t *sizes;
	uint32_t run_count;
	uint32_t chunk_count;
	uint32_t size_count;
	uint32_t size;				// of all blocks, if not 0
	bool wide;				// 64 bits for the place of a chunk
	//
	// The next block
	//
	uint32_t chunk;
	uint32_t run;
	uint32_t in_chunk;
	uint32_t index;
	uint64_t at;
	//
	// Sound: ALAC_BLOCK_MAX for each channel
	//
	int32_t *samples;
	int32_t *rest;
	size_t damaged;
};

// Whether a file has such a track, as its first one with sound. `damaged` when it has, but makes no sense.
bool alac_find(struct alac *a, int fd, uint64_t size, bool *damaged);

// Room for the sound
bool alac_begin(struct alac *a);

// The next block: how many frames, 0 at the end. A damaged one is silent.
size_t alac_next(struct alac *a, int fd);

void alac_free(struct alac *a);
