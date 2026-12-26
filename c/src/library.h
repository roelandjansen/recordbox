#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "pdb.h"
#include "text.h"

//
// The library on a drive: what export.pdb says about tracks, playlists and histories, and
// exportExt.pdb about My Tags.
//
// All texts and lists belong to the library and live until library_free(). Once an allocation
// fails, `failed` stays set, later calls do nothing, and library_write() reports it. A zeroed
// struct is an empty library.
//

// The fixed part of a track row, and the texts behind it.
#define TRACK_HEAD 0x5c
#define TRACK_TEXTS 21

#define TRACK_COLORS 8

// Tables that are copied page by page; the last one gets a row at every export.
#define LIBRARY_KEPT_TABLES { 9, 10, 14, 15, PDB_HISTORY }

// The same for My Tags, and the number of tables in exportExt.pdb.
#define LIBRARY_KEPT_TAG_TABLES { 0, 1, 2, 5, 6, 8 }
#define LIBRARY_TAG_TABLES 9

struct lib_track {
	uint32_t id;

	//
	// Names shared between tracks
	//
	struct text artist;
	struct text album;
	struct text album_artist;	// empty: the artist
	struct text genre;
	struct text label;
	struct text remixer;
	struct text original_artist;
	struct text composer;
	struct text key;

	//
	// Texts of the track itself
	//
	struct text title;
	struct text mix_name;
	struct text comment;
	struct text message;
	struct text lyricist;
	struct text date_added;		// 2024-12-31
	struct text release_date;
	struct text analyze_date;

	//
	// Files, as paths on the drive
	//
	struct text file_path;
	struct text analyze_path;
	struct text artwork_path;

	//
	// Numbers
	//
	uint32_t track_no;
	uint32_t bpm100;
	uint32_t bitrate;
	uint32_t sample_rate;
	uint32_t file_size;
	uint16_t disc_no;
	uint16_t year;
	uint16_t duration;		// seconds
	uint16_t sample_depth;
	uint16_t file_type;
	uint16_t play_count;
	uint8_t rating;
	uint8_t color;
	bool autoload;			// load the hot cues with the track

	//
	// My Tags, by id
	//
	uint32_t *tags;
	size_t tag_count;

	//
	// The row as it was read from a drive, for the fields that are not understood
	//
	bool from_drive;
	uint8_t drive_head[TRACK_HEAD];
	struct text drive_texts[TRACK_TEXTS];
};

// A playlist or a folder.
struct lib_node {
	uint32_t id;
	uint32_t parent;		// 0: the top
	uint32_t seq;
	bool folder;
	struct text name;

	//
	// Track ids, in order
	//
	uint32_t *entries;
	size_t entry_count;
};

struct lib_history {
	uint32_t id;
	struct text name;

	//
	// Track ids, in order
	//
	uint32_t *entries;
	size_t entry_count;
};

// A My Tag, or a category of them. Ids are unique among both, and not 0.
struct lib_tag {
	uint32_t id;
	uint32_t parent;		// the category; 0 for a category
	uint32_t pos;			// order within the category
	bool category;
	struct text name;
};

// Browse categories and sort options a player offers, in order, by column id. Ids that do not
// exist are skipped; the ones a player always has are added.
struct lib_browse {
	const uint16_t *categories;
	size_t category_count;
	const uint16_t *sorts;
	size_t sort_count;
};

struct lib_block;

struct library {
	//
	// Contents. Track ids are unique; the order of the tracks does not matter.
	//
	struct lib_track *tracks;
	size_t track_count;
	struct lib_node *nodes;
	size_t node_count;
	struct lib_history *histories;
	size_t history_count;
	struct lib_tag *tags;
	size_t tag_count;

	//
	// Settings of the drive
	//
	struct text device_name;
	bool has_color_names;		// false: Pink, Red, ... Purple
	struct text color_names[TRACK_COLORS];
	bool has_browse;		// false: the original's menus
	struct lib_browse browse;

	//
	// Data pages of the tables that are not understood, and of the synchronisation history,
	// by table type
	//
	struct buf pages[PDB_HISTORY + 1];

	//
	// The same for exportExt.pdb
	//
	struct buf tag_pages[LIBRARY_TAG_TABLES];

	//
	// Memory
	//
	struct lib_block *blocks;
	bool failed;
};

//
// Building a library
//

void library_free(struct library *lib);

// Copies a text into the library.
struct text library_text(struct library *lib, const void *s, size_t len);

// Two texts next to each other, with a NUL behind them that does not count.
struct text library_join(struct library *lib, struct text a, struct text b);

// A zeroed list of ids.
uint32_t *library_ids(struct library *lib, size_t count);

// Append a zeroed item and return it, or NULL without memory. The pointer is valid until the
// next item of that kind is added.
struct lib_track *library_add_track(struct library *lib);
struct lib_node *library_add_node(struct library *lib);
struct lib_history *library_add_history(struct library *lib);
struct lib_tag *library_add_tag(struct library *lib);

// The track with this id, or NULL. The tracks must be sorted by id, as library_read() leaves them.
struct lib_track *library_find_track(const struct library *lib, uint32_t id);

//
// Changing a library
//

// Sorts ids and leaves each once. Returns how many there are.
size_t library_sort_ids(uint32_t *ids, size_t count);

// Removes playlists and folders with everything in them. Returns the ids of the tracks that
// were in them, sorted, each once.
uint32_t *library_remove_nodes(struct library *lib, const uint32_t *ids, size_t count, size_t *track_count);

// Keeps only the ids of tracks that are in no playlist. Returns how many there are.
size_t library_unused_tracks(struct library *lib, uint32_t *ids, size_t count);

// Removes tracks, also from the playlists and histories. The ids must be sorted. Returns how
// many tracks there were.
size_t library_remove_tracks(struct library *lib, const uint32_t *ids, size_t count);

// Returns how many histories there were.
size_t library_remove_histories(struct library *lib, const uint32_t *ids, size_t count);

//
// Files
//

// Reads export.pdb into an empty library. Its tracks come out sorted by id. A damaged database
// is an error; the library must be freed in any case.
enum pdb_status library_read(struct library *lib, const uint8_t *data, size_t len);

// Appends export.pdb to `out`, which must be empty. `date` is the day of the export, as in
// 2024-12-31.
enum pdb_status library_write(struct buf *out, const struct library *lib, struct text date);

// Reads exportExt.pdb into a library that library_read() has filled.
enum pdb_status library_read_tags(struct library *lib, const uint8_t *data, size_t len);

// Appends exportExt.pdb to `out`, which must be empty.
enum pdb_status library_write_tags(struct buf *out, const struct library *lib);
