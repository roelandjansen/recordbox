#pragma once

#include "beat_fx.h"
#include "panel.h"

//
// The window "MIDI setting": what each button and knob of a controller does. It has the colours of Dark, also in Light.
//

#define MIDI_WIDTH 1000.0f
#define MIDI_HEIGHT 600.0f
#define MIDI_ROW_HEIGHT 22.0f
#define MIDI_COLUMNS 6u

struct midi_window {
	//
	// The device, `none` if this only says so; and what there is to know about it, if anything
	//
	struct fx_text device;
	bool none;
	struct fx_text note;

	//
	// What there are functions for, such as DECK
	//
	const struct fx_text *tabs;
	uint32_t tab_count;
	uint32_t tab;

	//
	// Whether it can be used, a device is chosen, a row is chosen, it learns, and it has tips
	//
	bool live;
	bool has_device;
	bool has_row;
	bool learns;
	bool tips;
};

// Its controls. Those of the tabs come after MIDI_TAB.
enum midi_control {
	MIDI_NOTHING,
	MIDI_DEVICE,
	MIDI_DEFAULT,
	MIDI_LEARN,
	MIDI_ADD,
	MIDI_DUPLICATE,
	MIDI_DELETE,
	MIDI_IMPORT,
	MIDI_EXPORT,
	MIDI_TAB
};

// All but the table. Returns the control that was clicked.
uint32_t midi_window_show(struct panel *p, struct rect r, const struct midi_window *w);

// Where the names of its columns go, and below them the rows.
struct rect midi_heads_place(struct rect r);
struct rect midi_rows_place(struct rect r);

//
// The table
//

struct midi_heads {
	float widths[MIDI_COLUMNS];
	uint32_t sorted;		// by this column, from 1; 0: by none
	bool up;
	bool live;
};

enum midi_heads_what {
	MIDI_HEADS_NOTHING,
	MIDI_HEADS_SORT,
	MIDI_HEADS_WIDTH,		// it is `width` now
};

struct midi_heads_done {
	enum midi_heads_what what;
	uint32_t column;
	float width;
};

struct midi_heads_done midi_heads_show(struct panel *p, struct rect r, const struct midi_heads *h);

enum midi_column {
	MIDI_FUNCTION,
	MIDI_DECK,
	MIDI_IN,
	MIDI_TYPE,
	MIDI_OUT,
	MIDI_COMMENT
};

struct midi_row {
	uint32_t number;		// in the table, from 0
	struct fx_text cells[MIDI_COLUMNS];
	bool lists[MIDI_COLUMNS];	// the cell has a list to choose from
	bool chosen;
	uint32_t typing;		// in this column, from 1, which is left empty; 0: in none
};

struct midi_rows {
	const struct midi_row *rows;
	uint32_t count;
	float widths[MIDI_COLUMNS];
	bool live;
};

struct midi_rows_done {
	uint32_t row;			// that was clicked, from 1 in `rows`; 0: none
	uint32_t column;		// where, or MIDI_COLUMNS: beside them
	bool twice;
};

// The control of a cell.
uint32_t midi_cell_control(uint32_t number, uint32_t column);

// Where it is in the row at the top of r.
struct rect midi_cell(struct rect r, const float widths[MIDI_COLUMNS], uint32_t column);

struct midi_rows_done midi_rows_show(struct panel *p, struct rect r, const struct midi_rows *t);

//
// Its lists
//

struct midi_item {
	struct fx_text name;
	bool opens;			// it has functions of its own, which show below it
	bool inside;			// it is one of those
	bool off;			// it cannot be chosen
};

// Returns the one that was clicked, from 1.
uint32_t midi_items_show(struct panel *p, struct rect r, const struct midi_item *items, uint32_t count);
