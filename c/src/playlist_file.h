#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// Files with one playlist, as other programs read and write them
//

enum playlist_format {
	PLAYLIST_NONE = -1,
	PLAYLIST_M3U,				// .m3u or .m3u8
	PLAYLIST_PLS,
	PLAYLIST_TXT,				// of rekordbox: a table with tabs between the columns, as UTF-16
};

struct playlist_entry {
	struct text path;
	struct text title;
	struct text artist;
	struct text album;
	struct text genre;
	struct text key;
	struct text date_added;
	double bpm;
	double duration;			// s
	uint8_t rating;				// 0 to 5
};

// By the end of its name.
enum playlist_format playlist_format_of(struct text path);

void playlist_write(struct buf *out, enum playlist_format format, const struct playlist_entry *entries, size_t count);

struct playlist {
	const struct playlist_entry *entries;
	size_t count;
	struct buf memory;
	struct buf text;
	struct buf paths;
};

// Reads a file that is in the folder `folder`. A format without paths gives entries with an empty one. False without
// memory. `p` must be zeroed, and freed in any case.
bool playlist_read(struct playlist *p, enum playlist_format format, const void *data, size_t len, struct text folder);
void playlist_free(struct playlist *p);

// The name of a playlist as one for a file, which every file system can have.
void playlist_file_name(struct buf *out, struct text name);
