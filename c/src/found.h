#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// Finding files in folders and in the folders in those, also through links. What is in a hidden folder is not found:
// it is the waste bin, or data of a program.
//

struct found_file {
	struct text path;			// with a 0 behind it
	struct text name;			// as fold_text makes it; empty when only music was looked for
};

struct found {
	const struct found_file *files;
	size_t count;
	struct buf memory;
	struct buf paths;
	struct buf names;
};

// Music in `places`, which are folders or files themselves, in the order of their paths and each once. Hidden files are
// left out. False without memory. `f` must be zeroed, and freed in any case.
bool find_music(struct found *f, const struct text *places, size_t count);

// All files in folders, in the order of their names.
bool find_names(struct found *f, const struct text *places, size_t count);

// Those with this name, whatever its capitals: gives the first, and how many there are.
size_t found_named(const struct found *f, struct text name, size_t *first);

void found_free(struct found *f);

// Which of these files is the one of `size` bytes (0: not known) that was lost: the only one, when it does not have
// another size, or else the only one of that size. Returns SIZE_MAX when that can not be told.
size_t find_lost(const struct text *paths, size_t count, uint64_t size);
