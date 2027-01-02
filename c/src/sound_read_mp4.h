#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// Where the sound is in MP4 files (.m4a). Only for the files with "sound_read" in their name.
//

// A piece of what describes the file
struct mp4_part {
	const uint8_t *at;
	size_t len;
};

struct mp4 {
	uint8_t *moov;				// the part of the file that describes it
	//
	// The first track with sound
	//
	struct mp4_part entry;			// how its sound is written down; 4 bytes before it is the name of that
	bool timed;
	uint32_t scale;				// how many parts a second has in `length`
	uint64_t length;			// 0 when it is not known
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
	uint8_t *packet;
	size_t room;
};

// The first part with this name among those in `in`
struct mp4_part mp4_part(struct mp4_part in, const char *name);

// What is inside the entry of the track, and the part with this name there: also where QuickTime puts it
struct mp4_part mp4_setting(const struct mp4 *m, const char *name);

// False when there is no track with sound, or one that is not written down in the usual way.
bool mp4_find(struct mp4 *m, int fd, uint64_t size);

bool mp4_is(const struct mp4 *m, const char *name);

// How long it is; 0 when that is not known
uint64_t mp4_frames(const struct mp4 *m, uint32_t rate);

// The next block. False at the end. `data` is NULL for one that cannot be right.
bool mp4_next(struct mp4 *m, int fd, const uint8_t **data, size_t *len);

void mp4_free(struct mp4 *m);
