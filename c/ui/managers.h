#pragma once

#include "beat_fx.h"
#include "panel.h"

//
// The windows "Duplicated File Manager" and "Missing File Manager", besides the lists of tracks of the first
//

//
// Duplicated files. The first window can be made larger; the second, to choose the file that stays, too.
//

enum duplicates_done {
	DUPLICATES_NOTHING,
	DUPLICATES_DELETE,
	DUPLICATES_MERGE,		// in the first window: asks which one stays; in the second: does it
	DUPLICATES_OK,
	DUPLICATES_CANCEL
};

struct duplicates {
	uint32_t tracks;
	uint32_t chosen;
	bool waits;			// another window is open, so nothing can be done here
};

enum duplicates_done duplicates_show(struct panel *p, struct rect r, const struct duplicates *d);
enum duplicates_done duplicates_merge_show(struct panel *p, struct rect r, bool chosen);

// Where the list of tracks goes in either window.
struct rect duplicates_list(struct rect r, bool merge);

// The names of its columns.
void duplicates_heads_show(struct panel *p, struct rect r, const struct fx_text *names, const float *widths, uint32_t count);

// That a track is in a playlist, which a click shows: around `at`.
void duplicates_path(const struct paint *p, struct point at, bool light);

//
// Missing files
//

#define MISSING_WIDTH 602.0f
#define MISSING_HEIGHT 528.0f
#define MISSING_HEAD_HEIGHT 27.0f
#define MISSING_ROW_HEIGHT 25.0f

enum missing_done {
	MISSING_NOTHING,
	MISSING_AUTO,			// look for the files
	MISSING_RELOCATE,
	MISSING_DELETE,
	MISSING_OK
};

struct missing {
	uint32_t tracks;
	bool searches;
	bool can_relocate;
	bool can_delete;
};

enum missing_done missing_show(struct panel *p, struct rect r, const struct missing *m);
struct rect missing_list(struct rect r);

struct missing_track {
	uint32_t id;			// each has its own; the control of its row
	struct fx_text title;
	struct fx_text artist;
	struct fx_text album;
	struct fx_text place;
	bool chosen;
};

// How wide the list is with these, at least.
float missing_width(struct panel *p, const struct missing_track *tracks, uint32_t count);

void missing_heads_show(struct panel *p, struct rect r);

// Returns the track that was clicked, from 1.
uint32_t missing_rows_show(struct panel *p, struct rect r, const struct missing_track *tracks, uint32_t count);
