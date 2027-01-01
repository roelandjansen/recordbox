#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "database.h"
#include "text.h"

//
// Changes to the library on the computer. The database is as in database.h, and its foreign keys are
// on: what belongs to a track or a playlist goes with it.
//
// A change is made completely or not at all. When the caller has begun a transaction, the change is part
// of that, and after an error the caller rolls back. False on an error; `error` then gets the text of it,
// unless it is NULL.
//

//
// Tracks
//

// All but the id. It gets one that no track had before.
bool db_add_track(struct sqlite3 *db, const struct db_track *t, int64_t *id, struct buf *error);

// The track with the id in `t`. It is no error when there is none.
bool db_change_track(struct sqlite3 *db, const struct db_track *t, struct buf *error);

// For a track that nothing belongs to yet.
bool db_change_track_id(struct sqlite3 *db, int64_t id, int64_t new_id, struct buf *error);

bool db_delete_track(struct sqlite3 *db, int64_t id, struct buf *error);

//
// Cues
//

// Changes the cue with this id, or adds one when the id is 0. `id` gets the one it has then. A cue
// stays with its track.
bool db_save_cue(struct sqlite3 *db, const struct db_cue *c, int64_t *id, struct buf *error);

bool db_delete_cue(struct sqlite3 *db, int64_t id, struct buf *error);

// Gives a track these cues instead of its own. The ids and tracks in `cues` are not used.
bool db_replace_cues(struct sqlite3 *db, int64_t track, const struct db_cue *cues, size_t count, struct buf *error);

//
// What is stored with a track
//

// Removes the value when `bytes.s` is NULL. Not for DB_WAVE and DB_REMOVED.
bool db_set_value(struct sqlite3 *db, enum db_value kind, int64_t track, struct text bytes, struct buf *error);

bool db_set_wave(struct sqlite3 *db, int64_t track, struct text wave, struct text preview, struct buf *error);
bool db_set_peak(struct sqlite3 *db, int64_t track, double peak, struct buf *error);

// The size of its file, and the time it was changed.
bool db_set_file_stamp(struct sqlite3 *db, int64_t track, int64_t size, int64_t time, struct buf *error);

bool db_delete_vocals(struct sqlite3 *db, struct buf *error);
bool db_set_setting(struct sqlite3 *db, struct text key, struct text value, struct buf *error);

//
// Playlists. The numbers of the kinds are in struct db_playlist.
//

// Behind the others in `parent`. `smart` is JSON; its `s` is NULL without a rule.
bool db_add_playlist(struct sqlite3 *db, int64_t parent, int64_t kind, struct text name, struct text smart, int64_t *id, struct buf *error);

bool db_rename_playlist(struct sqlite3 *db, int64_t id, struct text name, struct buf *error);
bool db_set_smart(struct sqlite3 *db, int64_t id, struct text smart, struct buf *error);
bool db_set_playlist_seq(struct sqlite3 *db, int64_t id, int64_t seq, struct buf *error);

// Those in `parent` from `seq` on make room.
bool db_move_playlist(struct sqlite3 *db, int64_t id, int64_t parent, int64_t seq, struct buf *error);

// With everything in it.
bool db_delete_playlist(struct sqlite3 *db, int64_t id, struct buf *error);

bool db_set_playlist_tracks(struct sqlite3 *db, int64_t id, const int64_t *tracks, size_t count, struct buf *error);

//
// Tags, the tag list, and tracks that go well together
//

bool db_add_tag(struct sqlite3 *db, int64_t parent, struct text name, int64_t *id, struct buf *error);
bool db_rename_tag(struct sqlite3 *db, int64_t id, struct text name, struct buf *error);

// With those that belong to it.
bool db_delete_tag(struct sqlite3 *db, int64_t id, struct buf *error);

bool db_set_track_tag(struct sqlite3 *db, int64_t track, int64_t tag, bool on, struct buf *error);

// A track that is there twice keeps its first place.
bool db_set_tag_list(struct sqlite3 *db, const int64_t *tracks, size_t count, struct buf *error);

bool db_set_match(struct sqlite3 *db, int64_t a, int64_t b, bool on, struct buf *error);

//
// Histories
//

// The first history of a date (yyyy-mm-dd), which is made when there is none.
bool db_history_of(struct sqlite3 *db, struct text date, int64_t *id, struct buf *error);

// `time` is in s since 1970.
bool db_add_to_history(struct sqlite3 *db, int64_t history, int64_t track, int64_t time, struct buf *error);

bool db_remove_from_history(struct sqlite3 *db, int64_t history, const int64_t *tracks, size_t count, struct buf *error);
bool db_delete_history(struct sqlite3 *db, int64_t id, struct buf *error);
bool db_delete_histories(struct sqlite3 *db, struct buf *error);

//
// Tracks that were removed
//

// Keeps what is needed to put a track back: `r` without its id, everything else as JSON, and the waveform the
// track has. Does not delete the track.
bool db_add_removed(struct sqlite3 *db, int64_t track, const struct db_removed *r, struct text json, struct buf *error);

// Gives a track the waveform that was kept, if there is one.
bool db_restore_wave(struct sqlite3 *db, int64_t track, int64_t removed, struct buf *error);

bool db_delete_removed(struct sqlite3 *db, int64_t id, struct buf *error);

// Those removed before a time, or all with INT64_MAX. `count` gets their number.
bool db_purge_removed(struct sqlite3 *db, int64_t before, int64_t *count, struct buf *error);
