#pragma once

#include <stdbool.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// Backups of the library on the computer: one zip file with
//
//   manifest.json     what is in it
//   library.db        a complete copy of the library
//   preferences.json  the preferences, to read them (they are in library.db too)
//   artwork/<file>    the pictures of the tracks
//   music/<n>/<file>  the music files, when the user wants that
//
// On an error, `error` gets the text of it, unless it is NULL.
//

struct sqlite3;

enum backup_result {
	BACKUP_DONE = 0,
	BACKUP_FAILED = 1,
	BACKUP_CANCELLED = 2,
};

struct backup_request {
	struct text archive;		// the zip file
	struct text library;		// the file of the library; for backup_unpack() a folder to work in
	struct text pictures;		// the folder with the pictures
	bool music;					// the music files too
	//
	// Tells how far it is: bytes, and what is written now. It is called at least once for each MB, and gives
	// false to stop.
	//
	bool (*progress)(void *context, uint64_t done, uint64_t total, struct text what);
	void *context;
};

struct backup_contents {
	uint64_t tracks;
	uint64_t pictures;
	uint64_t music;
	uint64_t missing;			// music files that could not be read, and are not in it
	struct buf created;			// 2024-01-31T23:59:59+01:00
	struct buf list;			// of the music; for the functions here
};

void backup_free_contents(struct backup_contents *c);

// Makes a backup. The file gets its name when it is complete; `size` gets its size in bytes. `contents` must be zeroed,
// and freed in any case.
enum backup_result backup_write(const struct backup_request *r, struct backup_contents *contents, uint64_t *size, struct buf *error);

// What is in a backup. False when it is none, or one of a newer version. As above for `contents`.
bool backup_read(struct text archive, struct backup_contents *contents, struct buf *error);

struct backup_unpacked {
	struct backup_contents contents;
	uint64_t music;				// files that were put back
	uint64_t failed;			// and that could not be
};

// Takes a backup out of its zip file and checks it. The open library is not touched. Pictures and music files that are
// not on this computer are put back; nothing that is there is ever replaced. When it is done, the library is in the
// folder to work in, ready for backup_restore(); else nothing is left in there.
enum backup_result backup_unpack(const struct backup_request *r, struct backup_unpacked *u, struct buf *error);

// Puts the library from that folder in the place of everything in `db`, completely or not at all. What was in `db` goes
// to a new file in the folder `copies` first, and `copy` gets the path of that.
bool backup_restore(struct sqlite3 *db, struct text folder, struct text copies, struct buf *copy, struct buf *error);
