// What a window shows, and in which order.

#include <stdio.h>
#include <stdlib.h>

#include "../ui/color.h"
#include "../ui/scene.h"

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #x); exit(1); } } while (0)

static const struct scene_look plain = { .opacity = 1 };
static const struct layer back = { 1, LAYER_BACK };
static const struct layer one = { 2, LAYER_MIDDLE };
static const struct layer two = { 3, LAYER_MIDDLE };
static const struct layer tip = { 4, LAYER_TIP };

static uint64_t shown[16];
static size_t shown_count;
static struct color last;

static void show(void *to, const struct scene_shape *s)
{
	CHECK(to == shown && s->vertex_count == 3 && s->index_count == 3 && s->indices[2] == 2 && s->vertices[1].x == (float)s->picture);
	shown[shown_count++] = s->picture;
	last = s->vertices[0].color;
}

static size_t add_in(struct scene *s, struct layer l, uint64_t picture, struct color c, struct scene_look look, size_t *at)
{
	const struct vertex v[3] = { { .color = c }, { .x = (float)picture, .color = c }, { .y = 1, .color = c } };
	const uint32_t n[3] = { 0, 1, 2 };
	const struct scene_shape shape = { { 0, 0, 9, 9 }, picture, v, 3, n, 3 };

	if (!at)
		return scene_add(s, l, &shape, look);
	scene_set(s, l, *at, &shape, look);
	return *at;
}

static size_t add(struct scene *s, struct layer l, uint64_t picture)
{
	return add_in(s, l, picture, color_rgb(0x102030), plain, NULL);
}

static bool shows(const struct scene *s, const struct layer *order, size_t count, const char *want)
{
	shown_count = 0;
	scene_show(s, order, count, show, shown);
	for (size_t i = 0; i < shown_count; i++) {
		if (want[i] == '\0' || shown[i] != (uint64_t)(want[i] - '0'))
			return false;
	}
	return want[shown_count] == '\0';
}

static void test_order(void)
{
	struct scene *s = scene_new();
	const struct scene_shape none = { 0 };
	size_t place;

	CHECK(s && shows(s, NULL, 0, ""));
	add(s, tip, 1);
	add(s, two, 2);
	place = scene_add(s, back, &none, plain);
	add(s, back, 3);
	add(s, one, 4);
	add(s, two, 5);
	CHECK(shows(s, (struct layer[]){ back, one, two, tip }, 4, "34251"));
	CHECK(shows(s, (struct layer[]){ back, two, one, tip }, 4, "32541"));
	// One that is not in the order comes after those of its kind.
	CHECK(shows(s, (struct layer[]){ one, back }, 2, "34251"));
	CHECK(shows(s, (struct layer[]){ two }, 1, "32541"));

	// What is filled in later is behind what came in between.
	CHECK(place == 0);
	add_in(s, back, 6, COLOR_NONE, plain, &place);
	CHECK(shows(s, (struct layer[]){ two }, 1, "632541"));
	place = 99;
	add_in(s, back, 7, COLOR_NONE, plain, &place);
	add_in(s, (struct layer){ 9, LAYER_TIP }, 7, COLOR_NONE, plain, &place);
	CHECK(shows(s, (struct layer[]){ two }, 1, "632541"));

	for (int i = 0; i < 3; i++) {
		scene_clear(s);
		CHECK(shows(s, (struct layer[]){ two }, 1, ""));
	}
	add(s, one, 8);
	CHECK(shows(s, NULL, 0, "8"));
	scene_free(s);
	scene_free(NULL);
}

static struct color looks(struct color c, struct scene_look look)
{
	struct scene *s = scene_new();

	CHECK(s);
	shown_count = 0;
	add_in(s, back, 1, c, look, NULL);
	scene_show(s, NULL, 0, show, shown);
	scene_free(s);
	return last;
}

static void test_look(void)
{
	const struct color grey = color_rgb(0x404040);

	CHECK(color_same(looks((struct color){ 200, 100, 0, 255 }, plain), (struct color){ 200, 100, 0, 255 }));
	CHECK(color_same(looks((struct color){ 200, 100, 0, 255 }, (struct scene_look){ grey, 1 }), (struct color){ 132, 82, 32, 255 }));
	// 510 / 100 is 5.
	CHECK(color_same(looks((struct color){ 80, 40, 0, 100 }, (struct scene_look){ grey, 1 }), (struct color){ 52, 32, 12, 50 }));
	CHECK(color_same(looks((struct color){ 80, 40, 0, 0 }, (struct scene_look){ grey, 1 }), (struct color){ 40, 20, 0, 0 }));
	CHECK(color_same(looks((struct color){ 200, 100, 0, 255 }, (struct scene_look){ COLOR_NONE, 0.5f }), (struct color){ 100, 50, 0, 128 }));
	looks(grey, (struct scene_look){ COLOR_NONE, 0 });
	CHECK(shown_count == 0);
}

static void test_many(void)
{
	struct scene *s = scene_new();

	CHECK(s);
	for (int round = 0; round < 3; round++) {
		scene_clear(s);
		for (size_t i = 0; i < 5000; i++)
			CHECK(add(s, (struct layer){ 10 + i % 40, LAYER_FRONT }, 1) == i / 40);
	}
	scene_free(s);
}

int main(void)
{
	test_order();
	test_look();
	test_many();
	printf("scene ok\n");
	return 0;
}
