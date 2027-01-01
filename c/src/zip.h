#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// Zip files of any size (with the 64-bit fields).
//

// Tables for the checksum of zip files, CRC-32.
struct zip_sum {
	uint32_t table[8][256];
};

void zip_sum_start(struct zip_sum *s);

// Goes on from the sum of what was before; that of nothing is 0.
uint32_t zip_sum_add(const struct zip_sum *s, uint32_t sum, const uint8_t *data, size_t len);

//
// Making one. What is in it is not compressed. False on an error, with the reason in errno.
//

struct zip_writer {
	int fd;
	bool open;					// between zip_begin() and zip_end()
	uint64_t at;				// where the next byte goes
	uint64_t count;				// of files that are complete
	uint64_t from;				// where the head of the open file is
	uint64_t size;				// of the open file
	uint32_t crc;
	uint32_t time;				// as zip has it
	uint64_t limit;				// numbers from here on get a 64-bit field; the tests make it smaller
	struct buf name;
	struct buf directory;
	struct zip_sum sum;
};

// Makes the file, or empties the one that is there.
bool zip_create(struct zip_writer *z, const char *path);

// One file: its name, and then its bytes in any number of parts.
bool zip_begin(struct zip_writer *z, struct text name);
bool zip_add(struct zip_writer *z, const void *data, size_t len);
bool zip_end(struct zip_writer *z);

// Takes the open file out again.
bool zip_undo(struct zip_writer *z);

// Writes the list of files, and waits until everything is on the disk. Without this, it is not a zip file.
bool zip_finish(struct zip_writer *z);

// In any case, also when zip_create() failed.
void zip_close_writer(struct zip_writer *z);

//
// Reading one
//

struct zip_entry {
	struct text name;			// its bytes; zip_find() knows their encoding
	uint64_t size;
	uint64_t packed;			// size in the file
	uint64_t at;				// of its head
	uint32_t crc;
	uint16_t method;			// 0: as it is, 8: deflate
	bool encrypted;
	bool link;					// a symbolic link; what is in it is the path
	bool utf8;					// the name is known to be UTF-8
};

struct zip {
	int fd;
	uint64_t len;
	size_t count;
	const struct zip_entry *entries;
	struct buf directory;
	struct buf list;
	struct zip_sum sum;
};

// False when it can not be read, or is no zip file. To be closed in any case.
bool zip_open(struct zip *z, const char *path);
void zip_close(struct zip *z);

// The last one with this name (UTF-8); NULL when there is none.
const struct zip_entry *zip_find(const struct zip *z, struct text name);

enum zip_result {
	ZIP_OK = 0,
	ZIP_STOPPED,				// `take` gave false
	ZIP_DAMAGED,				// or packed in a way that is not known
	ZIP_UNREADABLE,				// the reason is in errno
};

// Gives the bytes of a file to `take`, in parts of up to 1 MB. Only ZIP_OK tells that they were all there, and right.
enum zip_result zip_read(const struct zip *z, const struct zip_entry *e, bool (*take)(void *context, const uint8_t *data, size_t len), void *context);
