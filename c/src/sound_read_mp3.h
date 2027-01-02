#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "mp3.h"

//
// The sound of MP3 files. Only for sound_read.c.
//

struct mp3_file {
	const uint8_t *data;			// behind the tags at the start
	size_t len;
	size_t at;
	struct mp3_head first;			// the others have the same channels and rate
	uint64_t frames;			// that the file says it has, or 0
	struct mp3 *decoder;
	size_t damaged;
};

// Finds the first frame with sound. False when this is no MP3 file. `part` is for when `len` is not the end of the file.
bool mp3_find(struct mp3_file *f, bool part);

// The next frame: how many samples each channel has in f->decoder->out; 0 at the end. When `*silent`, it is damaged and
// its sound is silence.
size_t mp3_next(struct mp3_file *f, bool *silent);
