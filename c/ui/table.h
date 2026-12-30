#pragma once

#include "fx_parts.h"

//
// The lists of the browser: a title, the names of the columns, and rows, which the program scrolls.
//

#define TABLE_COLUMNS 9			// at most, in those that table_columns knows

// The lists whose columns are the same for everyone.
enum table_kind {
	TABLE_AUTOMIX,
	TABLE_SAMPLES,
	TABLE_SOURCE,			// the library of another program
	TABLE_FILES,
	TABLE_DEVICE,			// the tracks on it
};

struct table_column {
	struct fx_text name;
	float width;
	bool right;			// its texts are at its right
};

// What a row shows in the column for signs.
enum table_sign {
	TABLE_NONE,
	TABLE_DECK_1,			// the deck that has it
	TABLE_DECK_2,
	TABLE_DECK_1_PLAYS,
	TABLE_DECK_2_PLAYS,
	TABLE_ONCE,			// the sample is played once,
	TABLE_LOOP,			// or as a loop
	TABLE_TICK,
};

struct table_row {
	uint32_t number;		// from 1; also that of its control
	enum table_sign sign;
	bool selected;
	bool missing;			// its file
};

struct table_rows {
	const struct table_row *rows;	// those that show
	uint32_t count;
	const struct fx_text *cells;	// of the first row, then of the next one, and so on
	const struct table_column *columns;
	uint32_t column_count;
	uint32_t sign_column;
	bool drag;			// they can be dragged
	float height;			// of each
	enum panel_font font;
	float size;
};

struct table_head {
	struct fx_text title;
	struct fx_text note;		// at the right of it
	float room;			// at the right of the title, for a button of the program
	const struct table_column *columns;
	uint32_t column_count;		// 0: only the title
	struct fx_text empty;		// shows if there are no rows
};

// Returns how many there are. `width`: of the list.
uint32_t table_columns(enum table_kind kind, float width, struct table_column columns[TABLE_COLUMNS]);

// Where the rows go, in all of the list, if it has a title.
struct rect table_place(struct rect r);

void table_head_show(struct panel *p, struct rect r, const struct table_head *t);

// Only the names of the columns. `r` is their row.
void table_names_show(struct panel *p, struct rect r, const struct table_column *columns, uint32_t count);
float table_names_height(void);

// From the top of r.
void table_rows_show(struct panel *p, struct rect r, const struct table_rows *t);
