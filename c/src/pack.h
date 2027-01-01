#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// Packs of samples: a zip file with
//
//   sampler_pack.xml  the samples, and the lists and folders that they are in
//   <folder>/<file>   the samples
//   Anlz/<id>.DAT     the beat grids of some of them, as an analysis file of a player
//

struct pack_track {
	int64_t id;
	int64_t mode;
	double bpm;
	bool has_bpm;
	struct text location;		// in the pack
	struct text grid;			// that analysis file; empty without one
};

struct pack_list {
	struct text name;
	int64_t attr;				// 2: a list, 3: a folder
	int64_t seq;
	int64_t parent;				// the number of the list that it is in, or -1
};

struct pack_member {
	size_t list;
	int64_t track;				// its id
};

struct pack {
	const struct pack_track *tracks;
	size_t track_count;
	const struct pack_list *lists;
	size_t list_count;
	const struct pack_member *members;	// in their order
	size_t member_count;
	struct buf folder;			// where the samples are
	struct buf texts;
	struct buf grids;
	struct buf memory[3];
};

void pack_free(struct pack *p);

// Reads the XML. It does not have to be right as a whole: rekordbox's own pack ends with another name than it begins
// with. `p` must be zeroed, and freed in any case. False without memory.
bool pack_read_list(struct text xml, struct pack *p);

// Takes the samples that are in the list out of a pack; those that the pack does not have are not in `p` either.
// `p` as above.
//
// With `own_folder` they get a new folder in `to`, with the name of the pack; nothing is left of it when it fails.
// Else `to` is that folder, which can be there with samples in it: only .wav files that it misses are added. A file
// that is there and was changed stays as it is, and its track has no grid.
bool pack_unpack(struct text archive, struct text to, bool own_folder, struct pack *p, struct buf *error);

// The path of a sample in such a folder. False when there is no file, or when there is a link on the way to it.
bool pack_sample_path(struct text folder, struct text location, struct buf *path);
