#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// Reading the sound in files: WAV, AIFF, FLAC, Apple Lossless, MP3, AAC and Vorbis
//

enum sound_kind {
	SOUND_OTHER,				// not one of these, or with something in it that cannot be read here
	SOUND_WAV,
	SOUND_AIFF,
	SOUND_FLAC,
	SOUND_ALAC,				// in an MP4 file, with one or two channels
	SOUND_MP3,				// (Here and for the next ones `bits` is 0.)
	SOUND_AAC,				// in an MP4 file or on its own, with one or two channels
	SOUND_VORBIS,				// in an Ogg file
};

struct sound_info {
	enum sound_kind kind;
	uint32_t rate;
	uint16_t channels;
	uint16_t bits;
	uint64_t frames;			// that the file says it has; 0 when it does not
};

struct sound_reader;

// Looks at a file. NULL when that went well, also for another kind of file; else what is wrong with it, for people.
const char *sound_probe(const char *path, struct sound_info *info);

// The same, and opens it. `reader` becomes NULL for another kind of file.
const char *sound_open(const char *path, struct sound_info *info, struct sound_reader **reader);

// The next frames, as left and right from -1 to 1; other channels are mixed into these. How many; 0 at the end. What is
// damaged is silent, so the rest stays in its place.
size_t sound_take(struct sound_reader *r, float *out, size_t room);

// How many parts were damaged so far
size_t sound_damaged(const struct sound_reader *r);

void sound_close(struct sound_reader *r);
