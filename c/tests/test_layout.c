// Where the next control goes.

#include <math.h>
#include <stdio.h>
#include <stdlib.h>

#include "../ui/layout.h"

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #x); exit(1); } } while (0)

static const struct point gap = { 4, 3 };

static bool same(struct rect r, float x0, float y0, float x1, float y1)
{
	if (r.x0 == x0 && r.y0 == y0 && r.x1 == x1 && r.y1 == y1)
		return true;
	fprintf(stderr, "%g %g %g %g\n", r.x0, r.y0, r.x1, r.y1);
	return false;
}

static struct rect add(struct layout *l, float w, float h)
{
	const struct rect f = layout_frame(l, (struct point){ w, h }, gap), r = layout_in(&l->way, f, (struct point){ w, h });

	layout_took(l, f, r, gap);
	return r;
}

static void test_down(void)
{
	struct layout l = layout_new((struct rect){ 10, 20, 110, 220 }, (struct layout_way){ 0 });

	CHECK(same(l.used, 10, 20, 10, 20) && same(layout_left(&l), 10, 20, 110, 220));
	CHECK(same(add(&l, 30, 10), 10, 20, 40, 30));
	CHECK(same(add(&l, 50, 20), 10, 33, 60, 53));
	CHECK(same(l.used, 10, 20, 60, 53));
	layout_skip(&l, 7);
	CHECK(same(add(&l, 200, 5), 10, 63, 210, 68));
	// It grows if something takes more.
	CHECK(same(l.room, 10, 20, 210, 220) && layout_left_size(&l).x == 200);

	// In the middle, and all of the width.
	l = layout_new((struct rect){ 0, 0, 100, 50 }, (struct layout_way){ .align = LAYOUT_MIDDLE });
	CHECK(same(add(&l, 30, 10), 35, 0, 65, 10) && same(l.used, 0, 0, 100, 10));
	l = layout_new((struct rect){ 0, 0, 100, 50 }, (struct layout_way){ .fills = true });
	CHECK(same(add(&l, 30, 10), 0, 0, 100, 10));
	l = layout_new((struct rect){ 0, 0, 100, 50 }, (struct layout_way){ .align = LAYOUT_END });
	CHECK(same(add(&l, 30, 10), 70, 0, 100, 10));
}

static void test_across(void)
{
	struct layout l = layout_new((struct rect){ 0, 0, 100, 20 }, (struct layout_way){ .across = true, .align = LAYOUT_MIDDLE });

	CHECK(same(add(&l, 30, 10), 0, 5, 30, 15));
	CHECK(same(add(&l, 20, 30), 34, 0, 54, 30));
	// The row is higher now.
	CHECK(same(add(&l, 20, 10), 58, 10, 78, 20));
	CHECK(same(l.used, 0, 0, 78, 30));

	l = layout_new((struct rect){ 0, 0, 100, 20 }, (struct layout_way){ .across = true, .wraps = true, .align = LAYOUT_MIDDLE });
	CHECK(same(add(&l, 60, 20), 0, 0, 60, 20));
	CHECK(same(add(&l, 50, 20), 0, 23, 50, 43));
	CHECK(same(add(&l, 40, 10), 54, 28, 94, 38));
	CHECK(layout_left_size(&l).x == 100);
}

static void test_whole(void)
{
	struct layout l = layout_new((struct rect){ 0, 0, 100, 50 }, (struct layout_way){ .fills = true, .whole = true, .align = LAYOUT_MIDDLE });

	CHECK(same(l.used, 50, 25, 50, 25));
	CHECK(same(add(&l, 30, 10), 0, 0, 100, 50));
	CHECK(same(layout_align_in(&l.way, l.room, (struct point){ 30, 10 }), 35, 20, 65, 30));
}

static void test_sizes(void)
{
	struct layout l = layout_new((struct rect){ 0, 0, 100, 50 }, (struct layout_way){ 0 });

	layout_set_least(&l, true, 40);
	CHECK(same(l.used, 0, 0, 40, 0));
	layout_set_most(&l, true, 20);
	CHECK(l.room.x1 == 40);
	layout_set_most(&l, true, 60);
	layout_set_least(&l, false, 30);
	layout_set_least(&l, false, -1);
	CHECK(same(l.room, 0, 0, 60, 50) && same(l.used, 0, 0, 40, 30));
	layout_include(&l, (struct rect){ -5, 0, 90, 10 });
	CHECK(same(l.room, -5, 0, 90, 50));
	// Places are at 1/32 of a point.
	CHECK(layout_align_in(&l.way, (struct rect){ 0.01f, 0, 10, 10 }, (struct point){ 1, 1 }).x0 == 0);
	CHECK(isinf(l.next.y1) && layout_at(&l).x == 0);
}

int main(void)
{
	test_down();
	test_across();
	test_whole();
	test_sizes();
	printf("ok (where the next control goes)\n");
	return 0;
}
