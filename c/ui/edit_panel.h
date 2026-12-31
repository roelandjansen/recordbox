#pragma once

#include "fx_parts.h"

//
// EDIT mode without its two waveforms, which are in edit_wave.h: the bar of the project, what is known of the track, the
// pads, and the palette with the parts that were put aside. It is dark in both appearances.
//

// What can have a picture of rekordbox's own; without one a sign is drawn. The pads are in the order of their controls.
enum edit_picture {
	EDIT_HEAD,
	EDIT_PLAY,
	EDIT_PAUSE,
	EDIT_STOP,
	EDIT_LOOP,
	EDIT_ZOOM_IN,
	EDIT_ZOOM_OUT,
	EDIT_TRASH,
	EDIT_ARROW_UP,
	EDIT_ARROW_DOWN,
	EDIT_NO_ARTWORK,
	EDIT_EJECT,
	EDIT_PADS,
};

#define EDIT_BEATS 8			// pads that choose 1, 2, 4 … beats
#define EDIT_LENGTHS 3			// HALF, DOUBLE, CANCEL
#define EDIT_CHANGES 8			// CLONE, COPY, PASTE, INSERT, DELETE, CLEAR, UNDO, REDO
#define EDIT_PAD_COUNT (EDIT_BEATS + EDIT_LENGTHS + EDIT_CHANGES)
#define EDIT_PICTURES (EDIT_PADS + EDIT_PAD_COUNT)

struct edit_look {
	const uint32_t *pictures;	// EDIT_PICTURES of them; 0: none
	bool tips;
};

// A button with only a sign. `lit`: its colour while it is on, otherwise COLOR_NONE.
void edit_sign(struct player_view *v, const struct edit_look *look, uint32_t id, struct rect r, enum edit_picture sign, bool enabled, struct color lit,
	const char *what);

//
// The bar at the top
//

enum edit_bar_control {
	EDIT_BAR_PROJECT = 1,		// opens a list
	EDIT_BAR_HEAD,
	EDIT_BAR_PLAY,
	EDIT_BAR_LOOP,
	EDIT_BAR_QUANTIZE,		// opens a list
};

struct edit_bar {
	struct edit_look look;
	struct fx_text name;
	struct fx_text quantize;
	bool loaded;
	bool playing;
	bool loops;
};

void edit_bar_show(struct panel *p, struct rect r, const struct edit_bar *b);

//
// The track
//

enum edit_track_control {
	EDIT_TRACK_ARTWORK = 1,		// unloads it
	EDIT_TRACK_TITLE,		// only for its tip
};

enum edit_state {
	EDIT_NOTHING,
	EDIT_LOADS,
	EDIT_LOADED,
};

struct edit_track {
	struct edit_look look;
	uint32_t state;			// enum edit_state
	struct player_photo photo;
	struct fx_text title;
	struct fx_text about;		// for the tip
	struct fx_text key;
	struct fx_text bpm;
	double length;			// of what is made of it, in milliseconds
};

// For the program to draw the waveforms in.
struct edit_places {
	struct rect whole;
	struct rect wave;		// can be too low for one
};

struct edit_places edit_track_show(struct panel *p, struct rect r, const struct edit_track *t);

//
// The pads
//

enum edit_pads_control {
	EDIT_PAD = 1,			// EDIT_PAD_COUNT of them
	EDIT_TAB_BEATS = EDIT_PAD + EDIT_PAD_COUNT,
	EDIT_TAB_LENGTHS,
	EDIT_TAB_CHANGES,		// only for its tip
};

struct edit_pads {
	struct edit_look look;
	bool lengths;			// the second tab at the left is in front
	uint32_t enabled;		// a bit for each pad
};

void edit_pads_show(struct panel *p, struct rect r, const struct edit_pads *e);

//
// The palette. Its rows are shown by the program, which scrolls them.
//

enum edit_tools_control {
	EDIT_TOOLS_FOLD = 1,
	EDIT_TOOLS_TRASH,
	EDIT_TOOLS_TAB,			// only for its tip
};

struct edit_tools {
	struct edit_look look;
	bool open;
	bool filled;			// it has rows
	bool deletes;			// they show their buttons for that
	bool takes;			// what is dragged can be put here
	float arrow;			// where the arrow of the strip is, from the top of the window
};

// Returns where the rows are.
struct rect edit_tools_show(struct panel *p, struct rect r, const struct edit_tools *t);

enum edit_clip_control {
	EDIT_CLIP_ROW = 1,		// has a menu
	EDIT_CLIP_WAVE,
	EDIT_CLIP_PLAY,
	EDIT_CLIP_NAME,			// a double click changes it
	EDIT_CLIP_DELETE,
};

struct edit_clip {
	struct edit_look look;
	struct fx_text name;
	double length;			// in beats
	bool playing;
	double at;
	bool deletes;
	bool named;			// its name is being typed: the program shows a field in its place
};

// Returns where its waveform is, which the program draws between the two.
struct rect edit_clip_back_show(struct panel *p, struct rect r, const struct edit_clip *c);
void edit_clip_show(struct panel *p, struct rect r, const struct edit_clip *c);

// The last row, one control: 1.
void edit_add_show(struct panel *p, struct rect r, bool enabled, bool tips);

//
// The rest
//

// The tab of the browser, one control: 1. Nothing can be clicked below `end`.
void edit_browser_show(struct panel *p, struct rect r, float end, bool open, bool tips);

// Letters on a ground with round corners, over the rest: at the mouse, for what is dragged, or for a time. `at`: their left
// top. They stay left of `right`.
void edit_note_show(struct panel *p, struct point at, float right, bool dragged, struct fx_text s);
