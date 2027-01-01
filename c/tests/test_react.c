// What controls do with the mouse and the keyboard. The app's tests play thousands of random events to egui and to this.

#include <math.h>
#include <stdio.h>

#include "../ui/react.h"

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

enum { PANEL = 1, BUTTON, SLIDER, EDGE, OFF, MENU };

static const struct react_control controls[] = {
	{ PANEL, { 0, 0, 200, 200 }, { 0, 0, 0, 0 }, 0, REACT_DRAG, true },
	{ EDGE, { 98, 0, 102, 200 }, { 0, 0, 0, 0 }, 0, REACT_DRAG, true },
	{ BUTTON, { 10, 10, 60, 30 }, { 0, 0, 0, 0 }, 0, REACT_CLICK, true },
	{ SLIDER, { 10, 50, 90, 70 }, { 0, 0, 0, 0 }, 0, REACT_CLICK | REACT_DRAG, true },
	{ OFF, { 10, 100, 60, 120 }, { 0, 0, 0, 0 }, 0, REACT_CLICK, false },
	{ MENU, { 110, 100, 180, 180 }, { 0, 0, 0, 0 }, 1, REACT_CLICK, true },
};

#define COUNT (sizeof(controls) / sizeof(controls[0]))

static bool begin(struct react *r, double time, const struct react_control *c, size_t count, const struct react_event *e, size_t events)
{
	static const uint64_t layers[] = { 0, 1 };

	for (size_t i = 0; i < count; i++) {
		if (!react_shows(r, &c[i]))
			return false;
	}
	return react_begin(r, time, layers, 2, e, events);
}

static struct reaction ask(const struct react *r, uint64_t id)
{
	const struct react_control *c = &controls[0];

	for (size_t i = 0; i < COUNT; i++) {
		if (controls[i].id == id)
			c = &controls[i];
	}
	return react_to(r, (struct react_who){ .id = id, .senses = c->senses, .enabled = c->enabled });
}

static void play(struct react *r, double time, struct react_event e)
{
	CHECK(begin(r, time, controls, COUNT, &e, 1));
}

static struct react_event move(float x, float y)
{
	return (struct react_event){ .kind = REACT_MOVE, .at = { x, y } };
}

static struct react_event button(float x, float y, bool pressed)
{
	return (struct react_event){ .kind = REACT_BUTTON, .at = { x, y }, .pressed = pressed };
}

static void test_click(void)
{
	struct react *r = react_new();

	play(r, 1, move(20, 20));
	CHECK(ask(r, BUTTON).hovered && !ask(r, BUTTON).held && !ask(r, SLIDER).hovered);
	// Just beside it is near enough, as nothing else that clicks is there.
	play(r, 1.1, move(63, 20));
	CHECK(ask(r, BUTTON).hovered);
	play(r, 1.2, move(70, 20));
	CHECK(!ask(r, BUTTON).hovered);

	play(r, 2, button(20, 20, true));
	CHECK(ask(r, BUTTON).held && !ask(r, BUTTON).clicked);
	play(r, 2.1, button(23, 20, false));
	CHECK(ask(r, BUTTON).clicked && !ask(r, BUTTON).held && ask(r, BUTTON).at.x == 23);
	CHECK(react_clicks(r, 0, 1) && !react_clicks(r, 0, 2) && !react_clicks(r, 1, 1) && !react_clicks(r, 99, 1) && !react_clicks(r, 0, 99));
	play(r, 2.15, button(23, 20, true));
	play(r, 2.2, button(23, 20, false));
	CHECK(ask(r, BUTTON).clicked && react_clicks(r, 0, 2));
	play(r, 2.3, move(23, 20));
	CHECK(!ask(r, BUTTON).clicked && !react_clicks(r, 0, 1) && !react_clicks(r, 0, 2));

	// Too far, and too long.
	play(r, 4, button(20, 20, true));
	play(r, 4.05, move(30, 20));
	play(r, 4.1, button(30, 20, false));
	CHECK(!ask(r, BUTTON).clicked);
	play(r, 5, button(20, 20, true));
	play(r, 6, button(20, 20, false));
	CHECK(!ask(r, BUTTON).clicked);

	// Not enabled.
	play(r, 7, button(20, 110, true));
	play(r, 7.1, button(20, 110, false));
	CHECK(!ask(r, OFF).clicked && !ask(r, OFF).hovered && ask(r, OFF).inside);
	react_free(r);
}

static void test_drag(void)
{
	struct react *r = react_new();

	play(r, 1, button(20, 60, true));
	CHECK(ask(r, SLIDER).held && !ask(r, SLIDER).dragged && ask(r, SLIDER).has_at);
	CHECK(react_dragged(r) == 0);
	play(r, 1.1, move(22, 60));
	CHECK(!ask(r, SLIDER).dragged);
	play(r, 1.2, move(40, 60));
	CHECK(ask(r, SLIDER).drag_started && ask(r, SLIDER).dragged);
	CHECK(react_dragged(r) == SLIDER);
	// Also outside of it, and outside the window; and nothing else is hovered.
	play(r, 1.3, move(20, 20));
	CHECK(ask(r, SLIDER).dragged && !ask(r, SLIDER).drag_started && !ask(r, BUTTON).hovered && ask(r, BUTTON).inside);
	play(r, 1.4, button(-50, 20, false));
	CHECK(ask(r, SLIDER).drag_stopped && !ask(r, SLIDER).dragged && ask(r, SLIDER).at.x == -50);
	CHECK(react_dragged(r) == 0);
	play(r, 1.5, move(20, 20));
	CHECK(ask(r, BUTTON).hovered && !ask(r, SLIDER).drag_stopped);

	// Escape ends it.
	play(r, 2, button(20, 60, true));
	play(r, 2.1, move(60, 60));
	play(r, 2.2, (struct react_event){ .kind = REACT_STOP });
	CHECK(ask(r, SLIDER).drag_stopped && !ask(r, SLIDER).dragged);
	play(r, 2.3, button(60, 60, false));
	react_free(r);
}

static void test_over(void)
{
	struct react *r = react_new();

	// What can only be dragged is dragged at once; the thin edge is reached next to what is wider.
	play(r, 1, button(100, 90, true));
	CHECK(ask(r, EDGE).dragged && !ask(r, PANEL).dragged);
	play(r, 1.1, button(100, 90, false));
	// The menu covers the panel.
	play(r, 2, move(150, 150));
	CHECK(ask(r, MENU).hovered && !ask(r, PANEL).hovered);
	play(r, 3, (struct react_event){ .kind = REACT_LEAVE });
	play(r, 3.1, (struct react_event){ .kind = REACT_LEAVE });
	CHECK(!ask(r, MENU).hovered && !ask(r, MENU).inside);
	react_free(r);
}

static void test_keyboard(void)
{
	struct react *r = react_new();
	const struct react_who who = { .id = BUTTON, .senses = REACT_CLICK, .enabled = true, .focused = true, .enter = true };
	struct react_who other = who;
	const struct react_event press = button(20, 20, true);

	play(r, 1, move(150, 20));
	CHECK(react_to(r, who).key_clicked && !react_to(r, who).clicked && !react_to(r, who).loses_focus);
	other.enabled = false;
	CHECK(!react_to(r, other).key_clicked && react_to(r, other).loses_focus);
	other = who;
	other.focused = false;
	CHECK(!react_to(r, other).key_clicked);
	CHECK(begin(r, 2, &controls[2], 1, &press, 1));
	CHECK(!react_to(r, who).loses_focus);
	play(r, 2.1, button(20, 20, false));
	play(r, 3, button(150, 20, true));
	CHECK(react_to(r, who).loses_focus);
	react_free(r);
}

// A control that is gone, no controls, and values that make no sense.
static void test_odd(void)
{
	struct react *r = react_new();
	const struct react_control odd[] = {
		{ 7, { NAN, 0, 50, 50 }, { 0, 0, 0, 0 }, 0, REACT_CLICK, true },
		{ 8, { 50, 50, 0, 0 }, { 0, 0, 0, 0 }, 0, REACT_CLICK, true },
		{ 9, { -INFINITY, -INFINITY, INFINITY, INFINITY }, { 0, 0, 0, 0 }, 0, 0xffffffff, true },
		{ 0, { 0, 0, 50, 50 }, { 0, 0, 0, 0 }, 0, REACT_CLICK, true },
	};
	struct react_event e[] = { button(20, 20, true), { .kind = REACT_BUTTON, .button = 77, .pressed = true }, { .kind = 99 }, button(NAN, NAN, false) };

	play(r, 1, button(20, 20, true));
	CHECK(begin(r, 1.1, NULL, 0, &e[3], 1));
	CHECK(!ask(r, BUTTON).clicked && !ask(r, BUTTON).hovered);
	CHECK(begin(r, 2, odd, 4, e, 4));
	CHECK(begin(r, NAN, odd, 4, e, 4));
	CHECK(begin(r, 1, odd, 4, NULL, 0));
	CHECK(!react_to(r, (struct react_who){ .senses = REACT_CLICK, .enabled = true, .focused = true, .enter = true }).key_clicked);
	react_free(r);
	react_free(NULL);
}

// Shown in any order, more than once, and very many.
static void test_list(void)
{
	struct react *r = react_new();
	const uint64_t layers[] = { 1, 2 };
	struct react_control front = { 1, { 0, 0, 50, 50 }, { 0, 0, 0, 0 }, 2, REACT_CLICK, true }, back = { 2, { 0, 0, 50, 50 }, { 0, 0, 0, 0 }, 1, REACT_CLICK, true };
	struct react_control nowhere = { 3, { 0, 0, 50, 50 }, { 0, 0, 0, 0 }, 9, REACT_CLICK, true }, c;
	const struct react_event at = move(20, 20);
	const struct react_who who = { .id = 1, .senses = REACT_CLICK, .enabled = true };

	CHECK(!react_find(r, 1, &c));
	CHECK(react_shows(r, &front) && react_shows(r, &back) && react_shows(r, &nowhere));
	CHECK(react_begin(r, 1, layers, 2, &at, 1));
	CHECK(react_to(r, who).hovered);
	CHECK(react_find(r, 1, &c) && c.layer == 2);

	// The same one somewhere else, and it can be dragged as well.
	front.senses = REACT_DRAG;
	front.area.x0 = front.whole.x0 = 30;
	front.whole.x1 = 50;
	back.enabled = false;
	CHECK(react_shows(r, &back) && react_shows(r, &front));
	front.senses = REACT_CLICK;
	CHECK(react_shows(r, &front));
	CHECK(react_find(r, 1, &c) && c.senses == (REACT_CLICK | REACT_DRAG) && c.area.x0 == 30 && c.whole.x1 == 50);
	CHECK(react_find(r, 3, &c));
	CHECK(react_begin(r, 2, layers, 2, NULL, 0));
	CHECK(!react_to(r, who).inside && !react_find(r, 3, &c));

	for (uint64_t id = 1; id <= 3000; id++) {
		c = (struct react_control){ id << 7, { (float)id * 10, 0, (float)id * 10 + 8, 8 }, { 0, 0, 0, 0 }, 1, REACT_CLICK, true };
		CHECK(react_shows(r, &c));
	}
	CHECK(react_find(r, 2999 << 7, &c) && c.area.x0 == 29990);
	CHECK(react_begin(r, 3, layers, 2, &(struct react_event){ .kind = REACT_MOVE, .at = { 20004, 4 } }, 1));
	CHECK(react_to(r, (struct react_who){ .id = 2000 << 7, .senses = REACT_CLICK, .enabled = true }).hovered);
	react_free(r);
}

int main(void)
{
	test_click();
	test_drag();
	test_over();
	test_keyboard();
	test_odd();
	test_list();
	if (failures > 0)
		return 1;
	printf("reactions ok\n");
	return 0;
}
