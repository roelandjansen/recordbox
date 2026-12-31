#pragma once

#include <stdbool.h>

#include "paint.h"

//
// Cells in rows and columns. A column is as wide as the widest in it was in the picture before, and a row as high as the
// highest: the first picture only measures. In its cell something is at the left, and in the middle of the height.
//

enum {
	GRID_COLUMNS = 8,
	GRID_ROWS = 128,		// more show as well, but only as high as themselves
};

struct grid_look {
	uint32_t columns;		// the last one has all the room to the right; 0: none has
	float between_x;
	float between_y;
	float least_width;		// of a cell
	float least_height;
};

struct grid_sizes {
	float column[GRID_COLUMNS];
	float row[GRID_ROWS];
	float cell[GRID_ROWS][GRID_COLUMNS];	// high
	uint32_t columns;
	uint32_t rows;
};

// All zero before the first picture.
struct grid {
	struct grid_look look;
	struct rect room;
	struct grid_sizes before;	// in the last picture
	struct grid_sizes now;
	bool shown;			// ever
	bool measured;			// there was a picture before this one
	bool open;			// the row has cells
	uint32_t column;
	uint32_t row;
	float x;			// of the next cell
	float y;
	struct rect all;		// of the cells so far
	float ends[GRID_ROWS];		// of the rows
};

// A new picture. False if it only measures.
bool grid_begin(struct grid *g, struct rect room, const struct grid_look *look);

// Where the next cell is: something as high as the last time is in the middle of the row there.
struct rect grid_cell(const struct grid *g);

// What was shown there was this large.
void grid_put(struct grid *g, float width, float height);

void grid_end_row(struct grid *g);

// Returns if the sizes are others than in the last picture, so that there must be one more.
bool grid_end(struct grid *g);

// Grounds for every other row; to be under the cells, but after grid_end.
void grid_stripes(const struct paint *p, const struct grid *g, struct color color);
