#pragma once

#include "player_parts.h"

//
// The pads of a deck in PERFORMANCE that play something: PAD FX, SAMPLER and SEQ. CALL. For the other modes see perf_pads.h.
//

#define PLAY_PADS 8

// The numbers of the controls.
enum play_control {
	PLAY_NOTHING,
	PLAY_BANK,			// and one more for the second
	PLAY_EDIT = PLAY_BANK + 2,
	PLAY_PAGE,
	PLAY_PAD = 16,			// and one more for each
	PLAY_DELETE = 32,		// the same
};

// How the eight pads are placed.
enum play_form {
	PLAY_LIST,			// two columns of four
	PLAY_LOW,			// the same, as four decks need
	PLAY_COLUMN,			// one
};

struct play_text {
	const char *text;		// NULL: none
	size_t length;
};

//
// PAD FX
//

struct fx_pad {
	struct play_text name;
	struct play_text value;
	struct play_text tip;
	struct color color;		// of the effect
	bool release;			// it is a release effect
	bool lit;
};

// Returns the pad that was pressed.
uint32_t fx_pads_show(struct panel *p, struct rect r, enum play_form form, const struct fx_pad pads[PLAY_PADS]);

struct fx_row {
	uint32_t bank;			// 0 or 1
	bool second;			// the second page shows, pads 9 to 16
	bool editing;
};

// Below the pads, in a place 126 wide. `right`: a deck on the right of the mixer. Returns the button that was clicked.
uint32_t fx_row_show(struct panel *p, struct rect r, bool right, const struct fx_row *f);

//
// SAMPLER
//

struct sampler_pad {
	struct play_text name;		// of its sample
	struct color color;		// the same
	bool off;			// there is no such pad
};

// `first`: the number of the first one. Returns the pad that was pressed.
uint32_t sampler_pads_show(struct panel *p, struct rect r, enum play_form form, uint32_t first, const struct sampler_pad pads[PLAY_PADS]);

//
// SEQ. CALL
//

struct sequence_pad {
	struct play_text name;
	uint32_t bars;
	bool saved;			// it can be deleted
	bool lit;
};

// Returns the pad that was pressed, or whose cross was clicked.
uint32_t sequence_pads_show(struct panel *p, struct rect r, enum play_form form, const struct sequence_pad pads[PLAY_PADS]);
