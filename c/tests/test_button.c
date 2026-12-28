// Buttons and boxes to tick: sizes, places, and what is drawn. The app's tests compare them with egui's.

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../ui/button.h"

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

static uint8_t *read_file(const char *path)
{
	FILE *f = fopen(path, "rb");
	uint8_t *data = NULL;
	long size;

	if (!f)
		return NULL;
	if (fseek(f, 0, SEEK_END) == 0 && (size = ftell(f)) > 0 && fseek(f, 0, SEEK_SET) == 0) {
		data = malloc((size_t)size);
		if (data && fread(data, 1, (size_t)size, f) != (size_t)size) {
			free(data);
			data = NULL;
		}
	}
	fclose(f);
	return data;
}

static struct caption caption(int family, const char *s)
{
	return (struct caption){ .s = s, .length = strlen(s), .family = family, .size = 12, .color = color_rgb(0xffffff) };
}

static bool inside(struct rect a, struct rect b)
{
	return a.x0 >= b.x0 - 0.016f && a.y0 >= b.y0 - 0.016f && a.x1 <= b.x1 + 0.016f && a.y1 <= b.y1 + 0.016f;
}

static void test_button(struct text *t, int f)
{
	struct mesh m = { 0 };
	const struct paint p = { &m, 1.5f };
	struct button b = { .caption = caption(f, "Fill empty slots from this track"), .pad = { 6, 2 }, .least = { 0, 18 } };
	const struct point one = button_size(t, 1.5f, &b, 0);

	CHECK(one.x > 100 && one.y >= 18);
	for (float room = 1; room < one.x + 20; room += 7) {
		const struct point size = button_size(t, 1.5f, &b, room);
		const struct rect r = { 10, 20, 10 + size.x, 20 + size.y };

		CHECK(size.y >= one.y && size.x <= one.x);
		CHECK(room < one.x + 1 || (size.x == one.x && size.y == one.y));
		CHECK(room < 60 || size.x <= room + 1);
		CHECK(inside(button_caption(t, &p, &b, r, room), r));
	}

	// More room than it needs. Places are rounded to 1/32.
	for (int i = 0; i < 3; i++) {
		const struct rect r = { 0, 0, 300, 60 };
		struct rect at;

		b.align = (struct point){ 0.5f * (float)i, 0.5f * (float)i };
		at = button_caption(t, &p, &b, r, 0);
		CHECK(fabsf(at.x0 - 6 - b.align.x * (300 - one.x)) < 0.016f && inside(at, r));
	}
	b.caption = caption(f, "");
	b.least = (struct point){ 40, 18 };
	CHECK(button_size(t, 1.5f, &b, 0).x == 40);
	CHECK(!m.failed && m.vertex_count > 0);
	mesh_free(&m);
}

static size_t face(const struct tick *k, float hovered, float pressed)
{
	const struct color a = color_rgb(0x282828);
	const struct color b = color_rgb(0xffffff);
	const struct face there = { .there = true, .fill = a, .edge = b, .edge_width = 1, .radius = 2 };
	const struct faces f = { there, there, there, hovered, pressed };
	const struct marks marks = { { 1, b }, { 1.5f, b }, { 2, b } };
	struct mesh m = { 0 };
	const struct paint p = { &m, 1 };
	size_t count;

	tick_face(&p, k, (struct rect){ 0, 0, 80, 20 }, &f, &marks);
	count = m.vertex_count;
	CHECK(!m.failed && count > 0);
	for (size_t i = 0; i < count; i++)
		CHECK(m.vertices[i].x >= -2 && m.vertices[i].x <= 16 && m.vertices[i].y >= 1 && m.vertices[i].y <= 19);
	mesh_free(&m);
	return count;
}

static void test_tick(struct text *t, int f)
{
	struct mesh m = { 0 };
	const struct paint p = { &m, 1 };
	struct tick k = { .caption = caption(f, "Mute"), .box = 14, .mark = 8, .gap = 4, .least = { 40, 18 } };
	struct point size = button_size(t, 1, &(struct button){ .caption = k.caption }, 0);
	const float words = size.x;

	size = tick_size(t, 1, &k, 0);
	CHECK(size.x == 14 + 4 + words && size.y == 18);
	CHECK(tick_caption(t, &p, &k, (struct rect){ 5, 0, 5 + size.x, 18 }, 0).x0 == 23);
	k.caption = caption(f, "");
	size = tick_size(t, 1, &k, 0);
	CHECK(size.x == 18 && size.y == 18);
	CHECK(tick_caption(t, &p, &k, (struct rect){ 5, 0, 23, 18 }, 0).x1 == 0);
	mesh_free(&m);

	for (int round = 0; round < 2; round++) {
		size_t count[3];

		k.round = round;
		for (uint32_t state = TICK_OFF; state <= TICK_PARTLY; state++) {
			k.state = state;
			count[state] = face(&k, 0, 0);
			CHECK(face(&k, 0.5f, 0.2f) == count[state] && face(&k, 1, 1) == count[state]);
		}
		CHECK(count[TICK_ON] > count[TICK_OFF]);
		CHECK(round || (count[TICK_PARTLY] > count[TICK_OFF] && count[TICK_PARTLY] < count[TICK_ON]));
	}
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;
	struct text *t = text_new();
	int f;

	if (!data || !t) {
		printf("usage: test_button FONT\n");
		return 2;
	}
	f = text_add_family(t, &(struct text_face){ .data = data, .scale = 1 }, 1);
	CHECK(f >= 0);
	test_button(t, f);
	test_tick(t, f);
	text_free(t);
	free(data);
	printf("%s\n", failures ? "FAILED" : "button: all ok");
	return failures ? 1 : 0;
}
