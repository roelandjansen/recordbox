#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "library.h"
#include "text.h"

//
// Changing a drive: its files and databases change together or not at all.
//
// drive_begin(), any number of changes, drive_commit(), and drive_end() in any case. Without a
// successful commit, drive_end() puts everything back. A change that was cut short, by a crash
// or because the drive was pulled out, is undone or finished by drive_recover(): a journal in
// /.Recordbox/journal says what was done.
//
// Paths on the drive start at its top: "/Contents/Artist/Album/Track.mp3".
//

#define DRIVE_PATH 4096

struct drive {
	char root[DRIVE_PATH];
	int log;			// -1: no change is going on
	unsigned saved;			// old files kept in the journal
	bool failed;
	char error[DRIVE_PATH + 256];	// what went wrong first

	//
	// Changes how the path of a new file is spelled, on drives where names have another form than
	// NFC, as HFS+. Optional; to be set after drive_begin().
	//
	void (*spell)(void *context, struct buf *path);
	void *spell_context;
};

enum drive_recovery {
	DRIVE_NOTHING = 0,		// nothing was left over
	DRIVE_UNDONE,			// the drive is as it was before the change
	DRIVE_FINISHED,			// the change is complete
	DRIVE_FAILED,			// not everything could be put right; trying again may help
};

//
// Reading
//

// Without a change: for this section only.
bool drive_open(struct drive *d, const char *root);

// Reads both databases into an empty library, which must be freed in any case. A drive without
// a database gives an empty library.
bool drive_read(struct drive *d, struct library *lib);

enum drive_file {
	DRIVE_BAD_PATH = 0,		// not a path on the drive, as "/../x" or behind a link that leads away
	DRIVE_MISSING,
	DRIVE_PRESENT,
};

enum drive_file drive_look(const struct drive *d, struct text path);

// Reads a file; false, and no failure of the drive, when that is not possible.
bool drive_load(const struct drive *d, struct text path, struct buf *out);

// The size of a file; false without it.
bool drive_size(const struct drive *d, struct text path, uint64_t *size);

// When a file was changed, in nanoseconds since 1970; false without the file.
bool drive_modified(const struct drive *d, struct text path, int64_t *ns);

// Copies a file of the drive to the computer and compares the two. An existing file is replaced;
// its folder must be there.
bool drive_fetch(struct drive *d, struct text path, const char *to);

// The size of the filesystem a path is on, and what is still free on it, in bytes.
bool drive_space(const char *path, uint64_t *total, uint64_t *available);

//
// Changing. After a failure all further steps fail, and `error` says why.
//

// `root` is where the drive is mounted. Recovers first when that is needed.
bool drive_begin(struct drive *d, const char *root);

// Copies a file to the drive and compares the two. An existing file is replaced.
bool drive_copy(struct drive *d, const char *from, const char *path);

// Writes a file. An existing file is replaced.
bool drive_write(struct drive *d, const char *path, const struct buf *data);

// Deletes a file once the change is committed, and the folders that are then empty.
bool drive_delete(struct drive *d, const char *path);

// Writes both databases, which completes the change. The old ones go to /.Recordbox/backup,
// where the last five are kept.
bool drive_commit(struct drive *d, const struct library *lib, struct text date);

void drive_end(struct drive *d);

enum drive_recovery drive_recover(const char *root);

//
// Changes of one file that the databases do not know. They happen at once, without a journal, and
// a failure is not one of the drive.
//

// Deletes a file, and the folders that are then empty.
bool drive_remove(const struct drive *d, struct text path);

// Writes one of the app's own notes: the old one stays until the new one is complete, and the new one
// can have its time of change.
bool drive_note(const struct drive *d, struct text path, const struct buf *data, bool keep_time);

//
// Names for new files. Texts must be in Unicode's composed form (NFC).
//

// Appends "/Contents/Artist/Album", without the characters a drive cannot have.
void drive_media_folder(struct buf *out, struct text artist, struct text album);

// Appends the name for a copy of a file: at most 48 characters, with "-n" before the extension
// when `n` is not 0.
void drive_media_name(struct buf *out, struct text name, unsigned n);

// Appends both, spelled as the drive has them.
void drive_media_path(const struct drive *d, struct buf *out, struct text artist, struct text album, struct text name, unsigned n);

// The same, for a name that is still free on the drive: what was named before must have
// been written. The same goes for the analysis files below.
bool drive_new_media_path(struct drive *d, struct buf *out, struct text artist, struct text album, struct text name);

// Appends the path of a track's new analysis files, without the extension.
bool drive_new_analysis_path(struct drive *d, struct buf *out, struct text media_path);
