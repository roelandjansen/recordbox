#pragma once

#include <stdbool.h>
#include <stddef.h>

#include "buf.h"
#include "text.h"

//
// Searching lists and putting them in order, without regard to capitals and accents
//

struct search {
	struct buf words;			// those typed, as fold_text makes them, each with its length (a size_t) before it
	struct buf memory;
};

// `s` must be zeroed, and freed in any case. False without memory.
bool search_start(struct search *s, struct text typed);
// Whether each of the words is in one of the texts. Without words every one passes.
bool search_has(struct search *s, const struct text *texts, size_t count);
void search_free(struct search *s);

struct order_row {
	struct text text;			// compared when `order_rows` is told so, else the numbers
	double number;
	double second;				// decides when the first are the same
	size_t place;				// where it was: decides at last, and tells which row it is
};

enum order_by {
	ORDER_NUMBERS,
	ORDER_BYTES,				// for paths and dates
	ORDER_LETTERS,
};

// Rows that are the same stay in the order of their places, also when it goes down. False without memory; the rows
// are as they were then.
bool order_rows(struct order_row *rows, size_t count, enum order_by by, bool down);

// Puts names in order with the numbers in them as numbers: "Set 2" comes before "Set 10".
bool order_names(struct order_row *rows, size_t count);

struct order_value {
	struct text text;			// that of one of the rows
	size_t count;				// how many have it
};

// Adds a struct order_value for each different text, in the order of letters, with the empty one at the end. White space
// around a text does not count.
bool order_values(struct buf *out, const struct text *texts, size_t count);
