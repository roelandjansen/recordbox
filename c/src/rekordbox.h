#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "database.h"
#include "text.h"

//
// The library of rekordbox (master.db): copying it, and reading the copy. Nothing is ever written in its own files.
//

struct sqlite3;
struct sqlite3_stmt;

// Copies master.db and its -wal from the folder `from` to the folder `to`, which has to be there, and takes the place
// of an earlier copy. rekordbox can be running: when it changes them meanwhile, this tries again a few times.
// False on an error; `error` then gets the text of it, unless it is NULL.
bool rb_copy_library(struct text from, struct text to, struct buf *error);

//
// Reading what db_open_rekordbox() opened. What was deleted in rekordbox is left out.
//
// As in database.h: a list is NULL on an error, each rb_next_...() gives a row with texts that are there until the
// next one, and db_end() ends it. rekordbox numbers everything with texts.
//

struct rb_track {
	//
	// Texts, which are empty when the library has no such column
	//
	struct text id;
	struct text path;
	struct text title;
	struct text artist;
	struct text album;
	struct text genre;
	struct text label;
	struct text remixer;
	struct text original_artist;
	struct text composer;
	struct text lyricist;
	struct text comment;
	struct text release_date;
	struct text key;
	struct text date_added;
	struct text date_created;

	//
	// Files of rekordbox, in its folder "share"
	//
	struct text image;
	struct text analysis;			// the .DAT file

	//
	// When the track and its analysis were changed
	//
	struct text changed;
	struct text analysis_changed;

	//
	// Numbers, which are 0 when they are not known
	//
	int64_t file_size;
	double duration;				// s
	double bpm;
	int32_t year;
	int32_t track_no;
	int32_t disc_no;
	uint32_t sample_rate;
	uint32_t bitrate;
	uint32_t bit_depth;
	uint32_t play_count;
	uint8_t rating;					// 0 to 5
	uint8_t color;					// 0 to 8
	bool autoload;					// its hot cues are loaded with it
};

struct sqlite3_stmt *rb_tracks(struct sqlite3 *db);
enum db_step rb_next_track(struct sqlite3_stmt *rows, struct rb_track *t);

struct rb_cue {
	struct text track;
	struct text comment;
	struct text changed;
	double start;					// s
	double end;						// s; NaN when it is not a loop
	int32_t slot;					// from 0; -1 for a memory cue
	uint8_t color;					// 1 to 64 for a hot cue, 1 to 8 for a memory cue; 0: none was chosen
	bool active_loop;
};

// In the order of their time.
struct sqlite3_stmt *rb_cues(struct sqlite3 *db);
enum db_step rb_next_cue(struct sqlite3_stmt *rows, struct rb_cue *c);

// A key, a My Tag or a category of them, a playlist or a folder, or a history or a folder. `parent` is "root" at the top,
// and empty for a key.
struct rb_node {
	struct text id;
	struct text parent;
	struct text name;
	struct text smart;				// XML with the conditions of an intelligent playlist
	bool folder;					// of playlists or histories
};

// In the order that rekordbox shows them. Without tables of histories there are none.
struct sqlite3_stmt *rb_keys(struct sqlite3 *db);
struct sqlite3_stmt *rb_tags(struct sqlite3 *db);
struct sqlite3_stmt *rb_playlists(struct sqlite3 *db);
struct sqlite3_stmt *rb_histories(struct sqlite3 *db);
enum db_step rb_next_node(struct sqlite3_stmt *rows, struct rb_node *n);

// A track with a tag, or in a playlist or history.
struct rb_member {
	struct text list;
	struct text track;
};

// Those of a playlist or history are in its order, with those of others between them.
struct sqlite3_stmt *rb_tag_tracks(struct sqlite3 *db);
struct sqlite3_stmt *rb_playlist_tracks(struct sqlite3 *db);
struct sqlite3_stmt *rb_history_tracks(struct sqlite3 *db);
enum db_step rb_next_member(struct sqlite3_stmt *rows, struct rb_member *m);
