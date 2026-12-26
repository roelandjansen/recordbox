#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "drive.h"
#include "library.h"
#include "records.h"
#include "text.h"

//
// The app's own notes on a drive about the drive itself, in /.Recordbox. A field that is not known is
// left out; a note that is damaged, or has a wrong kind of value, does not count at all.
//

#define NOTES_PROPS "/.Recordbox/props.json"
#define NOTES_SYNC "/.Recordbox/sync.json"
#define NOTES_LINKS "/.Recordbox/nodes.json"

//
// The colour behind the drive in the app: 0 for none, 1 to 8 from pink to purple. The databases have
// no place for it.
//

// 0 without a note.
uint8_t notes_background(const char *root);
bool notes_set_background(const char *root, uint8_t color);

bool notes_background_read(uint8_t *color, const uint8_t *data, size_t len);
void notes_background_write(struct buf *out, uint8_t color);

//
// The playlists of the computer that a drive is kept the same as
//

struct sync_note {
	//
	// What to take
	//
	bool all;			// all playlists, not only those below
	const int64_t *playlists;	// playlists and folders, by their number on the computer
	size_t playlist_count;
	bool cues;			// also the cues of tracks that are on the drive already

	//
	// When, and from where
	//
	bool automatic;			// each time the drive is there
	struct text library;		// which library on the computer
};

// false without a usable note. What was read must be freed in any case.
bool notes_sync(struct sync_note *note, const char *root);
bool notes_set_sync(const char *root, const struct sync_note *note);
void notes_free_sync(struct sync_note *note);

bool notes_sync_read(struct sync_note *note, const uint8_t *data, size_t len);
void notes_sync_write(struct buf *out, const struct sync_note *note);

//
// Which playlist or folder on the drive each one of the computer became. An export writes this.
//

struct node_link {
	int64_t id;			// on the computer
	uint32_t node;			// on the drive
};

// Gives a list to free(), with room for `more` at the end; NULL when there is no memory.
struct node_link *notes_load_links(const struct drive *d, struct library *lib, size_t more, size_t *count);

struct node_link *notes_read_links(const struct records *r, size_t more, size_t *count);

// The same without a drive that is open.
struct node_link *notes_links(const char *root, size_t *count);
