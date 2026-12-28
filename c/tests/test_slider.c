// Sliders and bars: which values the mouse and the keys give, and that what is drawn stays in its place. The app's tests
// compare them with egui's.

#include <math.h>
#include <stdio.h>

#include "../ui/bar.h"
#include "../ui/slider.h"

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

// (The knob with its soft edge is a little wider than the rail.)
static bool inside(const struct mesh *m, struct rect r)
{
	for (size_t i = 0; i < m->vertex_count; i++) {
		if (m->vertices[i].x < r.x0 - 3 || m->vertices[i].x > r.x1 + 3 || m->vertices[i].y < r.y0 - 3 || m->vertices[i].y > r.y1 + 3)
			return false;
	}
	return !m->failed && m->vertex_count > 0;
}

static void test_values(void)
{
	const struct rect area = { 10, 0, 110, 20 };
	const struct slider loud = { .least = -20, .most = -5, .area = area };
	const struct slider stars = { .least = 0, .most = 5, .step = 1, .area = area };
	const struct slider none = { .least = 3, .most = 3, .area = area };
	double before = -21;

	CHECK(slider_place(&loud, -20) == 18 && slider_place(&loud, -5) == 102 && slider_place(&loud, -12.5) == 60);
	CHECK(slider_place(&loud, -100) == 18 && slider_place(&loud, 100) == 102 && slider_place(&none, 3) == 60);
	for (float x = 0; x <= 120; x += 0.25f) {
		const double v = slider_value(&loud, x, 1);
		const double n = slider_nearest(&stars, slider_value(&stars, x, 1));

		CHECK(v >= -20 && v <= -5 && v >= before);
		// (Tenths, but near the right end hundredths, as in egui.)
		CHECK(fabs(v * 100 - round(v * 100)) < 1e-9 && (x > 102 || fabs(v * 10 - round(v * 10)) < 1e-9));
		CHECK(n >= 0 && n <= 5 && n == round(n));
		CHECK(slider_value(&none, x, 0) == 3);
		before = v;
	}
	CHECK(slider_value(&loud, 0, 0) == -20 && slider_value(&loud, 200, 0) == -5);
	CHECK(slider_nearest(&stars, 2.6) == 3 && slider_nearest(&stars, 9) == 5 && slider_nearest(&stars, NAN) == 0);
	CHECK(slider_keys(&stars, 2, 1) == 3 && slider_keys(&stars, 2, -2) == 0);
	for (double v = -20; v < -5; v = slider_keys(&loud, v, 1))
		CHECK(slider_keys(&loud, v, 1) > v);
	CHECK(fabs(slider_speed(&loud, -12) - 15.0 / 84) < 1e-4);
}

static void test_picture(void)
{
	const struct rect area = { 10, 0, 110, 20 };
	const struct slider s = { .least = 0, .most = 1, .area = area };
	const struct color grey = color_rgb(0x808080);
	const struct face knob = { .there = true, .fill = grey, .edge = grey, .edge_width = 1, .grow = 1 };
	const struct slider_look look = { .rail = grey, .rail_height = 8, .rail_radius = 2, .knob = { knob, knob, knob, 0.3f, 0 } };

	for (int i = 0; i <= 10; i++) {
		struct mesh m = { 0 };
		const struct paint p = { &m, 1.25f };

		slider_draw(&p, &s, i / 10.0, &look);
		CHECK(inside(&m, area));
		mesh_free(&m);
		bar_draw(&p, area, (float)i / 10, grey, color_rgb(0xffffff));
		CHECK(inside(&m, area));
		mesh_free(&m);
		bar_wait(&p, (struct rect){ 0, 0, 20, 20 }, i * 0.37, grey);
		CHECK(inside(&m, (struct rect){ 0, 0, 20, 20 }));
		mesh_free(&m);
	}
}

int main(void)
{
	test_values();
	test_picture();
	printf("%s\n", failures ? "FAILED" : "slider: all ok");
	return failures ? 1 : 0;
}
