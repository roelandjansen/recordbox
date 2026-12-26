#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "analysis.h"
#include "drive.h"
#include "library.h"
#include "settings.h"
#include "text.h"

//
// Puts tracks and playlists on a drive, together with what is there already. Tracks that are on
// the drive are updated, new ones are copied, and all of it happens or nothing.
//
// Which file of the computer a track on the drive came from is noted in /.Recordbox, as the app
// does. A track that rekordbox put there is recognised by its name, folder and size.
//
// All texts are UTF-8 in the composed form (NFC), except for `file`, and stay in use until
// export_run() returns.
// Drives with FAT32 and exFAT are supported, and with HFS+ when `spell` gives its form of names.
//

struct export_tag {
	struct text category;
	struct text name;
};

struct export_category {
	struct text name;
	const struct text *tags;
	size_t tag_count;
};

// A picture as a drive has it: two JPEG files, 80 and 240 pixels wide and high.
struct export_picture {
	struct text key;		// the same for the same picture; the app uses its SHA-256
	struct analysis_bytes small;
	struct analysis_bytes large;
};

struct export_track {
	int64_t id;			// in the library of the computer; each one once
	const char *file;		// the audio file on the computer
	struct text name;		// its name on the drive, when that is not the same

	//
	// Names, texts and numbers. These are not used, but found out: id, file_size, file_type,
	// file_path, analyze_path, artwork_path, analyze_date, play_count, tags, from_drive,
	// drive_head and drive_texts. Without a title, the name of the file is used.
	//
	struct lib_track info;

	const struct export_tag *tags;
	size_t tag_count;

	//
	// `path` and `drive` are not used. The rest has to be there also for a track that is on the
	// drive already.
	//
	struct analysis analysis;

	//
	// Optional
	//
	struct export_picture picture;
	struct analysis_bytes embedding; // rekordbox 7's .3EX file, which is copied as it is
};

// A playlist or a folder.
struct export_node {
	int64_t id;			// in the library of the computer; 0: not known
	size_t parent;			// place in the list of an earlier folder, from 1; 0: the top
	bool folder;
	struct text name;
	const int64_t *tracks;
	size_t track_count;
};

struct export_request {
	const char *root;		// where the drive is mounted
	bool fat32;			// keep to the limits of FAT32

	const struct export_track *tracks;
	size_t track_count;
	const struct export_node *nodes;
	size_t node_count;

	//
	// Settings
	//
	struct settings settings;
	const struct lib_browse *browse;	// NULL: as on the drive
	const struct text *device_name;		// NULL: as on the drive
	const struct text *color_names;		// TRACK_COLORS names; NULL: as on the drive
	const struct export_category *categories; // all My Tags; none: as on the drive
	size_t category_count;

	//
	// Keeping a drive the same as the computer
	//
	bool copy_changed;		// copy a file again when it changed on the computer
	bool keep_cues;			// tracks on the drive keep the cues they have there
	const uint32_t *remove_nodes;	// playlists and folders to remove, by their id on the drive
	size_t remove_node_count;
	bool remove_unused;		// and their tracks, when these are in no other playlist

	//
	// Optional: what is large can be given when it is needed. `load` is called once for a track that
	// goes to the drive, and fills in its `analysis`, `embedding` and `picture.key`; `load_picture`
	// when the drive does not have the picture with this key, and fills in `small` and `large`. The
	// bytes must stay until the next call. `index` is the place in `tracks`. false stops the export;
	// a picture can be left empty.
	//
	bool (*load)(void *context, size_t index, struct export_track *track);
	bool (*load_picture)(void *context, size_t index, struct export_picture *picture);

	//
	// Optional, for drives with other forms of names than NFC: see struct drive, and whether two paths
	// are the same file (default: when their letters are, but for upper and lower case).
	//
	void (*spell)(void *context, struct buf *path);
	bool (*same_path)(void *context, struct text a, struct text b);

	//
	// Optional. Called before every track, by id, with `total` at the end. false stops the export.
	//
	bool (*progress)(void *context, size_t done, size_t total);
	void *context;			// for all of these
};

enum export_skip {
	EXPORT_NO_FILE = 1,
	EXPORT_FILE_TYPE,
	EXPORT_FILE_SIZE,		// the first of three limits of FAT32
	EXPORT_PATH_LENGTH,
	EXPORT_FOLDER_FULL,
	EXPORT_NO_WAVEFORM,
};

struct export_skipped {
	int64_t id;
	enum export_skip reason;
};

struct export_report {
	size_t copied;
	size_t updated;			// were on the drive
	size_t removed_lists;
	size_t removed_tracks;
	size_t tracks;			// on the drive now
	size_t playlists;
	bool onelibrary;		// the drive also has rekordbox 7's newer database, which is not changed

	struct export_skipped *skipped;
	size_t skipped_count;

	char error[sizeof(((struct drive *)0)->error)];
};

// false when nothing was changed; `error` says why. The report must be freed in any case.
bool export_run(struct export_report *report, const struct export_request *request);
void export_free(struct export_report *report);

const char *export_skip_text(enum export_skip reason);
