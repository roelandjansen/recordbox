// When tips show, and where. The app's tests play thousands of random events to egui's tips and to these.

#include <stdio.h>

#include "../ui/tip.h"

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

enum { WINDOW = 1, OTHER_WINDOW, LAYER, OTHER_LAYER, KNOB, SWITCH };

static const struct rect screen = { 0, 0, 300, 200 };
static const struct rect knob = { 10, 20, 50, 40 };

// It has been on the control for this long.
static struct tip_mouse rests(double time, float since)
{
	return (struct tip_mouse){
		.time = time,
		.since_click = 100,
		.since_move = since,
		.since_scroll = 100,
		.still = true,
		.hovered = true,
		.inside = true,
		.delay = 0.5f,
		.again = 0.2f,
	};
}

static bool wanted(const struct tips *t, uint64_t id, struct tip_mouse mouse)
{
	float wait;

	return tips_wanted(t, WINDOW, LAYER, id, &mouse, &wait);
}

static void show(struct tips *t, uint64_t id, double time)
{
	const struct tip_place p = tips_place(t, WINDOW, LAYER, id, time, knob, (struct point){ 60, 20 }, screen, false);

	tips_drawn(t, WINDOW, id, (struct rect){ p.at.x, p.at.y, p.at.x + 60, p.at.y + 20 });
}

static void test_when(void)
{
	struct tips t = { 0 };
	struct tip_mouse mouse = rests(10, 0.2f);
	float wait;

	tips_begin(&t, WINDOW);
	CHECK(!tips_wanted(&t, WINDOW, LAYER, KNOB, &mouse, &wait) && wait > 0.29f && wait < 0.31f);
	mouse = rests(10, 0.6f);
	CHECK(tips_wanted(&t, WINDOW, LAYER, KNOB, &mouse, &wait) && wait < 0);
	mouse.dragging = true;
	CHECK(!wanted(&t, KNOB, mouse));
	mouse = rests(10, 0.6f);
	mouse.since_click = 0.6f;
	CHECK(!wanted(&t, KNOB, mouse));
	mouse = rests(10, 0.6f);
	mouse.still = false;
	CHECK(!tips_wanted(&t, WINDOW, LAYER, KNOB, &mouse, &wait) && wait == 0);
	mouse = rests(10, 0.6f);
	mouse.since_scroll = 0.1f;
	CHECK(!tips_wanted(&t, WINDOW, LAYER, KNOB, &mouse, &wait) && wait > 0.39f && wait < 0.41f);

	// One that shows stays, also while the mouse moves on it, and there is no other one.
	show(&t, KNOB, 10);
	tips_begin(&t, WINDOW);
	CHECK(wanted(&t, KNOB, rests(10.1, 0)));
	CHECK(!wanted(&t, SWITCH, rests(10.1, 0)));
	// The next one shows at once, and later not.
	tips_begin(&t, WINDOW);
	CHECK(wanted(&t, SWITCH, rests(10.1, 0)));
	CHECK(!wanted(&t, SWITCH, rests(10.4, 0)));
}

static void test_menu(void)
{
	struct tips t = { 0 };
	struct tip_mouse mouse = rests(10, 1);
	float wait;

	tips_begin(&t, WINDOW);
	tips_menu(&t, WINDOW, LAYER);
	CHECK(wanted(&t, KNOB, mouse));
	tips_begin(&t, WINDOW);
	CHECK(!wanted(&t, KNOB, mouse));
	CHECK(tips_wanted(&t, WINDOW, OTHER_LAYER, KNOB, &mouse, &wait));
	CHECK(tips_wanted(&t, OTHER_WINDOW, LAYER, KNOB, &mouse, &wait));
	tips_begin(&t, OTHER_WINDOW);
	CHECK(!wanted(&t, KNOB, mouse));
	tips_begin(&t, WINDOW);
	CHECK(wanted(&t, KNOB, mouse) && t.count == 0);
}

static struct tip_place place(struct rect control, float width, float height, bool finger)
{
	struct tips t = { 0 };

	return tips_place(&t, WINDOW, LAYER, KNOB, 1, control, (struct point){ width, height }, screen, finger);
}

static void test_where(void)
{
	struct tips t = { 0 };
	struct tip_place p = place(knob, 60, 20, false);

	CHECK(p.at.x == 10 && p.at.y == 44 && !p.right && !p.bottom && p.number == 0);
	p = place((struct rect){ 10, 150, 50, 190 }, 60, 20, false);
	CHECK(p.at.x == 10 && p.at.y == 146 && p.bottom);
	p = place((struct rect){ 10, 100, 50, 120 }, 60, 20, true);
	CHECK(p.at.y == 96 && p.bottom);
	p = place((struct rect){ 10, 0, 50, 200 }, 60, 20, false);
	CHECK(p.at.x == 54 && p.at.y == 0 && !p.right);
	p = place((struct rect){ 100, 0, 290, 200 }, 60, 20, false);
	CHECK(p.at.x == 96 && p.right);
	p = place(screen, 60, 20, false);
	CHECK(p.at.x == 0 && p.at.y == 0);

	// A second one goes below the first.
	show(&t, KNOB, 1);
	p = tips_place(&t, WINDOW, LAYER, KNOB, 1, knob, (struct point){ 60, 20 }, screen, false);
	CHECK(p.at.x == 10 && p.at.y == 68 && p.number == 1);

	// More than there is room for.
	for (uint64_t i = 0; i < 2 * TIPS_MAX; i++)
		show(&t, 100 + i, 1);
	CHECK(t.count == TIPS_MAX);
	tips_menu(&t, WINDOW, LAYER);
	CHECK(t.count == TIPS_MAX);
}

int main(void)
{
	test_when();
	test_menu();
	test_where();
	printf("%s\n", failures ? "tips: FAILED" : "tips: ok");
	return failures != 0;
}
