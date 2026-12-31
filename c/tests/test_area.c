// How lists are scrolled, and their bars.

#include <math.h>
#include <stdio.h>

#include "../ui/area.h"

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

static bool near(float a, float b)
{
	return fabsf(a - b) < 0.01f;
}

static void test_rows(void)
{
	struct area_rows r = area_rows_shown(0, 100, 18, 2, 1000);

	CHECK(r.first == 0 && r.end == 6);
	r = area_rows_shown(405, 100, 18, 2, 1000);
	CHECK(r.first == 20 && r.end == 27);
	// At the end as many as elsewhere, and never more than there are.
	r = area_rows_shown(19900, 100, 18, 2, 1000);
	CHECK(r.first == 994 && r.end == 1000);
	r = area_rows_shown(0, 100, 18, 2, 3);
	CHECK(r.first == 0 && r.end == 3);
	r = area_rows_shown(0, 100, 18, 2, 0);
	CHECK(r.first == 0 && r.end == 0);
	r = area_rows_shown(-50, 100, 18, 2, 1000);
	CHECK(r.first == 0);
	r = area_rows_shown(0, 100, 0, 0, 7);
	CHECK(r.first == 0 && r.end == 7);
}

static void test_going(void)
{
	struct area a = { .at = 100, .large = true };
	struct area_hand h = { .dragged = true, .moved = 5, .passed = 0.01f };

	CHECK(!area_go(&a, &h) && near(a.at, 95));
	// Let go, it goes on for a while.
	h = (struct area_hand){ .let_go = true, .speed = -300, .passed = 0.01f };
	CHECK(area_go(&a, &h) && a.at > 97);
	h = (struct area_hand){ .passed = 0.01f };

	int pictures = 0;

	while (area_go(&a, &h) && pictures < 1000)
		pictures++;
	CHECK(pictures > 20 && pictures < 40 && a.at > 130 && a.at < 145);
	// What fits stays where it is.
	a = (struct area){ .speed = 500 };
	CHECK(!area_go(&a, &h) && near(a.at, 0));
}

static void test_reveal(void)
{
	struct area a = { 0 };
	struct area_hand h = { .passed = 0.01f };

	CHECK(!area_reveal(&a, 20, 40, 0, 100, 3, 1) && !a.moving);
	CHECK(area_reveal(&a, 150, 170, 0, 100, 3, 1) && near(a.to, 73));

	double now = 1;
	float last = 0;

	while (a.moving && now < 3) {
		now += 0.01;
		h.now = now;
		area_go(&a, &h);
		CHECK(a.at >= last);
		last = a.at;
	}
	CHECK(near(a.at, 73) && now < 1.13);
	CHECK(area_reveal(&a, -30, -10, 0, 100, 3, 1) && near(a.to, 40));
	// The wheel stops it.
	CHECK(area_wheel(&a, -10, 500) && !a.moving && near(a.at, 83));
}

static void test_wheel(void)
{
	struct area a = { .at = 0 };

	CHECK(!area_wheel(&a, 10, 200));
	CHECK(area_wheel(&a, -10, 200) && near(a.at, 10));
	a.at = 200;
	CHECK(!area_wheel(&a, -10, 200));
	a.at = 220;
	area_limit(&a, 200);
	CHECK(near(a.at, 200));
	area_limit(&a, -5);
	CHECK(near(a.at, 0));
}

static void test_bar(void)
{
	const struct area_bar b = { 10, 110, 100, 400, 12 };
	struct area a = { .at = 100 };
	struct area_handle h = area_handle_place(&a, &b);

	CHECK(near(h.from, 35) && near(h.until, 60));
	area_pull(&a, &b, 40);
	CHECK(near(a.at, 100));
	area_pull(&a, &b, 50);
	CHECK(near(a.at, 140));
	area_release(&a);
	// Beside the handle its middle goes to the mouse, but not past the end.
	area_pull(&a, &b, 80);
	CHECK(near(a.at, (80 - 12.5f - 10) * 4));
	area_release(&a);
	area_pull(&a, &b, 109);
	CHECK(near(a.at, 300));
	area_release(&a);

	// Of very much the handle is longer than it should be. A press on its end doesn't move it.
	const struct area_bar much = { 10, 110, 100, 100000, 12 };

	a = (struct area){ .at = 50000 };
	h = area_handle_place(&a, &much);
	CHECK(near(h.until - h.from, 12));
	area_pull(&a, &much, h.from + 1);
	CHECK(fabsf(a.at - 50000) < 1);

	// Of nothing it is as long as the bar.
	const struct area_bar none = { 10, 110, 100, 0, 12 };

	a = (struct area){ 0 };
	h = area_handle_place(&a, &none);
	CHECK(near(h.until, 110));
	area_pull(&a, &none, 50);
	area_limit(&a, -100);
	CHECK(near(a.at, 0));
}

static void test_across(void)
{
	const struct area_look fixed = { false, 8, 2, 2 }, floats = { true, 10, 4, 0 };
	struct area_place l = { 88, 100, 100, 1, 1 };
	struct area_across a = area_bar_across(&fixed, &l);

	CHECK(near(area_bar_use(&fixed), 12) && near(area_bar_use(&floats), 0));
	CHECK(near(a.from, 90) && near(a.until, 98));
	l.visible = 95;
	a = area_bar_across(&fixed, &l);
	CHECK(near(a.from, 85) && near(a.until, 93));
	l = (struct area_place){ 100, 100, 200, 1, 0 };
	a = area_bar_across(&floats, &l);
	CHECK(near(a.from, 98) && near(a.until, 100));
	l.wide = 1;
	a = area_bar_across(&floats, &l);
	CHECK(near(a.from, 90));

	const struct color white = { 255, 255, 255, 255 };
	const struct area_bar_colors c = { white, white };

	CHECK(area_bar_shown(&floats, c, false, false, 0).handle.a == 0);
	CHECK(area_bar_shown(&floats, c, false, true, 1).handle.a == 153);
	CHECK(area_bar_shown(&floats, c, true, true, 1).handle.a == 255);
	CHECK(area_bar_shown(&fixed, c, false, false, 0).handle.a == 255);
}

int main(void)
{
	test_rows();
	test_going();
	test_reveal();
	test_wheel();
	test_bar();
	test_across();
	printf("%s\n", failures ? "FAILED" : "area: all ok");
	return failures ? 1 : 0;
}
