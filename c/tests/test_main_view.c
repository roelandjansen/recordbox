// The panels of the main window.

#include <stdio.h>
#include <stdlib.h>

#include "../ui/main_view.h"

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #x); exit(1); } } while (0)

static float high(struct rect r)
{
	return r.y1 - r.y0;
}

// They are as wide as the window, follow each other and fill it.
static void check_filled(const struct main_view *v, const struct main_places *p)
{
	const struct rect all[] = { p->menubar, p->header, p->recorder, p->player, p->browser, p->footer };
	float y = v->window.y0;

	for (size_t i = 0; i < sizeof(all) / sizeof(*all); i++) {
		CHECK(all[i].x0 == v->window.x0 && all[i].x1 == v->window.x1);
		CHECK(all[i].y0 == y && all[i].y1 >= y);
		y = all[i].y1;
	}
	CHECK(y == v->window.y1);
}

static void test_screens(void)
{
	struct main_view v = { .window = { 0, 0, 1512, 943 }, .player = 256 };
	struct main_places p;

	main_view_place(&v, &p);
	check_filled(&v, &p);
	CHECK(high(p.menubar) == 22 && high(p.header) == 28 && high(p.recorder) == 0 && p.player.y1 == 306 && high(p.footer) == 26);
	v.recorder_export = true;
	main_view_place(&v, &p);
	CHECK(high(p.recorder) == 44 && p.player.y1 == 350);
	v.browser_only = true;
	main_view_place(&v, &p);
	CHECK(high(p.player) == 0 && high(p.browser) == 943 - 94 - 26);

	// (PERFORMANCE has its own recorder, and always players.)
	v.screen = MAIN_PERFORMANCE;
	main_view_place(&v, &p);
	CHECK(high(p.recorder) == 0 && high(p.player) == 256 && high(p.footer) == 28);
	v.browse = true;
	main_view_place(&v, &p);
	CHECK(high(p.footer) == 26);
	v.browse = false;
	v.recorder = true;
	main_view_place(&v, &p);
	CHECK(high(p.footer) == 26);

	v = (struct main_view){ .window = v.window, .screen = MAIN_EDIT, .browser = true };
	main_view_place(&v, &p);
	check_filled(&v, &p);
	CHECK(high(p.player) == 293 && high(p.footer) == 28);
	v.browser = false;
	main_view_place(&v, &p);
	CHECK(high(p.browser) == 0 && p.player.y1 == 943 - 28);
}

// Also in a window that is too small, or has odd sizes.
static void test_sizes(void)
{
	for (int i = 0; i < 20000; i++) {
		struct main_view v = {
			.window = { 0, 0, (float)(i % 1700), (float)(i % 1201) * 0.8125f }, .screen = (enum main_screen)(i % 3),
			.browse = i & 4, .recorder = i & 8, .recorder_export = i & 16, .browser_only = i & 32, .browser = i & 64, .player = (float)(i % 397) * 1.37f,
		};
		struct main_places p;

		main_view_place(&v, &p);
		check_filled(&v, &p);
	}
}

int main(void)
{
	test_screens();
	test_sizes();
	printf("ok (the panels of the main window)\n");
	return 0;
}
