#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "tags.h"
#include "text.h"

//
// Shared by the readers of the kinds of files (tags_*.c)
//

//
// A file, or a part of one that is in memory, read at any place
//

#define SOURCE_WINDOW 65536

struct source {
	int fd;					// -1: all of it is in `data`
	uint64_t size;
	const uint8_t *data;
	uint8_t *window;		// a piece of the file, from `window_at`
	uint64_t window_at;
	size_t window_len;
};

struct source source_memory(const uint8_t *data, size_t len);

// False when not all bytes are there.
bool source_read(struct source *s, uint64_t at, void *out, size_t len);

// The same for numbers. 0 when they are not there.
bool source_u8(struct source *s, uint64_t at, uint8_t *v);
bool source_be32(struct source *s, uint64_t at, uint32_t *v);
bool source_le32(struct source *s, uint64_t at, uint32_t *v);

// Adds bytes to `out`; not more than MAX_PART, so that damage cannot ask for all memory.
#define MAX_PART (64u << 20)

bool source_add(struct source *s, uint64_t at, uint64_t len, struct buf *out);

//
// Filling in the texts
//

// The first text of a kind is the one that counts; later ones are ignored.
void tags_give(struct tags *tags, enum tag_text kind, struct text text);

// Takes the place of an earlier one.
void tags_set(struct tags *tags, enum tag_text kind, struct text text);

void tags_give_picture(struct tags *tags, const uint8_t *data, size_t len, bool png);

// Forgets the texts and the picture, but not what is known about the sound.
void tags_clear(struct tags *tags);

// Moves the texts and the picture of `from` to `tags`, which must have none.
void tags_move(struct tags *tags, struct tags *from);

struct text tags_text(const struct buf *b);

// Without the NULs at the end.
struct text tags_cut(struct text t);

// Up to the first NUL.
struct text tags_first(struct text t);

bool tags_utf8(struct text t);

// Whether the texts are the same but for the letters A to Z.
bool tags_same_key(struct text a, struct text b);

// A whole number, with nothing else around it.
bool tags_number(struct text t, uint32_t *v);

// Is this the MIME type of a PNG file?
bool tags_is_png(struct text mime);

// The name of a genre in the list of ID3v1; empty behind its end.
struct text tags_genre(size_t number);

//
// Tags that are found in several kinds of files. `tags` gets what they have.
//

struct id3_header {
	uint8_t version;		// 2 to 4
	bool unsync;
	uint64_t frames;		// where the frames begin
	uint64_t end;			// the first byte behind the tag
};

// Is there an ID3v2 tag at this place?
bool id3_header_read(struct source *s, uint64_t at, struct id3_header *h);

// The frames of one or more ID3v2 tags. A zeroed struct has none.
struct id3 {
	struct id3_frame *frames;
	size_t count;
	bool found;
	bool failed;
};

void id3_read(struct id3 *id3, struct source *s, const struct id3_header *h);
void id3_give(const struct id3 *id3, struct tags *tags);
void id3_free(struct id3 *id3);

// The ID3v1 tag in the last 128 bytes. False without one.
bool id3_old_read(struct tags *tags, struct source *s);

// The comments of FLAC and OGG files, and a picture block of theirs.
void vorbis_read(struct tags *tags, struct source *s, uint64_t at, uint64_t len);
bool flac_picture(struct tags *tags, const uint8_t *data, size_t len);

struct flac_info {
	uint32_t sample_rate;
	uint32_t bit_depth;
	uint64_t samples;
};

bool flac_info_read(struct flac_info *info, struct source *s, uint64_t at);

//
// The kinds of files. False when it is not one.
//

bool tags_mpeg(struct tags *tags, struct source *s);
bool tags_aac(struct tags *tags, struct source *s);
bool tags_flac(struct tags *tags, struct source *s);
bool tags_ogg(struct tags *tags, struct source *s);
bool tags_mp4(struct tags *tags, struct source *s);
bool tags_wav(struct tags *tags, struct source *s);
bool tags_aiff(struct tags *tags, struct source *s);

// a / b, rounded; 0 when b is 0.
uint64_t tags_divide(uint64_t a, uint64_t b);
