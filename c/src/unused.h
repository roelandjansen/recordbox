#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "change.h"
#include "drive.h"
#include "library.h"
#include "text.h"

//
// Files in the music, analysis and picture folders of a drive that none of its tracks uses: left
// behind by other programs, or copied there by hand.
//

struct unused_file {
	struct text path;		// on the drive, from its top
	uint64_t size;
};

struct unused_files {
	struct unused_file *list;	// sorted by path
	size_t count;

	struct library lib;		// of the drive; it holds the texts as well
	char error[sizeof(((struct drive *)0)->error)];
};

// false when it cannot be known what is in use, and `error` says why: the drive has no library, a
// damaged one, a change that is not finished, or rekordbox 7's newer database as well. The
// files must be freed in any case.
bool unused_find(struct unused_files *u, const char *root, const struct path_rule *rule);

// Deletes the files in `paths` that are still not in use. The list receives those that were
// deleted.
bool unused_delete(struct unused_files *u, const char *root, const struct path_rule *rule, const struct text *paths, size_t count);

void unused_free(struct unused_files *u);
