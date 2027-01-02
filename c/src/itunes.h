#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"
#include "xml.h"

//
// The library of iTunes or Music, as it writes it ("iTunes Library.xml"): the tracks with a file, and the playlists that
// were made by the user. Those of the program itself (Music, Films, Downloaded) are left out.
//

struct itunes_track {
	struct text path;
	struct text title;
	struct text artist;
	struct text album;
	struct text genre;
	struct text composer;
	struct text grouping;
	struct text comments;
	int64_t bpm;
	int64_t ms;
	int64_t year;
	uint8_t rating;				// 0 to 5
};

struct itunes_list {
	struct text name;
	bool folder;
	int64_t parent;				// the number of its folder, which can be behind it; -1 at the top
	const size_t *tracks;		// numbers from 0
	size_t count;
};

struct itunes {
	const struct itunes_track *tracks;
	size_t track_count;
	const struct itunes_list *lists;
	size_t list_count;
	struct xml xml;
	struct buf memory[4];
};

// False when it can not be read; `error` tells why. `l` must be zeroed, and freed in any case.
bool itunes_read(struct text xml, struct itunes *l, struct buf *error);
void itunes_free(struct itunes *l);
