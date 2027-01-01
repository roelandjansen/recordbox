#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"
#include "xml.h"

//
// The file with a whole collection that programs for DJs exchange (rekordbox.xml): tracks with their beat grid and
// cues, and playlists.
//

//
// Reading
//

enum collection_kind {
	COLLECTION_TRACK = 0,		// what it has follows: the next five
	COLLECTION_TEMPO,
	COLLECTION_MARK,			// a cue or a loop
	COLLECTION_OTHER,			// another element, also a mark of another type
	COLLECTION_RAW,				// another one with something in it: `text` is all of it, as it is written
	COLLECTION_NODE,			// a playlist or a folder
	COLLECTION_KEY,				// a track in a playlist: `text`
};

struct collection_item {
	uint32_t kind;
	int64_t parent;				// the number of its track, or of the playlist or folder that it is in; -1: none
	struct text text;			// the name of the element, if nothing else is said above
	size_t first;				// its attributes in the list, in their order
	size_t count;
};

struct collection {
	const struct collection_item *items;	// in the order of the file
	size_t item_count;
	const struct xml_attribute *attributes;
	size_t attribute_count;
	size_t wrong;				// attributes that were wrong; see xml_read_attributes()
	struct text entries;		// how many tracks it says that it has
	struct xml xml;
	struct buf memory[2];
};

// False when it is no right XML, or is cut off: `error` then tells why. `c` must be zeroed, and freed in any case.
bool collection_read(struct text text, struct collection *c, struct buf *error);
void collection_free(struct collection *c);

// The path of a file from "file://localhost/Music/a%20b.mp3".
void collection_read_location(struct buf *out, struct text location);

//
// Writing: start, the tracks, the playlists, end
//

void collection_write_location(struct buf *out, struct text path);

void collection_write_start(struct buf *out, size_t tracks);

// What is in the track comes between these two.
void collection_write_track(struct buf *out, struct text id, const struct xml_attribute *attributes, size_t count);
void collection_write_track_end(struct buf *out);

void collection_write_element(struct buf *out, struct text name, const struct xml_attribute *attributes, size_t count);
void collection_write_raw(struct buf *out, struct text written);
void collection_write_tempo(struct buf *out, uint32_t ms, uint16_t bpm100, uint16_t beat);

struct collection_mark {
	struct text name;
	double start;				// s
	double end;
	int32_t number;				// 0 to 7: a hot cue, -1: a memory cue
	bool loop;
	bool colored;
	uint8_t color[3];			// red, green, blue
};

void collection_write_mark(struct buf *out, const struct collection_mark *m);

// What is in the folder that has all of them has depth 0.
void collection_write_playlists(struct buf *out, size_t count);
void collection_write_folder(struct buf *out, size_t depth, struct text name, size_t count);
void collection_write_list(struct buf *out, size_t depth, struct text name, size_t count);
void collection_write_key(struct buf *out, size_t depth, struct text key);
void collection_write_node_end(struct buf *out, size_t depth);

void collection_write_end(struct buf *out);
