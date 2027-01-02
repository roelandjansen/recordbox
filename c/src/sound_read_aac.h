#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "aac.h"
#include "sound_read_mp4.h"

//
// AAC, in MP4 files (.m4a) and on its own (.aac). Only for sound_read.c.
//

struct aac_file {
	uint32_t rate;
	unsigned channels;
	//
	// A file with nothing but AAC: all of it, and how far it was read. `data` is NULL for MP4.
	//
	const uint8_t *data;
	size_t len;
	size_t at;
	struct aac *decoder;
	size_t damaged;
};

// Whether an MP4 file has such a track, as its first one with sound
bool aac_look_mp4(struct aac_file *f, const struct mp4 *m);

// Whether `data` has nothing but AAC. `part` when that is only the start of the file.
bool aac_look(struct aac_file *f, bool part);

bool aac_open(struct aac_file *f);

// The next AAC_BLOCK frames go to `decoder`. False at the end. A damaged block is silent.
bool aac_next(struct aac_file *f, struct mp4 *m, int fd);
