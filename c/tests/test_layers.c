// Which layer is before which other, and where they are.

#include <stdio.h>
#include <stdlib.h>

#include "../ui/layers.h"

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #x); exit(1); } } while (0)

static const struct layer back = { 1, LAYER_BACK };
static const struct rect window = { 0, 0, 800, 600 };
static double now;

static struct layer_ask ask(uint64_t id, uint32_t kind, float x, float y)
{
	return (struct layer_ask){
		.layer = { id, kind }, .at = { x, y }, .size = { 300, 1000 }, .window = window, .time = now, .picture = 0.02f, .fade = 0.1f,
	};
}

static struct layer_place show(struct layers *l, const struct layer_ask *a, float wide, float high)
{
	struct layer_place p = layers_place(l, a);

	layers_drawn(l, a->layer.id, (struct point){ wide, high });
	return p;
}

static void picture(struct layers *l)
{
	layers_end(l);
	now += 0.02;
	layers_begin(l, back, window);
}

static uint64_t under(const struct layers *l, float x, float y)
{
	struct layer a = { 0, 0 };

	return layers_under(l, (struct point){ x, y }, &a) ? a.id : 0;
}

static void test_places(struct layers *l)
{
	struct layer_ask a = ask(2, LAYER_MIDDLE, 100, 100);
	struct layer_place p;
	struct rect r;

	CHECK(!layers_find(l, 2, &r));
	p = show(l, &a, 200, 50);
	// As high as the window at the most, for as long as it is not known.
	CHECK(p.measures && p.area.x0 == 100 && p.area.x1 == 400 && p.area.y0 == 0 && p.area.y1 == 600 && p.raised);
	picture(l);
	a.time = now;
	p = show(l, &a, 200, 50);
	CHECK(!p.measures && !p.raised && p.area.x0 == 100 && p.area.y0 == 100 && p.area.x1 == 300 && p.area.y1 == 150);
	CHECK(p.shows > 0.4f && p.shows < 0.6f);
	CHECK(layers_find(l, 2, &r) && r.x1 == 300);

	// Its lower right corner there; then out of the window.
	a.corner = (struct point){ 1, 1 };
	p = layers_place(l, &a);
	CHECK(p.area.x0 == 0 && p.area.x1 == 200 && p.area.y0 == 50);
	a.corner = (struct point){ 0, 0 };
	a.at = (struct point){ 790, -30 };
	p = layers_place(l, &a);
	CHECK(p.area.x0 == 600 && p.area.y0 == 0);
	a.middle = true;
	a.at = (struct point){ 0, -20 };
	a.time = now + 1;
	p = layers_place(l, &a);
	CHECK(p.area.x0 == 300 && p.area.y0 == 255 && p.shows == 1);
}

static void test_order(struct layers *l)
{
	struct layer_ask a = ask(10, LAYER_MIDDLE, 0, 0), b = ask(11, LAYER_MIDDLE, 50, 0), menu = ask(12, LAYER_FRONT, 0, 0);
	struct layer x;
	struct rect r;

	for (int i = 0; i < 3; i++) {
		show(l, &menu, 20, 20);
		show(l, &a, 100, 100);
		show(l, &b, 100, 100);
		picture(l);
	}
	CHECK(under(l, 10, 10) == 12 && under(l, 70, 50) == 11 && under(l, 20, 50) == 10 && under(l, 500, 500) == 1 && !under(l, 900, 0));
	// A click brings it to the front of its kind.
	a.pressed = true;
	a.mouse = (struct point){ 20, 50 };
	CHECK(show(l, &a, 100, 100).raised);
	show(l, &b, 100, 100);
	show(l, &menu, 20, 20);
	picture(l);
	CHECK(under(l, 70, 50) == 10 && under(l, 10, 10) == 12);
	// What is not shown any more is not there, after a picture.
	picture(l);
	CHECK(under(l, 70, 50) == 1);
	a.pressed = false;
	a.stays = a.touched = true;
	a.at = (struct point){ 5, 7 };
	show(l, &a, 100, 100);
	CHECK(show(l, &a, 100, 100).raised && layers_find(l, 10, &r) && r.x0 == 10 && r.y1 == 114);
	picture(l);
	layers_raise(l, (struct layer){ 11, LAYER_MIDDLE });
	layers_end(l);
	CHECK(under(l, 70, 50) == 11);
	CHECK(layers_get(l, 0, &x) && x.id == 1 && !layers_get(l, 99, &x));
}

int main(void)
{
	struct layers *l = layers_new();

	CHECK(l);
	layers_begin(l, back, window);
	test_places(l);
	picture(l);
	test_order(l);
	for (uint64_t id = 100; id < 200; id++) {
		struct layer_ask a = ask(id, LAYER_TIP, 0, 0);

		show(l, &a, 10, 10);
	}
	picture(l);
	CHECK(under(l, 5, 5) == 199);
	layers_free(l);
	layers_free(NULL);
	printf("ok (the layers of a window)\n");
	return 0;
}
