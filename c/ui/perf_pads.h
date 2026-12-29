#pragma once

#include "player_parts.h"

//
// The pads of a deck in PERFORMANCE, and what is below them. The program opens the lists and the menus.
//

enum pads_form {
	PADS_LIST,			// columns of four, which go on to the right
	PADS_COLUMN,			// one, which goes on below
	PADS_GRID,			// four in a row, as on a controller, and more rows below
};

// The numbers of the controls.
enum pads_control {
	PADS_NOTHING,
	PADS_MODE,			// the button that opens the list
	PADS_BAR,			// what shows how far they are scrolled
	PADS_BACK,			// to the page before
	PADS_ON,			// to the next page
	PADS_EDIT,			// for KEYBOARD: which hot cue the keys play
	PADS_CUE,			// the same, from a list
	PADS_LOOP,			// for SLICER: it stays where it is, and repeats
	PADS_SHIFT_BACK,
	PADS_SHIFT_ON,
	PADS_SHORTER,			// also for ACT. CENSOR
	PADS_LONGER,
	PADS_ROLL_SHORTER,
	PADS_ROLL_LONGER,
	PADS_PAD = 16,			// and one more for each
	PADS_DELETE = 48,		// the same
};

// Returns whether it was clicked.
bool pads_mode_show(struct panel *p, struct rect r, const char *mode, size_t length, bool tips);

// `back`, `on`: whether there is a page before and a next one. Returns the button that was clicked, if there is.
uint32_t pads_pages_show(struct panel *p, struct rect r, bool back, bool on, const char *what, size_t length, bool tips);

// For KEYBOARD, in a place 65 wide. `cue`: the letter of the chosen one; 0: none. `right`: a deck on the right of the mixer.
uint32_t pads_keys_show(struct panel *p, struct rect r, bool right, bool editing, char cue, bool tips);

//
// Below SLICER and ACT. CENSOR
//

// One of a row of values, with an arrow to each side.
struct pads_value {
	const char *text;
	size_t length;
	bool less;			// there is one before it
	bool more;			// and after it
};

struct slicer_row {
	bool looping;
	struct pads_value length;
	struct pads_value roll;
};

// In a place 194 wide. Returns the button that was clicked, if there is.
uint32_t slicer_row_show(struct panel *p, struct rect r, const struct slicer_row *s, bool tips);

// The same, 120 wide: PADS_BACK and PADS_ON for the regions, PADS_SHORTER and PADS_LONGER for what sounds there.
uint32_t censor_row_show(struct panel *p, struct rect r, bool tips);

//
// HOT CUE
//

#define HOT_PADS 16

struct hot_pad {
	bool set;
	bool loop;
	struct color color;
	double start;			// in seconds
	const char *comment;
	size_t comment_length;
};

struct hot_pads {
	enum pads_form form;
	bool loaded;			// there is a track
	bool choose;			// only one of them is wanted, so they cannot be deleted
	uint32_t chosen;		// from 1; 0: none
	uint32_t writing;		// the one whose comment is in a field now, from 1; 0: none
	struct hot_pad pads[HOT_PADS];
};

// `scrolled`: how far, from 0 to 1. Returns the pad that was pressed, or whose cross was clicked. A pad can also be clicked
// with the right button.
uint32_t hot_pads_show(struct panel *p, struct rect r, const struct hot_pads *h, float *scrolled);

// Where the field is for the comment of a pad, of which this is what shows.
struct rect hot_pads_field(struct rect pad, enum pads_form form);

//
// Pads with a text: BEAT LOOP, KEY SHIFT, KEYBOARD, SLICER, ACT. CENSOR, and those of USER, which can be for anything
//

#define LABEL_PADS 32

struct label_pad {
	const char *label;		// can have two lines; NULL: there is no pad, only its face
	size_t length;
	bool lit;
	bool edge;			// otherwise it has a gray edge
	bool off;			// it does nothing, also with a track
	bool held;			// it was pressed before, and still is
	const char *corner;		// a second text, on its right below; NULL: none
	size_t corner_length;
	int32_t arrow;			// beside the text: -1: on its left, back; 1: on its right, on; 0: none
	char cue;			// the letter of a hot cue; 0: it is not for one
	bool set;			// that one is, with this color, and the text is about it
	struct color color;
};

struct label_pads {
	enum pads_form form;
	bool page;			// these eight are all there is, and do not scroll
	bool loaded;
	float size;			// of the letters
	uint32_t count;
	struct label_pad pads[LABEL_PADS];
};

// As hot_pads_show.
uint32_t label_pads_show(struct panel *p, struct rect r, const struct label_pads *l, float *scrolled);

//
// BEAT JUMP: lengths with an arrow back on their left and one on on their right
//

#define JUMP_PADS 12

struct jump_pads {
	enum pads_form form;		// PADS_GRID: only four, which do not scroll
	bool loaded;
	bool looping;
	uint32_t held;			// the arrow that was pressed and is still held, from 1; 0: none
	uint32_t first;			// of the four
};

// Returns PADS_PAD and twice the number of the length, and one more for the arrow on its right.
uint32_t jump_pads_show(struct panel *p, struct rect r, const struct jump_pads *j, float *scrolled);

//
// MEMORY CUE
//

struct memory_pads {
	enum pads_form form;		// not PADS_GRID
	uint32_t count;			// also of the empty ones after the cues
	struct hot_pad pads[LABEL_PADS];
};

// As hot_pads_show.
uint32_t memory_pads_show(struct panel *p, struct rect r, const struct memory_pads *m, float *scrolled);
