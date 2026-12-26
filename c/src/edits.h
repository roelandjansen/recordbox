#pragma once

#include <stdbool.h>
#include <stddef.h>

#include "analysis.h"
#include "contents.h"
#include "records.h"
#include "text.h"

//
// Cues that were changed on a player. An export notes a code for the cues of each track; a track
// with other cues than that was edited since.
//

struct cue_edit {
	struct text path;		// of the track, on the drive
	struct text source;		// the file on the computer it is a copy of; empty when not known
	struct text title;
	struct text artist;
	struct analysis_cues cues;	// as they are now
	struct text exported;		// the code of the cues that were exported
	char now[CUES_CODE];		// and of these ones
};

struct cue_edits {
	struct cue_edit *list;		// sorted by title
	size_t count;

	struct drive_contents contents;	// holds the texts, and says in `error` what went wrong
};

// false when the drive cannot be read. The edits must be freed in any case.
bool edits_find(struct cue_edits *edits, const char *root);
void edits_free(struct cue_edits *edits);

// Notes that the app has the cues of these tracks now: by path, their codes.
bool edits_taken(const char *root, const struct record *taken, size_t count);
