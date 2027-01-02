#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "vorbis.h"

//
// Vorbis in Ogg files. Only for sound_read.c.
//

struct ogg_file {
	const uint8_t *data;			// all of the file
	size_t len;
	size_t at;				// the next page
	uint32_t serial;			// which of the things in the file is the sound
	uint32_t number;			// of the next page
	bool begun;
	bool lost;				// pages are missing before this one
	//
	// The page: how long its pieces are, and where the next one is. A packet has pieces of 255 bytes and a shorter one.
	//
	const uint8_t *lens;
	unsigned pieces;
	unsigned piece;
	size_t place;
	uint64_t end;				// frames up to the end of this page, by what the file says
	//
	// The packet
	//
	uint8_t *packet;
	size_t packet_len;
	size_t room;
	bool ready;				// it is the next one
	//
	// Sound
	//
	struct vorbis *decoder;
	int64_t first;				// what the file calls the first frame
	uint64_t done;				// frames that came out so far
	uint64_t frames;			// that there should be; 0 when that is not known
	size_t damaged;
};

// Whether `data` has Vorbis that can be read, in Ogg. Gets everything ready for ogg_next().
bool ogg_open(struct ogg_file *f);

// The next frames go to `decoder`: how many. `gap` is how many silent ones come first, for what is missing. At the end
// both are 0.
size_t ogg_next(struct ogg_file *f, uint64_t *gap);

void ogg_close(struct ogg_file *f);
