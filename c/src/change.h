#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "drive.h"
#include "library.h"
#include "settings.h"
#include "text.h"

//
// Changes of a drive that need nothing from the computer: removing what is on it, and its
// settings. All of a request happens, or nothing.
//

// Whether two paths are the same file. Without functions they are when their letters are, but
// for upper and lower case.
struct path_rule {
	bool (*same)(void *context, struct text a, struct text b);
	// Appends a form of a path that is equal for two paths of the same file.
	void (*fold)(void *context, struct text path, struct buf *out);
	void *context;
};

struct change_request {
	const char *root;		// where the drive is mounted

	//
	// What to remove, by the ids on the drive. The tracks go with their files, except on a
	// drive that also has rekordbox 7's newer database, which can still use these.
	//
	const uint32_t *nodes;		// playlists and folders, with all that is in them
	size_t node_count;
	bool remove_unused;		// and their tracks, when these are in no other playlist
	const uint32_t *tracks;
	size_t track_count;
	const uint32_t *histories;
	size_t history_count;

	//
	// Settings; NULL: they stay as they are
	//
	const struct settings *settings;
	const struct lib_browse *browse;
	const struct text *device_name;
	const struct text *color_names;	// TRACK_COLORS names

	struct path_rule paths;
};

enum change_problem {
	CHANGE_NONE = 0,
	CHANGE_FAILED,
	CHANGE_UNREADABLE,		// the library on the drive is damaged
	CHANGE_NO_HISTORY,		// a history to remove is not on the drive
};

struct change_report {
	size_t removed_lists;
	size_t removed_tracks;
	enum change_problem problem;
	char error[sizeof(((struct drive *)0)->error)];
};

// false when nothing was changed; `error` says why.
bool change_run(struct change_report *report, const struct change_request *request);

//
// Steps of a change, for an export as well. They are false when the drive or the library has
// failed.
//

#define PICTURE_FOLDER "/PIONEER/Artwork/"

// Extensions of a track's analysis files, in the order of enum analysis_file.
extern const struct text analysis_extensions[];

// The path of analysis files without the extension; empty when a track has none.
struct text change_analysis_base(const struct drive *d, struct text path);

// The larger picture is beside the small one: a21_m.jpg.
struct text change_large_picture(struct library *lib, struct text path);

// Whether a track has this picture, other than the one at `except` in the list (SIZE_MAX: none).
bool change_picture_used(const struct library *lib, struct text picture, size_t except);

bool change_same_path(const struct path_rule *rule, struct text a, struct text b);

// Removes tracks, and their files when no other track uses these. Sorts the ids.
// `count` receives how many tracks there were.
bool change_remove_tracks(struct drive *d, struct library *lib, const struct path_rule *rule, uint32_t *ids, size_t *count);

// Removes playlists and folders, and with `unused` also the tracks that were only in these.
bool change_remove_nodes(struct drive *d, struct library *lib, const struct path_rule *rule, const uint32_t *ids, size_t count, bool unused, size_t *lists, size_t *tracks);

// Whether rekordbox 7's newer database is there as well.
bool change_has_onelibrary(const struct drive *d);

// Keeps the bytes of the drive's files whose meaning is not known.
bool change_settings(struct drive *d, struct library *lib, const struct settings *settings);

// Each can be NULL.
void change_names(struct library *lib, const struct text *device_name, const struct text *color_names, const struct lib_browse *browse);

// Today, as 2024-12-31.
bool change_date(char date[16]);
