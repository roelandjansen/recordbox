// Shapes and controls as triangles: sizes, edges, and values that make no sense. The app's tests compare them with egui's.

#include <math.h>
#include <stdio.h>

#include "../ui/controls.h"
#include "../ui/signs.h"
#include "../ui/theme.h"

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

// How much is covered, a half covered place as half, in square points.
static double covered(const struct mesh *m)
{
	double sum = 0;

	for (size_t i = 0; i + 2 < m->index_count; i += 3) {
		const struct vertex *a = &m->vertices[m->indices[i]];
		const struct vertex *b = &m->vertices[m->indices[i + 1]];
		const struct vertex *c = &m->vertices[m->indices[i + 2]];
		const double area = fabs((double)(b->x - a->x) * (c->y - a->y) - (double)(c->x - a->x) * (b->y - a->y)) / 2;

		sum += area * (a->color.a + b->color.a + c->color.a) / (3 * 255);
	}
	return sum;
}

static bool sound(const struct mesh *m)
{
	bool ok = !m->failed && m->index_count % 3 == 0;

	for (size_t i = 0; i < m->index_count; i++)
		ok = ok && m->indices[i] < m->vertex_count;
	return ok;
}

static bool near(double a, double b, double off)
{
	return fabs(a - b) <= off;
}

static void test_shapes(void)
{
	const struct color white = color_rgb(0xffffff);
	const struct point line[] = { { 10, 10 }, { 60, 10 }, { 60, 40 } };
	struct mesh m = { 0 };

	for (float scale = 1; scale <= 3; scale += 0.5f) {
		const struct paint p = { &m, scale };

		mesh_clear(&m);
		paint_rect(&p, (struct rect){ 10, 10, 50, 30 }, 0, white);
		CHECK(sound(&m) && near(covered(&m), 40 * 20, 1));

		mesh_clear(&m);
		paint_circle(&p, (struct point){ 40, 40 }, 20, white);
		CHECK(sound(&m) && near(covered(&m), 3.1416 * 400, 5));

		mesh_clear(&m);
		paint_outline(&p, (struct rect){ 10, 10, 50, 30 }, 0, 2, white);
		CHECK(sound(&m) && near(covered(&m), 2 * (40 + 20) * 2, 4));

		mesh_clear(&m);
		paint_line(&p, line, 3, 2, white);
		CHECK(sound(&m) && near(covered(&m), 80 * 2, 6));

		mesh_clear(&m);
		paint_gradient(&p, (struct rect){ 0, 0, 10, 10 }, white, COLOR_NONE);
		CHECK(sound(&m) && near(covered(&m), 50, 0.1));
	}
	mesh_free(&m);
}

static void test_signs(void)
{
	const struct color white = color_white(255), gray = color_rgb(0x202020);
	const struct rect r = { 10, 20, 34, 44 };
	const struct point c = { 22, 32 };

	for (int i = 0; i < 14; i++) {
		struct mesh m = { 0 };
		const struct paint p = { &m, 1.25f };

		switch (i) {
		case 0: sign_fold(&p, r, white); break;
		case 1: sign_two_windows(&p, r, white, gray); break;
		case 2: sign_search_list(&p, r, white, gray); break;
		case 3: sign_plus(&p, c, white, gray); break;
		case 4: sign_plus_small(&p, c, white, gray); break;
		case 5: sign_again(&p, r, white); break;
		case 6: sign_cross(&p, r, 1.2f, white); break;
		case 7: sign_eject(&p, c, white); break;
		case 8: sign_tag_list(&p, c, white, gray); break;
		case 9: sign_color(&p, r, white, gray); break;
		case 10: sign_color(&p, r, COLOR_NONE, gray); break;
		case 11: sign_played(&p, r, 20, white); break;
		default: sign_tag_box(&p, c, i == 12 ? SIGN_TAG_SOME : SIGN_TAG_ALL, i == 12);
		}
		CHECK(sound(&m) && m.index_count);
		for (size_t v = 0; v < m.vertex_count; v++)
			CHECK(m.vertices[v].x >= 7 && m.vertices[v].x <= 37 && m.vertices[v].y >= 17 && m.vertices[v].y <= 47);	// (sharp corners stick out)
		mesh_free(&m);
	}
}

static void test_nothing(void)
{
	const struct color white = color_rgb(0xffffff);
	const struct point points[PAINT_POINTS + 1] = { { 0, 0 } };
	struct mesh m = { 0 };
	const struct paint p = { &m, 1 };

	paint_rect(&p, (struct rect){ 5, 5, 5, 50 }, 3, white);
	paint_rect(&p, (struct rect){ 5, 5, 50, 50 }, 3, COLOR_NONE);
	paint_circle(&p, (struct point){ 5, 5 }, 0, white);
	paint_circle(&p, (struct point){ 5, 5 }, -4, white);
	paint_outline(&p, (struct rect){ 5, 5, 50, 50 }, 0, 0, white);
	paint_polygon(&p, points, 2, white);
	paint_polygon(&p, points, PAINT_POINTS + 1, white);
	paint_line(&p, points, 1, 2, white);
	CHECK(m.vertex_count == 0 && m.index_count == 0);

	// Turned inside out, all in one place, and not a number: anything may come, but no crash.
	paint_rect(&p, (struct rect){ 50, 50, 5, 5 }, 3, white);
	paint_rect(&p, (struct rect){ NAN, 0, 5, INFINITY }, 3, white);
	paint_circle(&p, (struct point){ NAN, 5 }, NAN, white);
	paint_polygon(&p, points, PAINT_POINTS, white);
	paint_line(&p, points, PAINT_POINTS, 3, white);
	CHECK(sound(&m));
	mesh_free(&m);
}

static void test_colors(void)
{
	const struct color a = color_rgb(0x102030);
	const struct color b = color_rgb(0xf0e0d0);
	const struct color none = color_fade(a, 0);

	CHECK(a.r == 0x10 && a.g == 0x20 && a.b == 0x30 && a.a == 255);
	CHECK(color_same(color_mix(a, b, 0), a) && color_same(color_mix(a, b, 1), b) && color_same(color_fade(a, 1), a));
	CHECK(color_same(none, COLOR_NONE) && color_white(255).r == 255 && color_white(0).a == 0);
	for (uint32_t v = 0; v < 256; v++) {
		const uint32_t rgb = v << 16 | v << 8 | v;

		CHECK(color_same(theme_gray(rgb, false), color_rgb(rgb)));
		CHECK(theme_gray(rgb, true).a == 255);
	}
	CHECK(color_same(theme_gray(0x1e1e1e, true), color_rgb(0xf0f0f0)) && color_same(theme_gray(0x1473eb, true), color_rgb(0x1473eb)));
}

static void test_controls(void)
{
	struct mesh m = { 0 };

	for (int i = 0; i < 4; i++) {
		const struct look l = { { &m, 1.5f }, i & 1, i & 2 };

		for (float on = -0.5f; on <= 1.5f; on += 0.25f) {
			mesh_clear(&m);
			control_switch(&l, (struct point){ 1, 2 }, 19, on, on);
			control_radio(&l, (struct point){ 1, 2 }, 19, on);
			control_check(&l, (struct point){ 1, 2 }, 16, on);
			control_slider(&l, (struct rect){ 1, 2, 100, 22 }, 50, on);
			control_button(&l, (struct rect){ 1, 2, 100, 22 }, on, on);
			control_arrow(&l, (struct rect){ 1, 2, 100, 22 }, 6, on > 0);
			control_hint(&l, (struct rect){ 1, 2, 15, 14 });
			CHECK(sound(&m) && m.vertex_count > 100);
		}
	}
	mesh_free(&m);
}

int main(void)
{
	test_shapes();
	test_nothing();
	test_colors();
	test_controls();
	test_signs();
	printf("%s\n", failures ? "FAILED" : "paint: all ok");
	return failures ? 1 : 0;
}
