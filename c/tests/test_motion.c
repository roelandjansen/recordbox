// Values that go to their targets

#include <math.h>
#include <stdio.h>

#include "../ui/motion.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static bool same(double a, double b)
{
	return fabs(a - b) < 1e-4;
}

static void check_ways(void)
{
	struct motion m = { 0 };
	float v;

	motion_begin(&m, 1, 0.01f);
	CHECK(motion_toward(&m, 1, 0, 0.1f, 0.2f, MOTION_FADE, MOTION_FULL) == 0 && motion_tween(&m, 2, 7, 0.1f, MOTION_MOVE, MOTION_FULL) == 7 && m.active == 0);
	// The first picture already shows a part, as long as one picture.
	motion_begin(&m, 2, 0.01f);
	CHECK(same((double)motion_toward(&m, 1, 1, 0.1f, 0.2f, MOTION_FADE, MOTION_FULL), 1 - 0.9 * 0.9 * 0.9) && m.active == 1);
	motion_begin(&m, 2.04, 0.01f);
	v = motion_toward(&m, 1, 1, 0.1f, 0.2f, MOTION_FADE, MOTION_FULL);
	CHECK(same((double)v, 1 - 0.5 * 0.5 * 0.5));
	// Back from where it is; that is a part of the way, so a part of the time.
	motion_begin(&m, 2.05, 0.01f);
	v = motion_toward(&m, 1, 0, 0.1f, 0.2f, MOTION_FADE, MOTION_FULL);
	CHECK(v > 0.5f && v < 0.95f);
	motion_begin(&m, 2.3, 0.01f);
	CHECK(motion_toward(&m, 1, 0, 0.1f, 0.2f, MOTION_FADE, MOTION_FULL) == 0 && m.active == 0);

	// Nothing takes longer than MOTION_MAX; reduced leaves the places out, and off everything.
	motion_begin(&m, 3, 0.01f);
	v = motion_tween(&m, 2, 9, 5, MOTION_MOVE, MOTION_FULL);
	CHECK(v > 7 && v < 9 && motion_tween(&m, 3, 1, 0.1f, MOTION_MOVE, MOTION_REDUCED) == 1);
	motion_begin(&m, 3.25, 0.01f);
	CHECK(motion_tween(&m, 2, 9, 5, MOTION_MOVE, MOTION_FULL) == 9 && motion_tween(&m, 3, 5, 0.1f, MOTION_MOVE, MOTION_REDUCED) == 5);
	CHECK(motion_toward(&m, 1, 1, 0.1f, 0.1f, MOTION_FADE, MOTION_REDUCED) < 1 && motion_toward(&m, 1, 1, 0.1f, 0.1f, MOTION_FADE, MOTION_OFF) == 1);

	// What is dragged is followed at once.
	CHECK(motion_glide(&m, 4, 10, 4, 0.1f, MOTION_MOVE, MOTION_FULL) == 10 && motion_glide(&m, 4, 11, 4, 0.1f, MOTION_MOVE, MOTION_FULL) == 11);
	v = motion_glide(&m, 4, 40, 4, 0.1f, MOTION_MOVE, MOTION_FULL);
	CHECK(v > 11 && v < 40);
	motion_set(&m, 4, 3);
	CHECK(motion_glide(&m, 4, 3, 4, 0.1f, MOTION_MOVE, MOTION_FULL) == 3);
	CHECK(motion_ease(-1) == 0 && motion_ease(0.5f) == 0.5f && motion_ease(2) == 1);
	motion_free(&m);
}

// As far in the same time, whatever the screen
static void check_follow(void)
{
	float at[2];

	for (int k = 0; k < 2; k++) {
		const int rate = k ? 120 : 60;
		struct motion m = { 0 };

		for (int i = 0; i <= rate / 20; i++) {
			motion_begin(&m, 1 + (double)i / rate, 0.01f);
			at[k] = motion_follow(&m, 1, i ? 100 : 0, 0.03f, 0.01f, MOTION_MOVE, MOTION_FULL);
		}
		// At once when it was not on the screen.
		for (int i = 0; i < 4; i++)
			motion_begin(&m, 3 + i, 0.01f);
		CHECK(motion_follow(&m, 1, 50, 0.03f, 0.01f, MOTION_MOVE, MOTION_FULL) == 50);
		motion_free(&m);
	}
	CHECK(at[0] > 70 && at[0] < 100 && fabsf(at[0] - at[1]) < 3);
}

// Pictures that are made unevenly are shown evenly, and never far from the real time.
static void check_shown(void)
{
	static const double late[] = { 0, 0.004, -0.003, 0.002, -0.004, 0.001 };
	struct motion m = { 0 };
	double least = 1;
	double most = 0;

	for (int i = 0; i < 1200; i++) {
		motion_begin(&m, 1 + i / 120.0 + late[i % 6], 0.01f);
		if (i < 10)
			continue;
		least = fmin(least, m.shown_step);
		most = fmax(most, m.shown_step);
		CHECK(fabs(m.shown - m.now) < 0.021);
	}
	CHECK(least > 0.007 && most < 0.018);
	motion_begin(&m, 100, 0.01f);
	CHECK(m.shown == 100 && m.shown_step == 0);
	motion_free(&m);
}

// Many values; those that are gone are forgotten after a while.
static void check_table(void)
{
	struct motion m = { 0 };

	motion_begin(&m, 1, 0.01f);
	for (uint64_t i = 0; i < 20000; i++)
		motion_set(&m, i * UINT64_C(0x100000000), (float)i);
	CHECK(m.count == 20000);
	for (uint64_t i = 0; i < 20000; i++) {
		if (motion_follow(&m, i * UINT64_C(0x100000000), (float)i + 100, 0.1f, 0.01f, MOTION_MOVE, MOTION_FULL) >= (float)i + 100)
			failures++;
	}
	CHECK(m.count == 20000 && m.active == 20000);
	for (int i = 0; i < 1500; i++) {
		motion_begin(&m, 2 + i, 0.01f);
		motion_set(&m, UINT64_C(0x500000000), 1);
	}
	CHECK(m.count == 1);
	motion_free(&m);
}

int main(void)
{
	check_ways();
	check_follow();
	check_shown();
	check_table();
	printf("%s (motion)\n", failures ? "failed" : "ok");
	return failures != 0;
}
