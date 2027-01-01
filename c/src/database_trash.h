#pragma once

#include <stdbool.h>
#include <stdint.h>

#include "buf.h"

//
// Tracks that were removed from the library, and can come back. As in database_write.h.
//

struct sqlite3;

// Removes a track, and keeps what it had: cues, grid, waveform, vocals, keys, tags, places in playlists and
// histories, and the tracks that go well with it. `time` is now, in s since 1970. It is no error when there is none.
bool db_remove_track(struct sqlite3 *db, int64_t track, int64_t time, struct buf *error);

// Puts one of db_removed() back with everything that is still there for it: a playlist can be gone. It gets its
// own id, when no other has that. `track` gets the id; 0 when the library has a track with the same file again, and
// then nothing changes.
bool db_restore_track(struct sqlite3 *db, int64_t removed, int64_t *track, struct buf *error);

bool db_delete_removed(struct sqlite3 *db, int64_t id, struct buf *error);

// Those removed before a time, or all with INT64_MAX. `count` gets their number.
bool db_purge_removed(struct sqlite3 *db, int64_t before, int64_t *count, struct buf *error);
