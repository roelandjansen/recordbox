// Cells in rows and columns.

#include <stdio.h>
#include <stdlib.h>

#include "../ui/grid.h"

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #x); exit(1); } } while (0)

static const struct rect room = { 10, 20, 510, 420 };
static const struct grid_look look = { 2, 8, 4, 40, 18 };

static bool same(struct rect a, struct rect b)
{
	return a.x0 == b.x0 && a.y0 == b.y0 && a.x1 == b.x1 && a.y1 == b.y1;
}

static void test_picture(void)
{
	static struct grid g;
	struct rect c;

	// The first only measures.
	CHECK(!grid_begin(&g, room, &look));
	grid_put(&g, 100, 10);
	grid_put(&g, 30, 30);
	grid_end_row(&g);
	grid_put(&g, 20, 18);
	CHECK(grid_end(&g));

	CHECK(grid_begin(&g, room, &look));
	c = grid_cell(&g);
	CHECK(c.x0 == 10 && c.x1 == 110 && c.y0 == 20 + 10);		// (in the middle of 30)
	grid_put(&g, 100, 10);
	c = grid_cell(&g);
	CHECK(same(c, (struct rect){ 118, 20, 510, 420 }));		// (all that is left)
	grid_put(&g, 30, 30);
	grid_end_row(&g);
	c = grid_cell(&g);
	CHECK(c.x0 == 10 && c.y0 == 54);
	grid_put(&g, 20, 18);
	CHECK(!grid_end(&g));
	CHECK(same(g.all, (struct rect){ 10, 20, 158, 72 }));

	// Larger at once, smaller in the next picture.
	grid_begin(&g, room, &look);
	grid_put(&g, 50, 40);
	grid_end_row(&g);
	CHECK(grid_cell(&g).y0 == 64 && grid_end(&g));
	grid_begin(&g, room, &look);
	CHECK(grid_cell(&g).x1 == 60 && grid_cell(&g).y0 == 20);
}

// More than it can keep.
static void test_many(void)
{
	static struct grid g;

	for (int picture = 0; picture < 3; picture++) {
		grid_begin(&g, room, &look);
		for (int row = 0; row < 300; row++) {
			for (int column = 0; column < 12; column++) {
				struct rect c = grid_cell(&g);

				CHECK(c.x1 >= c.x0 && c.y1 > c.y0);
				grid_put(&g, 10, 20);
			}
			grid_end_row(&g);
			CHECK(g.y == 20 + 24 * (float)(row + 1));
		}
		CHECK(grid_end(&g) == (picture == 0));
	}
}

static void test_empty(void)
{
	static struct grid g;

	CHECK(!grid_begin(&g, room, &look) && !grid_end(&g));
	CHECK(grid_begin(&g, room, &look) && !grid_end(&g));
	CHECK(same(g.all, (struct rect){ 10, 20, 10, 20 }));
}

int main(void)
{
	test_picture();
	test_many();
	test_empty();
	printf("ok (rows and columns)\n");
	return 0;
}
