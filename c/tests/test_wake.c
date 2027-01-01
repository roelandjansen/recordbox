// When the next picture is due.

#include <math.h>
#include <stdio.h>
#include <stdlib.h>

#include "../ui/wake.h"

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #x); exit(1); } } while (0)
#define PICTURE (1.0 / 60)

static void test_wake(void)
{
	struct wake w = wake_new();

	CHECK(wake_begin(&w) && !w.at_once);
	CHECK(!wake_begin(&w) && w.at_once && isinf(w.wait));
	CHECK(!wake_begin(&w) && !w.at_once);

	// At once: two pictures.
	CHECK(wake_ask(&w, 0, PICTURE) && w.wait == 0);
	CHECK(!wake_ask(&w, 0, PICTURE));
	CHECK(wake_begin(&w) && w.at_once);
	CHECK(!wake_begin(&w) && w.at_once);
	CHECK(!wake_begin(&w) && !w.at_once);

	// Later: one. The soonest counts.
	CHECK(wake_ask(&w, 0.5, PICTURE) && fabs(w.wait - 0.5 + PICTURE) < 1e-9);
	CHECK(!wake_ask(&w, 1, PICTURE) && wake_ask(&w, 0.25, PICTURE));
	CHECK(!wake_begin(&w) && !w.at_once && isinf(w.wait));
	CHECK(wake_ask(&w, 0.001, PICTURE) && w.wait == 0);
	CHECK(!wake_begin(&w) && w.at_once);
	CHECK(!wake_ask(&w, HUGE_VAL, PICTURE));
}

static void test_way(void)
{
	struct wake_way w = { 0 };
	float at, before = 1;

	CHECK(wake_go(&w, true, 1, 0.01f, 0.1f) == 1 && !wake_going(&w));
	CHECK(wake_go(&w, true, 2, 0.01f, 0.1f) == 1 && !wake_going(&w));
	for (int i = 1; i <= 9; i++) {
		at = wake_go(&w, false, 2 + i * 0.01, 0.01f, 0.1f);
		CHECK(at < before && at > 0 && wake_going(&w));
		before = at;
	}
	CHECK(wake_go(&w, false, 2.2, 0.1f, 0.1f) == 0 && !wake_going(&w));
	// After a long pause it still takes its time; with no time to take it is there at once.
	at = wake_go(&w, true, 60, 0.01f, 0.1f);
	CHECK(at > 0 && at < 0.5f && wake_going(&w));
	CHECK(wake_go(&w, true, 60.01, 0.01f, 0) == 1 && wake_go(&w, false, 60.01, 0.01f, 0) == 0);
}

int main(void)
{
	test_wake();
	test_way();
	printf("ok (when the next picture is due)\n");
	return 0;
}
