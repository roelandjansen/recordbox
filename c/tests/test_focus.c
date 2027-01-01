// Which control the keyboard is for.

#include <stdio.h>
#include <stdlib.h>

#include "../ui/focus.h"

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #x); exit(1); } } while (0)

// Three rows of three, 1 to 9.
static void show(struct focus *f, uint64_t without)
{
	for (uint64_t id = 1; id <= 9; id++) {
		float x = (float)((id - 1) % 3) * 50, y = (float)((id - 1) / 3) * 30;

		if (id != without)
			focus_wants(f, id, (struct rect){ x, y, x + 40, y + 20 }, true);
	}
}

static uint64_t press(struct focus *f, uint32_t key)
{
	focus_begin(f, &key, 1);
	show(f, 0);
	focus_end(f);
	focus_begin(f, NULL, 0);
	show(f, 0);
	focus_end(f);
	return focus_now(f);
}

static void test_tab(struct focus *f)
{
	CHECK(press(f, FOCUS_NEXT) == 1);
	CHECK(press(f, FOCUS_NEXT) == 2);
	CHECK(press(f, FOCUS_BACK) == 1);
	// Around, both ways.
	CHECK(press(f, FOCUS_BACK) == 9);
	CHECK(press(f, FOCUS_NEXT) == 1);
	CHECK(press(f, FOCUS_NONE) == 0);
	CHECK(press(f, FOCUS_BACK) == 9);
}

static void test_arrows(struct focus *f)
{
	focus_ask(f, 5);
	CHECK(press(f, FOCUS_UP) == 2);
	CHECK(press(f, FOCUS_UP) == 2);
	CHECK(press(f, FOCUS_RIGHT) == 3);
	CHECK(press(f, FOCUS_DOWN) == 6);
	CHECK(press(f, FOCUS_LEFT) == 5);
}

static void test_kept(struct focus *f)
{
	focus_leave(f, focus_now(f));
	press(f, FOCUS_LEFT);
	focus_ask(f, 5);
	// Not yet in its first picture.
	focus_begin(f, NULL, 0);
	focus_keep(f, 5, FOCUS_KEEP_SIDEWAYS);
	show(f, 0);
	focus_end(f);
	focus_keep(f, 5, FOCUS_KEEP_SIDEWAYS);
	CHECK(press(f, FOCUS_LEFT) == 5);
	CHECK(press(f, FOCUS_UP) == 2);
	CHECK(press(f, FOCUS_LEFT) == 1);
}

static void test_gone(struct focus *f)
{
	focus_ask(f, 4);
	press(f, FOCUS_NONE);
	focus_ask(f, 4);
	focus_leave(f, 3);
	focus_begin(f, NULL, 0);
	show(f, 4);
	focus_end(f);
	CHECK(focus_now(f) == 0 && focus_before(f) == 4);
	// One that comes in the next picture.
	focus_begin(f, NULL, 0);
	show(f, 4);
	focus_ask(f, 4);
	focus_end(f);
	CHECK(focus_now(f) == 4);
	focus_begin(f, NULL, 0);
	show(f, 0);
	focus_end(f);
	CHECK(focus_now(f) == 4);
}

static void test_many(void)
{
	struct focus *f = focus_new();
	uint32_t key = FOCUS_DOWN;

	CHECK(f);
	for (int picture = 0; picture < 2; picture++) {
		focus_begin(f, &key, 1);
		for (uint64_t id = 1; id <= 1000; id++)
			focus_wants(f, id, (struct rect){ 0, (float)id * 10, 50, (float)id * 10 + 8 }, true);
		focus_ask(f, 700);
		focus_end(f);
		CHECK(focus_now(f) == 701);
	}
	focus_free(f);
}

// Controls 1 to 9 are behind a dialog with 11 to 13.
static uint64_t press_behind(struct focus *f, uint32_t key)
{
	for (int picture = 0; picture < 2; picture++) {
		focus_begin(f, &key, picture == 0);
		for (uint64_t id = 1; id <= 13; id++) {
			if (id != 10)
				focus_wants(f, id, (struct rect){ 0, (float)id * 20, 50, (float)id * 20 + 15 }, id > 9);
		}
		focus_end(f);
	}
	return focus_now(f);
}

static void test_dialog(void)
{
	struct focus *f = focus_new();

	CHECK(f);
	CHECK(press_behind(f, FOCUS_NEXT) == 11);
	CHECK(press_behind(f, FOCUS_BACK) == 13);
	CHECK(press_behind(f, FOCUS_NEXT) == 11);
	CHECK(press_behind(f, FOCUS_UP) == 11);
	// One behind it, that was clicked.
	focus_ask(f, 4);
	focus_begin(f, NULL, 0);
	CHECK(focus_now(f) == 4);
	CHECK(press_behind(f, FOCUS_NEXT) == 11);
	focus_ask(f, 4);
	CHECK(press_behind(f, FOCUS_BACK) == 13);
	focus_free(f);
}

int main(void)
{
	struct focus *f = focus_new();

	CHECK(f);
	test_tab(f);
	test_arrows(f);
	test_kept(f);
	test_gone(f);
	focus_free(f);
	focus_free(NULL);
	test_many();
	test_dialog();
	printf("ok (which control the keyboard is for)\n");
	return 0;
}
