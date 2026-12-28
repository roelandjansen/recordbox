#pragma once

#include "text.h"

//
// A field of one line to type in: its text, the cursor and what is selected, undo, input methods, and which part shows when the
// text is longer than the field. The rules are those of egui 0.31, see app/THIRD-PARTY-NOTICES.md, but for these: words can have
// all letters, not only those of English; line breaks that are pasted become spaces; and a field that gets another text while
// nobody types in it does not undo to the old one.
//
// Places in the text are counted in code points. The cursor is before the letter with its number.
//

struct field;

// NULL: there was no memory.
struct field *field_new(void);
void field_free(struct field *f);

//
// Each picture: field_begin, field_measure, the mouse, field_open when it has the keyboard, what was typed, field_end,
// field_measure again if the text changed, field_place
//

// The text as it is now; the app may have changed it. `limit`: the most code points that typing makes; 0: no limit. False: no memory.
bool field_begin(struct field *f, const char *s, size_t length, size_t limit);

// UTF-8, until the next change.
const char *field_text(const struct field *f, size_t *length);

// What is selected, in UTF-8 until the next call. Empty: nothing.
const char *field_selected(struct field *f, size_t *length);

// Selects from here to there, where the cursor will be.
void field_select(struct field *f, size_t from, size_t to);

// Gives the size of the text, without width when it is empty.
struct point field_measure(struct field *f, struct text *t, float scale, const struct text_style *style);

// As it was measured last.
void field_draw(const struct field *f, struct text *t, const struct paint *p, const struct text_style *style, struct point at);

//
// Mouse
//

enum field_press {
	FIELD_PRESS,
	FIELD_EXTEND,			// with shift
	FIELD_DRAG,
	FIELD_WORD,			// double click
	FIELD_ALL,			// triple click
};

// `x` is from the left of the field.
void field_point(struct field *f, float x, enum field_press how);

//
// Keyboard. All return whether the text changed
//

enum field_key {
	FIELD_LEFT,
	FIELD_RIGHT,
	FIELD_START,			// Home, arrow up
	FIELD_END,			// End, arrow down
	FIELD_BACKSPACE,
	FIELD_DELETE,
	FIELD_CUT,			// deletes what is selected
	FIELD_SELECT_ALL,		// Ctrl and a letter, from here on
	FIELD_BACK_LETTER,
	FIELD_BACK_WORD,
	FIELD_TO_START,			// deletes up to the start, or what is selected and before it
	FIELD_TO_END,
	FIELD_UNDO,
	FIELD_REDO,
};

// It has the keyboard now; `time` in seconds. The cursor is at the end when it is the first time.
void field_open(struct field *f, double time);

// `word`: with Ctrl or Alt; `shift`: selects.
bool field_key(struct field *f, enum field_key key, bool word, bool shift);

// Typed or pasted.
bool field_type(struct field *f, const char *s, size_t length);

// What an input method is working on; empty: nothing any more. It is selected until field_type or field_leave.
bool field_compose(struct field *f, const char *s, size_t length);

// The keyboard went elsewhere.
void field_leave(struct field *f);

// After what was typed.
void field_end(struct field *f, double time);

//
// Place
//

enum field_align {
	FIELD_MIN,			// left, top
	FIELD_CENTER,
	FIELD_MAX,
};

struct field_look {
	struct rect room;		// for the text
	struct point size;		// of the text, see field_measure
	enum field_align across;
	enum field_align down;
	bool open;			// has the keyboard
	bool grows;			// the field gets as wide as its text, so that it needs no scrolling
};

struct field_view {
	struct point at;		// the left top of the text
	float cursor;			// where the cursor is
	float from;			// what is selected; the same: nothing
	float to;
};

struct field_view field_place(struct field *f, const struct field_look *look);

// Where the cursor is, and the other end of what is selected.
struct field_span {
	size_t cursor;
	size_t other;
};

struct field_span field_span(const struct field *f);
