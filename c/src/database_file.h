#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// Files with a database: opening and closing them, transactions, and copies.
//
// False on an error; `error` then gets the text of it, unless it is NULL.
//

struct sqlite3;
struct sqlite3_blob;

//
// Opening. `db` gets NULL on an error, and else what db_close() closes. Only one thread at a time can use it.
//

// The library, which is made when there is none, and made ready as in database_open.h. ":memory:" is one
// without a file.
bool db_open(struct text path, struct sqlite3 **db, struct buf *error);

// Another copy of a library, as it is. It has to be there. It waits longer for other programs.
bool db_open_copy(struct text path, struct sqlite3 **db, struct buf *error);

// A copy of the library of rekordbox (master.db with its -wal), to read it. That it is not damaged, and has the
// tables and columns that an import reads, is checked first. Its files must not be those that rekordbox uses, as
// reading them makes a file beside them. Needs SQLCipher; plain SQLite opens it when it is not encrypted.
bool db_open_rekordbox(struct text path, struct sqlite3 **db, struct buf *error);

// Also when it is NULL. What is not saved by db_commit() is lost.
void db_close(struct sqlite3 *db);

//
// Several changes as one. When saving them fails they are all undone, and nothing is open any more.
//

bool db_begin(struct sqlite3 *db, struct buf *error);
bool db_commit(struct sqlite3 *db, struct buf *error);
void db_rollback(struct sqlite3 *db);

// Moves what is in the write-ahead log to the file itself. With `all` it waits for others, and empties the log.
bool db_flush(struct sqlite3 *db, bool all, struct buf *error);

// The same, and there is no log beside the file any more.
bool db_make_single(struct sqlite3 *db, struct buf *error);

//
// Backups
//

// Writes a copy that is complete, with what is in the write-ahead log. There must be no such file yet.
bool db_copy(struct sqlite3 *db, struct text path, struct buf *error);

// Puts what is in another database file in the place of everything in `db`, completely or not at all.
bool db_replace(struct sqlite3 *db, struct text path, struct buf *error);

enum db_state {
	DB_SOUND = 0,
	DB_DAMAGED = 1,			// or no database at all
	DB_OTHER = 2,			// a database, but not a library of this app
};

enum db_state db_check(struct text path);

// The version of its tables; -1 when it cannot be read.
int64_t db_version(struct sqlite3 *db);

// The pictures are now in `folder`: changes the paths of those that were in a folder "artwork".
bool db_move_artwork(struct sqlite3 *db, struct text folder, struct buf *error);

//
// Parts of a stored waveform, without reading all of it. NULL when the track has none.
//

struct sqlite3_blob *db_open_wave(struct sqlite3 *db, int64_t track, size_t *size);
bool db_read_wave(struct sqlite3_blob *wave, size_t at, void *out, size_t len);
void db_close_wave(struct sqlite3_blob *wave);
