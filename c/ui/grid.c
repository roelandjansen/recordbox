#include "grid.h"

#include <math.h>
#include <string.h>

// To the 32nd of a point, as what is in the cells.
static float to_grid(float v)
{
	return roundf(v * 32) / 32;
}

static float before_width(const struct grid *g, uint32_t column)
{
	return column < g->before.columns ? g->before.column[column] : g->look.least_width;
}

static float before_height(const struct grid *g, uint32_t row)
{
	return row < g->before.rows ? g->before.row[row] : g->look.least_height;
}

static float now_width(const struct grid *g, uint32_t column)
{
	return column < g->now.columns ? g->now.column[column] : 0;
}

static float now_height(const struct grid *g, uint32_t row)
{
	return row < g->now.rows ? g->now.row[row] : 0;
}

bool grid_begin(struct grid *g, struct rect room, const struct grid_look *look)
{
	g->look = *look;
	g->room = room;
	g->measured = g->shown;
	g->shown = true;
	g->before = g->now;
	memset(&g->now, 0, sizeof(g->now));
	g->column = 0;
	g->row = 0;
	g->open = false;
	g->x = room.x0;
	g->y = room.y0;
	g->all = (struct rect){ room.x0, room.y0, room.x0, room.y0 };
	return g->measured;
}

struct rect grid_cell(const struct grid *g)
{
	float width = before_width(g, g->column), down = 0;

	// (In the first picture the columns before the last have no width yet, so it takes no room either.)
	if (g->column + 1 == g->look.columns && g->measured)
		width = g->room.x1 - g->x;
	width = fmaxf(width, now_width(g, g->column));
	if (g->row < g->before.rows && g->column < GRID_COLUMNS && g->before.cell[g->row][g->column] > 0)
		down = fmaxf(0, (g->before.row[g->row] - g->before.cell[g->row][g->column]) / 2);
	return (struct rect){ to_grid(g->x), to_grid(g->y + down), to_grid(g->x + width), fmaxf(g->room.y1, g->y + down + g->look.least_height) };
}

void grid_put(struct grid *g, float width, float height)
{
	width = to_grid(width);
	height = to_grid(height);
	g->all.x1 = fmaxf(g->all.x1, g->x + fmaxf(width, g->measured ? before_width(g, g->column) : 0));
	g->all.y1 = fmaxf(g->all.y1, g->y + fmaxf(height, before_height(g, g->row)));
	if (g->column < GRID_COLUMNS) {
		if (g->column >= g->now.columns)
			g->now.columns = g->column + 1;
		g->now.column[g->column] = fmaxf(g->now.column[g->column], fmaxf(width, g->look.least_width));
	}
	if (g->row < GRID_ROWS) {
		g->now.rows = g->row + 1;
		g->now.row[g->row] = fmaxf(g->now.row[g->row], fmaxf(height, g->look.least_height));
		if (g->column < GRID_COLUMNS)
			g->now.cell[g->row][g->column] = height;
	}
	g->x += before_width(g, g->column) + g->look.between_x;
	g->column++;
	g->open = true;
}

void grid_end_row(struct grid *g)
{
	float height = now_height(g, g->row);

	if (g->row >= GRID_ROWS)
		height = g->all.y1 - g->y;
	g->y += fmaxf(height, g->look.least_height) + g->look.between_y;
	if (g->row < GRID_ROWS) {
		g->now.rows = g->row + 1;
		g->now.row[g->row] = fmaxf(height, g->look.least_height);
		g->ends[g->row] = g->y;
	}
	g->x = g->room.x0;
	g->column = 0;
	g->row++;
	g->open = false;
}

bool grid_end(struct grid *g)
{
	if (g->open)
		grid_end_row(g);
	return memcmp(&g->now, &g->before, sizeof(g->now)) != 0;
}

void grid_stripes(const struct paint *p, const struct grid *g, struct color color)
{
	float half = g->look.between_y / 2;

	for (uint32_t i = 1; i < g->now.rows; i += 2) {
		struct rect r = { g->all.x0 - 2, g->ends[i - 1] - half, g->all.x1 + 2, g->ends[i] - half };

		paint_rect(p, r, 2, color);
	}
}
