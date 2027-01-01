#pragma once

#include <stdbool.h>

#include "buf.h"
#include "text.h"

//
// Making the library on the computer ready for use. db_open() (database_file.h) does this.
//

struct sqlite3;

// The version of the tables, as the database has it in user_version. 0 is a library from before there
// were versions.
#define DB_VERSION 3

// Makes the tables of a new library, with the standard tags, and brings an older one up to date. `path` is the
// file that was opened; next to it goes a copy of an older library first: library.v2-20240131-235959.bak.db,
// with its version and the local time.
//
// False on an error; `error` then gets the text of it, unless it is NULL. The tables are then as they were. A
// library of a newer version is refused, and not changed.
bool db_make_ready(struct sqlite3 *db, struct text path, struct buf *error);

// Makes the tables of the sampler, those that are not there. db_make_ready() does this too.
bool db_make_sampler(struct sqlite3 *db, struct buf *error);
