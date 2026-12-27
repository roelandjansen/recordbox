// Which list is open, and when it closes. The app's tests play thousands of random events to egui's lists and to these.

#include <stdio.h>

#include "../ui/list.h"

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

enum { KEY_LIST = 1, DEVICE_LIST };

static struct list_input click(float x, float y)
{
	return (struct list_input){
		.clicked = true,
		.has_at = true,
		.at = { x, y },
		.field = { { 0, 0, 100, 20 }, false },
		.list = { { 0, 20, 100, 90 }, false },
	};
}

static bool open_after(struct list_input in)
{
	struct list l = { KEY_LIST };

	list_end(&l, &in);
	return list_is_open(&l, KEY_LIST);
}

static void test_open(void)
{
	struct list l = { 0 };

	CHECK(!list_is_open(&l, KEY_LIST) && !list_is_open(&l, 0));
	list_toggle(&l, KEY_LIST);
	CHECK(list_is_open(&l, KEY_LIST));
	// Only one is open.
	list_toggle(&l, DEVICE_LIST);
	CHECK(list_is_open(&l, DEVICE_LIST) && !list_is_open(&l, KEY_LIST));
	list_toggle(&l, DEVICE_LIST);
	CHECK(!list_is_open(&l, DEVICE_LIST));
	list_open(&l, KEY_LIST);
	list_open(&l, KEY_LIST);
	CHECK(list_is_open(&l, KEY_LIST));
	list_close(&l);
	CHECK(!list_is_open(&l, KEY_LIST));
}

static void test_close(void)
{
	struct list_input in = click(50, 10);

	// On the field: that opened it.
	CHECK(open_after(in));
	// On an item.
	in = click(50, 40);
	CHECK(!open_after(in));
	in.stays = true;
	CHECK(open_after(in));
	// Elsewhere.
	in = click(200, 40);
	CHECK(!open_after(in));
	in.stays = true;
	CHECK(!open_after(in));
	in.list.under_mouse = true;
	CHECK(open_after(in));
	in = click(200, 40);
	in.clicked = false;
	CHECK(open_after(in));
	in.escape = true;
	CHECK(!open_after(in));
}

static void test_side(void)
{
	const struct rect screen = { 0, 0, 300, 200 };

	CHECK(list_fits_below(10, 20, 100, screen));
	CHECK(!list_fits_below(100, 20, 100, screen));
	CHECK(!list_fits_below(80, 20, 100, screen));
}

int main(void)
{
	test_open();
	test_close();
	test_side();
	printf("%s\n", failures ? "list: FAILED" : "list: ok");
	return failures != 0;
}
