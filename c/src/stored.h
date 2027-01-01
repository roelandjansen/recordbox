#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// What the library on the computer keeps as JSON: the beat grid of a track, and the rule of an intelligent playlist.
//

//
// Beat grids
//

struct stored_beat {
	double time;					// s
	double bpm;
	uint8_t beat;					// 1 to 4, in its bar
};

// Parts with one tempo, which each begin with a beat. Beside them there can be a list of all beats, for as long as the
// parts are those that it was made with.
struct stored_grid {
	const struct stored_beat *parts;
	size_t part_count;
	const struct stored_beat *beats;
	size_t beat_count;
	uint64_t beats_for;				// stored_parts_key() of those parts; 0 without a list
	int64_t bar_start;				// the beat chosen as start of bar 1, from 0; -1: none was chosen
	struct buf memory;				// of stored_read_grid()
};

// Never 0.
uint64_t stored_parts_key(const struct stored_beat *parts, size_t count);

// A list with one tempo is written as the differences from it, which is a fourth of the size and exactly the same.
// With `plain` it never is.
void stored_write_grid(struct buf *out, const struct stored_grid *g, bool plain);

// False when it can not be read. `g` must be zeroed, and freed in any case.
bool stored_read_grid(struct text json, struct stored_grid *g);
void stored_free_grid(struct stored_grid *g);

//
// Rules
//

#define STORED_FIELDS 26
#define STORED_TESTS 11

// The names of fields and tests in the JSON, in the order of their numbers in a condition.
extern const char *const stored_fields[STORED_FIELDS];
extern const char *const stored_tests[STORED_TESTS];

struct stored_condition {
	struct text value;
	struct text value2;
	uint8_t field;
	uint8_t test;
	bool months;					// "in the last" counts months, and not days
};

struct stored_rule {
	const struct stored_condition *conditions;
	size_t count;
	bool all;						// every condition has to be met, and not any
	bool auto_update;
	struct buf memory;				// of stored_read_rule()
	struct buf texts;
};

void stored_write_rule(struct buf *out, const struct stored_rule *r);

// As for a grid.
bool stored_read_rule(struct text json, struct stored_rule *r);
void stored_free_rule(struct stored_rule *r);
