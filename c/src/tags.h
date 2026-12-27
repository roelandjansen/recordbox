#pragma once

#include <stdbool.h>
#include <stdint.h>

#include "buf.h"

//
// What a music file says about itself: its tags, the first picture in them, and its sound.
//

enum tag_text {
	TAG_TITLE = 0,
	TAG_ARTIST,
	TAG_ALBUM,
	TAG_GENRE,
	TAG_COMMENT,
	TAG_ALBUM_ARTIST,
	TAG_LABEL,
	TAG_REMIXER,
	TAG_ORIGINAL_ARTIST,
	TAG_COMPOSER,
	TAG_LYRICIST,
	TAG_GROUPING,
	TAG_MIX_NAME,
	TAG_DATE,		// as in the file, for example 2024 or 2024-05-31
	TAG_BPM,
	TAG_KEY,
	TAG_YEAR,		// from here on also as a number
	TAG_TRACK,
	TAG_DISC,
	TAG_TEXTS,
};

struct tags {
	//
	// Texts, in UTF-8; empty when the file does not have them
	//
	struct buf texts[TAG_TEXTS];
	uint32_t found;			// a bit for each text that is there, also for an empty one
	//
	// Numbers, 0 when unknown. The year is from the date if there is no year.
	//
	uint32_t year;
	uint32_t track;
	uint32_t disc;
	//
	// The first picture
	//
	struct buf picture;
	bool has_picture;
	bool png;				// else JPEG, or a kind that is not known
	//
	// The sound; 0 when unknown
	//
	uint64_t duration_ms;
	uint32_t sample_rate;
	uint32_t bitrate;		// kbit/s
	uint32_t bit_depth;
};

// Reads a file; the extension says what kind it is: MP3, AAC, FLAC, OGG, MP4, WAV or AIFF. Tags that are
// damaged give what can still be read. False when it is not such a file, cannot be read, or there is
// no memory. The caller frees `tags` in any case.
bool tags_load(struct tags *tags, const char *path);

void tags_free(struct tags *tags);
