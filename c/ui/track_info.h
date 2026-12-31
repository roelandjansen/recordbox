#pragma once

#include "beat_fx.h"
#include "panel.h"

//
// Beside and below the list of tracks: the Information window, and the Playlist Palette
//

enum track_info_done {
	TRACK_INFO_NOTHING,
	TRACK_INFO_SUMMARY,		// a tab
	TRACK_INFO_FIELDS,
	TRACK_INFO_ARTWORK,
	TRACK_INFO_RELOAD
};

// Its ground, tabs and the mark to read the tags again. `tab` from 0.
enum track_info_done track_info_show(struct panel *p, struct rect r, uint32_t tab, bool tips);

//
// The page Summary
//

#define TRACK_SUMMARY_TEXTS 3u
#define TRACK_SUMMARY_ROWS 8u

struct track_summary {
	uint32_t picture;		// see panel.h
	struct fx_text texts[TRACK_SUMMARY_TEXTS];	// title, artist and album
	uint32_t typing;		// in this one, from 1, which stays empty; 0: in none
	struct fx_text rows[TRACK_SUMMARY_ROWS];	// time, type, size, date, sample rate, bitrate, play count and place
	uint32_t tracks;		// how many are chosen
};

// How wide its contents are, at least.
float track_summary_width(struct panel *p, const struct track_summary *s);

// Where one of the texts is typed.
struct rect track_summary_text(struct rect r, uint32_t which);

// Returns the text that was clicked, from 1.
uint32_t track_summary_show(struct panel *p, struct rect r, const struct track_summary *s);

//
// The Playlist Palette
//

#define PALETTE_SLOTS 4u

struct palette_slot {
	bool used;
	struct fx_text name;		// of its playlist
	uint32_t tracks;
	bool shown;			// in the list
};

struct palette {
	struct palette_slot slots[PALETTE_SLOTS];
	bool takes;			// a playlist is dragged, which the slot under the mouse takes
	bool tips;
};

struct rect palette_place(struct rect r, uint32_t slot);

// Returns the slot that was clicked, from 1. The control of each is its number, from 0.
uint32_t palette_show(struct panel *p, struct rect r, const struct palette *a);
