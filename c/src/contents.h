#pragma once

#include <stdbool.h>
#include <stddef.h>

#include "drive.h"
#include "library.h"
#include "settings.h"
#include "text.h"

//
// What is on a drive, to be shown. Nothing on the drive is changed, but for the name of the
// app's own folder on a drive from before the app was renamed. An interrupted change is not
// recovered: it can also be one that is still going on.
//

struct drive_contents {
	struct library lib;

	//
	// Per track of `lib`: the file on the computer it was copied from; empty when not known
	//
	struct text *sources;

	char error[sizeof(((struct drive *)0)->error)];
};

// false when a database is damaged or cannot be read; `error` says why. A drive without a
// database has an empty library. The contents must be freed in any case.
bool contents_read(struct drive_contents *c, const char *root);
void contents_free(struct drive_contents *c);

//
// The player settings
//

// Takes the settings files on a drive that are complete; the others stay as they are in `s`.
void contents_settings(struct settings *s, bool found[SETTINGS_FILES], const char *root);

// Deletes the settings of players and mixers; the display settings of the drive (DEVSETTING.DAT)
// stay. Returns how many files there were.
size_t contents_delete_settings(const char *root);

// Whether there is one that contents_delete_settings() would delete.
bool contents_has_settings(const char *root);
