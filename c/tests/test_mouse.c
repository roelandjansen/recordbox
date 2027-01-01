// What the mouse did since the last picture.

#include <math.h>
#include <stdio.h>
#include <stdlib.h>

#include "../ui/mouse.h"

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #x); exit(1); } } while (0)

static const struct mouse_now *next(struct mouse *m, double time, const struct mouse_event *e, size_t count)
{
	const struct mouse_picture p = { .time = time, .expected = 0.016f, .at_once = true, .page = 500 };

	mouse_begin(m, &p, e, count);
	return mouse_now(m);
}

static struct mouse_event button(float x, float y, uint32_t n, bool pressed)
{
	return (struct mouse_event){ .kind = MOUSE_BUTTON, .at = { x, y }, .button = n, .pressed = pressed };
}

static struct mouse_event move(float x, float y)
{
	return (struct mouse_event){ .kind = MOUSE_MOVE, .at = { x, y } };
}

static void test_click(void)
{
	struct mouse *m = mouse_new();
	struct mouse_event e = move(10, 10);
	const struct mouse_now *now = mouse_now(m);

	CHECK(!now->here && !now->known && isinf(now->since_click) && now->zoom == 1);
	now = next(m, 1, &e, 1);
	CHECK(now->here && now->known && now->last.x == 10 && now->moved.x == 0 && !now->down);
	e = button(12, 10, 0, true);
	now = next(m, 2, &e, 1);
	CHECK(now->down == 1 && now->pressed == 1 && now->held && now->from.x == 12 && now->held_since == 2 && now->moved.x == 2);
	now = next(m, 2.5, NULL, 0);
	CHECK(now->down == 1 && now->pressed == 0 && now->held && !now->clicked);
	e = button(16, 10, 0, false);
	now = next(m, 2.7, &e, 1);
	CHECK(now->down == 0 && now->released == 1 && now->clicked && !now->held && now->since_click == 0);
	now = next(m, 3, NULL, 0);
	CHECK(!now->clicked && !now->released && fabsf(now->since_click - 0.3f) < 1e-6f);

	// Too long, and too far.
	e = button(16, 10, 2, true);
	next(m, 4, &e, 1);
	e.pressed = false;
	now = next(m, 5, &e, 1);
	CHECK(now->released == 4 && !now->clicked);
	next(m, 6, (struct mouse_event[]){ button(16, 10, 0, true), move(30, 10), move(16, 10) }, 3);
	e = button(16, 10, 0, false);
	CHECK(!next(m, 6.1, &e, 1)->clicked);

	// All in one picture; and a button that there is not.
	now = next(m, 7, (struct mouse_event[]){ button(1, 1, 0, true), button(1, 1, 0, false), button(1, 1, 40, true) }, 3);
	CHECK(now->clicked && now->pressed == 1 && now->released == 1 && now->down == 0);
	mouse_free(m);
}

static void test_path(void)
{
	struct mouse *m = mouse_new();
	struct mouse_event e;
	const struct mouse_now *now = NULL;

	for (int i = 0; i < 1000; i++) {
		e = move((float)i * 2, 5);
		now = next(m, 1 + i * 0.01, &e, 1);
	}
	CHECK(fabsf(now->speed.x - 200) < 1 && now->speed.y == 0 && now->heading.x == 1 && now->since_move == 0);
	now = next(m, 11.5, NULL, 0);
	now = next(m, 12, NULL, 0);
	now = next(m, 12.5, NULL, 0);
	CHECK(now->speed.x == 0 && now->heading.x == 0 && now->since_move > 0.9f);

	// It leaves: for one picture it is still known where it was.
	e = (struct mouse_event){ .kind = MOUSE_LEAVE };
	now = next(m, 13, &e, 1);
	CHECK(!now->here && now->known);
	now = next(m, 13.1, NULL, 0);
	CHECK(!now->here && !now->known);
	e = move(3, 3);
	CHECK(next(m, 13.2, &e, 1)->moved.x == 0);
	// Many at the same time.
	for (int i = 0; i < 1000; i++)
		now = next(m, 14, &e, 1);
	CHECK(now->speed.x == 0);
	mouse_free(m);
}

static void test_wheel(void)
{
	struct mouse *m = mouse_new();
	struct mouse_event e = { .kind = MOUSE_WHEEL, .by = { 0, -1 }, .unit = MOUSE_LINES };
	const struct mouse_now *now = next(m, 1, &e, 1);
	float all = now->scroll.y;

	CHECK(now->goes_on);
	CHECK(now->turned.y == -40 && now->scroll.y < -10 && now->scroll.y > -40 && now->since_wheel == 0);
	for (int i = 1; i < 60; i++) {
		now = next(m, 1 + i * 0.016, NULL, 0);
		CHECK(now->turned.y == 0);
		all += now->scroll.y;
	}
	CHECK(!now->goes_on);
	CHECK(fabsf(all + 40) < 0.001f && now->scroll.y == 0 && now->since_wheel > 0.1f);

	// Sideways with Shift; a little from a touch pad is done at once.
	e.sideways = true;
	now = next(m, 3, &e, 1);
	CHECK(now->turned.x == -40 && now->turned.y == 0);
	next(m, 4, NULL, 0);
	e = (struct mouse_event){ .kind = MOUSE_WHEEL, .by = { 0, 3 } };
	for (int i = 0; i < 30; i++)
		next(m, 5 + i * 0.1, NULL, 0);
	now = next(m, 9, &e, 1);
	CHECK(now->scroll.y == 3 && now->scroll.x == 0);

	// With Ctrl it makes things larger.
	e = (struct mouse_event){ .kind = MOUSE_WHEEL, .by = { 0, 1 }, .unit = MOUSE_LINES, .zooms = true };
	now = next(m, 10, &e, 1);
	CHECK(now->zoom > 1 && now->scroll.y == 0);
	e = (struct mouse_event){ .kind = MOUSE_ZOOM, .by = { 2, 0 } };
	for (int i = 0; i < 30; i++)
		next(m, 11 + i * 0.1, NULL, 0);
	CHECK(next(m, 15, &e, 1)->zoom == 2);
	e = (struct mouse_event){ .kind = MOUSE_WHEEL, .by = { 0, 1 }, .unit = MOUSE_PAGES };
	CHECK(next(m, 16, &e, 1)->turned.y == 500);
	mouse_free(m);
}

static void test_time(void)
{
	struct mouse *m = mouse_new();
	struct mouse_picture p = { .time = 2, .expected = 0.016f };

	mouse_begin(m, &p, NULL, 0);
	CHECK(mouse_now(m)->passed == 2 && mouse_now(m)->steady == 0.016f);
	p.time = 2.5;
	p.at_once = true;
	mouse_begin(m, &p, NULL, 0);
	CHECK(mouse_now(m)->passed == 0.5f && mouse_now(m)->steady == 0.5f && mouse_now(m)->time == 2.5);
	mouse_free(m);
	mouse_free(NULL);
}

int main(void)
{
	test_click();
	test_path();
	test_wheel();
	test_time();
	printf("ok (what the mouse did)\n");
	return 0;
}
