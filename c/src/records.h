#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "drive.h"
#include "library.h"
#include "text.h"

//
// The app's own notes on a drive, in /.Recordbox: JSON files that hold one object, with texts or
// with whole numbers. Players do not read them.
//

// Which file of the computer a track is a copy of, by its path on the drive.
#define RECORDS_SOURCES "/.Recordbox/device.json"

// The code of the cues that were exported last, by the path of the track.
#define RECORDS_CUES "/.Recordbox/cues.json"

struct record {
	struct text key;
	struct text value;
};

// Sorted by key. The texts belong to the library that is given to each function. A zeroed
// struct is empty.
struct records {
	struct record *list;
	size_t count;
	size_t room;
};

enum record_kind {
	RECORD_TEXTS,
	RECORD_NUMBERS,			// 0 to 4294967295
};

// Reads a file into empty records. A file that is not as it should be gives no records.
void records_read(struct records *r, struct library *lib, enum record_kind kind, const uint8_t *data, size_t len);

// The same for a file on a drive.
void records_load(struct records *r, struct library *lib, const struct drive *d, struct text path, enum record_kind kind);

void records_write(struct buf *out, const struct records *r, enum record_kind kind);
void records_free(struct records *r);

const struct text *records_find(const struct records *r, struct text key);

// Adds a record or replaces its value. The texts are not copied.
void records_set(struct records *r, struct library *lib, struct text key, struct text value);
void records_remove(struct records *r, size_t index);
