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

enum { KEY_LIST = 1, DEVICE_LIST, PANEL, INNER, OTHER_INNER };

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
	struct list l = { .open = { KEY_LIST }, .count = 1 };

	list_end(&l, KEY_LIST, &in);
	return list_is_open(&l, KEY_LIST);
}

static void test_open(void)
{
	struct list l = { 0 };

	CHECK(!list_is_open(&l, KEY_LIST) && !list_is_open(&l, 0));
	list_toggle(&l, 0, KEY_LIST);
	CHECK(list_is_open(&l, KEY_LIST));
	// Only one is open.
	list_toggle(&l, 0, DEVICE_LIST);
	CHECK(list_is_open(&l, DEVICE_LIST) && !list_is_open(&l, KEY_LIST));
	list_toggle(&l, 0, DEVICE_LIST);
	CHECK(!list_is_open(&l, DEVICE_LIST));
	list_open(&l, 0, KEY_LIST);
	list_open(&l, 0, KEY_LIST);
	CHECK(list_is_open(&l, KEY_LIST));
	list_close(&l, KEY_LIST);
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

// A panel from (0, 20) to (300, 150) with a field in it, whose list reaches below the panel.
static struct list after_inside(bool clicked, float x, float y, bool escape)
{
	struct list l = { .open = { PANEL, INNER }, .count = 2 };
	struct list_input in = click(x, y);

	in.clicked = clicked;
	in.escape = escape;
	in.field.area = (struct rect){ 10, 100, 110, 120 };
	in.list.area = (struct rect){ 10, 120, 110, 220 };
	list_end(&l, INNER, &in);
	in.stays = true;
	in.field.area = (struct rect){ 0, 0, 20, 20 };
	in.list.area = (struct rect){ 0, 20, 300, 150 };
	list_end(&l, PANEL, &in);
	CHECK(!l.keep);
	return l;
}

static void test_inside(void)
{
	struct list l = { 0 };

	list_toggle(&l, 0, PANEL);
	list_toggle(&l, PANEL, INNER);
	CHECK(list_is_open(&l, PANEL) && list_is_open(&l, INNER));
	list_toggle(&l, PANEL, OTHER_INNER);
	CHECK(list_is_open(&l, PANEL) && !list_is_open(&l, INNER) && list_is_open(&l, OTHER_INNER));
	list_toggle(&l, PANEL, OTHER_INNER);
	CHECK(l.count == 1);
	list_toggle(&l, PANEL, INNER);
	list_toggle(&l, 0, PANEL);
	CHECK(l.count == 0);
	list_open(&l, 0, PANEL);
	list_open(&l, PANEL, INNER);
	list_open(&l, 0, KEY_LIST);
	CHECK(l.count == 1 && list_is_open(&l, KEY_LIST));
	for (uint64_t i = 1; i < 10; i++)
		list_open(&l, i, i + 1);
	CHECK(l.count == LIST_LEVELS);
	list_close_all(&l);
	CHECK(l.count == 0);

	CHECK(after_inside(false, 50, 200, false).count == 2);
	// On an item, also where that is outside the panel: the panel stays.
	CHECK(after_inside(true, 50, 200, false).count == 1);
	CHECK(after_inside(true, 50, 140, false).count == 1);
	// On the field, which has done its part already, and on the panel.
	CHECK(after_inside(true, 50, 110, false).count == 2);
	CHECK(after_inside(true, 200, 60, false).count == 1);
	// Beside both.
	CHECK(after_inside(true, 280, 200, false).count == 0);
	// Escape is for the inner one.
	CHECK(after_inside(false, 280, 200, true).count == 1);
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
	test_inside();
	test_side();
	printf("%s\n", failures ? "list: FAILED" : "list: ok");
	return failures != 0;
}
