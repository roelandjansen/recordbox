#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// The library on the computer: a database of SQLite, opened with db_open() (database_file.h). All this only
// reads.
//

struct sqlite3;
struct sqlite3_stmt;

//
// Rows. A function that gives a sqlite3_stmt starts a list, or gives NULL on an error, for which
// sqlite3_errmsg() has the text. A db_next_ function reads its next row, until it gives something else
// than DB_ROW. The texts in a row are there until the next one is read. db_end() frees the list, also when
// it is NULL.
//

enum db_step {
	DB_ERROR = -1,
	DB_END = 0,
	DB_ROW = 1,
};

void db_end(struct sqlite3_stmt *rows);

//
// Tracks
//

enum db_track_text {
	DB_PATH = 0,
	DB_TITLE,
	DB_ARTIST,
	DB_ALBUM,
	DB_ALBUM_ARTIST,
	DB_GENRE,
	DB_LABEL,
	DB_REMIXER,
	DB_ORIGINAL_ARTIST,
	DB_COMPOSER,
	DB_LYRICIST,
	DB_MIX_NAME,
	DB_COMMENT,
	DB_GROUPING,
	DB_MESSAGE,
	DB_RELEASE_DATE,
	DB_FILE_TYPE,
	DB_DATE_ADDED,
	DB_DATE_CREATED,
	DB_ARTWORK,
	DB_KEY_TEXT,		// the key as the file or another library spelled it
	DB_TRACK_TEXTS,
};

// A number that does not fit is 0.
struct db_track {
	int64_t id;
	struct text texts[DB_TRACK_TEXTS];
	//
	// The file
	//
	int64_t file_size;
	int64_t raw_samples;
	double duration;		// s
	uint32_t sample_rate;
	uint32_t bitrate;
	uint32_t bit_depth;
	//
	// Tags, and what the user gave
	//
	int32_t year;
	int32_t track_no;
	int32_t disc_no;
	uint32_t play_count;
	uint8_t rating;
	uint8_t color;
	bool autoload;
	//
	// Analysis
	//
	uint8_t analyzed;		// 0: no, 1: yes, 2: failed, 3: waiting
	bool grid_locked;
	bool key_manual;		// chosen by the user
	int32_t key;			// -1 without one
	double bpm;
	double gain;			// dB; NaN when it could not be measured
};

struct sqlite3_stmt *db_tracks(struct sqlite3 *db);
struct sqlite3_stmt *db_track(struct sqlite3 *db, int64_t id);
enum db_step db_next_track(struct sqlite3_stmt *rows, struct db_track *t);

// The id of the track with this file. False when there is none.
bool db_track_id(struct sqlite3 *db, struct text path, int64_t *id);

//
// Cues
//

struct db_cue {
	int64_t id;
	int64_t track;
	bool hot;
	int32_t slot;			// 0 to 7 for A to H; -1 for a memory cue
	double start;			// s
	double end;				// NaN when it is no loop
	struct text comment;
	uint8_t color;
	bool active_loop;
};

struct sqlite3_stmt *db_cues(struct sqlite3 *db, int64_t track);

// Those of all tracks: by track, and then by slot.
struct sqlite3_stmt *db_hot_cues(struct sqlite3 *db);

enum db_step db_next_cue(struct sqlite3_stmt *rows, struct db_cue *c);

//
// Playlists, tags, histories, and tracks that were removed
//

struct db_playlist {
	int64_t id;
	int64_t parent;
	int64_t seq;
	int64_t kind;			// 0: playlist, 1: folder, 2: smart playlist
	struct text name;
	struct text smart;		// the rule as JSON; empty without one
};

struct sqlite3_stmt *db_playlists(struct sqlite3 *db);
enum db_step db_next_playlist(struct sqlite3_stmt *rows, struct db_playlist *p);

struct db_tag {
	int64_t id;
	int64_t parent;			// the tag it belongs to; 0 for a category
	int64_t seq;
	struct text name;
};

struct sqlite3_stmt *db_tags(struct sqlite3 *db);
enum db_step db_next_tag(struct sqlite3_stmt *rows, struct db_tag *t);

struct db_history {
	int64_t id;
	int64_t count;			// of its tracks
	struct text name;
	struct text date;
};

// The latest is the first.
struct sqlite3_stmt *db_histories(struct sqlite3 *db);
enum db_step db_next_history(struct sqlite3_stmt *rows, struct db_history *h);

struct db_removed {
	int64_t id;
	int64_t time;			// s since 1970
	struct text title;
	struct text artist;
	struct text path;
};

// The latest is the first.
struct sqlite3_stmt *db_removed(struct sqlite3 *db);
enum db_step db_next_removed(struct sqlite3_stmt *rows, struct db_removed *r);

//
// Rows of whole numbers
//

enum db_numbers {
	DB_PLAYLIST_TRACKS = 0,		// track; of a playlist, in its order
	DB_PLAYLISTS_WITH,			// playlist; those with a track
	DB_HISTORY_TRACKS,			// track; of a history, in its order
	DB_PLAYLIST_COUNTS,			// playlist, number of tracks
	DB_CUE_COUNTS,				// track, hot cues, memory cues
	DB_TRACK_TAGS,				// track, tag
	DB_TAG_LIST,				// track; in the order of the list
	DB_MATCHES,					// track, another that goes well with it
	DB_FILE_STAMPS,				// track, size of its file, and time it was changed
	DB_PLACES,					// playlist, and the number of tracks before it; for each place of a track
	DB_TAGS_OF,					// tag; those of a track
	DB_WITH_WAVE,				// track; those with a stored waveform
	DB_WITH_VOCALS,				// track; those with stored vocals
	DB_RENDERED,				// track; those made by rendering an edit or stems
	DB_STEMS,					// track; those made from the stems of another
	DB_CENSOR_STATE,			// 1 when it is on, effect; of a track, and nothing when it never was set
	DB_SAMPLER_COUNTS,			// sampler list, number of samples; -1 for all samples
	DB_SAMPLE_MODES,			// track, mode of the sample made from it (database_sampler.h)
	DB_SAMPLE_MODE,				// mode of the sample made from a track
	DB_NUMBER_LISTS,
};

// `id` is for the lists of a playlist, history or track, and not used by the others.
struct sqlite3_stmt *db_numbers(struct sqlite3 *db, enum db_numbers list, int64_t id);

// Reads the first `count` numbers of a row.
enum db_step db_next_numbers(struct sqlite3_stmt *rows, int64_t *numbers, size_t count);

//
// One value. False when it is not there, or cannot be read.
//

enum db_value {
	DB_GRID = 0,			// JSON
	DB_WAVE,
	DB_VOCAL,
	DB_XML_EXTRA,			// JSON
	DB_REMOVED,				// JSON; of a removed track, by its own id
	DB_VALUES,
};

bool db_value(struct sqlite3 *db, enum db_value kind, int64_t track, struct buf *out);
bool db_has_wave(struct sqlite3 *db, int64_t track);
bool db_peak(struct sqlite3 *db, int64_t track, double *peak);
bool db_setting(struct sqlite3 *db, struct text key, struct buf *out);

// The small waveforms of all tracks.
struct sqlite3_stmt *db_previews(struct sqlite3 *db);
enum db_step db_next_preview(struct sqlite3_stmt *rows, int64_t *track, struct text *bytes);
