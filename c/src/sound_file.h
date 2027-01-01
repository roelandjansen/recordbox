#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"

//
// Files with sound in them, without loss
//

struct sound {
	const int32_t *samples;		// those of the channels after each other
	size_t count;				// of all channels together
	uint16_t channels;
	uint16_t bits;				// 16 or 24
	uint32_t rate;
};

void sound_wav(struct buf *out, const struct sound *s);
void sound_aiff(struct buf *out, const struct sound *s);

// One or two channels. `level` is from 0 (fast) to 8 (small).
void sound_flac(struct buf *out, const struct sound *s, int level);
