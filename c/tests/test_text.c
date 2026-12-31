// Texts: sizes, broken input, a full picture. The app's tests compare the letters with egui's.

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../ui/font.h"
#include "../ui/label.h"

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

static float width(struct text *t, int family, const char *s)
{
	return label_extent(t, 2, &(struct label_style){ .family = family, .height = 16 }, s, strlen(s)).x;
}

static size_t letters(struct text *t, int family, float height, const char *s, size_t length)
{
	const struct label_style style = { .family = family, .height = height, .color = color_rgb(0xffffff) };
	struct mesh m = { 0 };
	const struct paint p = { &m, 1.5f };
	size_t count;

	label_draw_at(t, &p, &style, (struct point){ 3, 4 }, s, length);
	count = m.vertex_count / 4;
	CHECK(!m.failed && m.vertex_count % 4 == 0 && m.index_count == 6 * count);
	for (size_t i = 0; i < m.vertex_count; i++) {
		CHECK(m.vertices[i].u >= 0 && m.vertices[i].u <= 1 && m.vertices[i].v >= 0 && m.vertices[i].v <= 1);
	}
	mesh_free(&m);
	return count;
}

static void test_sizes(struct text *t, int f)
{
	const struct label_style style = { .family = f, .height = 16 };
	const struct point three = label_extent(t, 2, &style, "a\nbcd\n", 6);
	struct mesh m = { 0 };
	const struct paint p = { &m, 2 };
	const struct rect box = { 100, 50, 300, 90 };

	CHECK(width(t, f, "") == 0 && width(t, f, "a") > 4 && width(t, f, "aa") > width(t, f, "a"));
	CHECK(three.y == 48 && three.x == width(t, f, "bcd"));
	CHECK(width(t, f, "a\xe2\x80\x8b\r") == width(t, f, "a"));
	CHECK(width(t, f, "\t") == 4 * width(t, f, " "));

	const struct rect left = label_draw(t, &p, &style, box, LABEL_LEFT, "text", 4);
	const struct rect right = label_draw(t, &p, &style, box, LABEL_RIGHT, "text", 4);
	const struct rect center = label_draw(t, &p, &style, box, LABEL_CENTER, "text", 4);

	CHECK(left.x0 == 100 && left.y0 == 62 && left.y1 == 78);
	CHECK(right.x1 == 300 && right.x0 > left.x1);
	CHECK(center.x0 - box.x0 > 80 && center.x0 - box.x0 - (box.x1 - center.x1) < 0.01f);
	mesh_free(&m);
}

static void test_broken(struct text *t, int f)
{
	static const char *const broken[] = { "\xff", "\xc3", "\xe2\x82", "\xf0\x9f\x8e", "\x80\x80", "a\xc3" "b", "\xf4\x90\x80\x80", "\xf8" "a" };

	for (size_t i = 0; i < sizeof(broken) / sizeof(broken[0]); i++) {
		// In a block of exactly its size, so that reading on is noticed.
		const size_t n = strlen(broken[i]);
		char *copy = malloc(n);

		if (copy) {
			memcpy(copy, broken[i], n);
			CHECK(letters(t, f, 16, copy, n) > 0);
		}
		free(copy);
	}
	CHECK(letters(t, -1, 16, "a", 1) == 0 && letters(t, 99, 16, "a", 1) == 0);
	CHECK(letters(t, f, 0, "a", 1) == 0 && letters(t, f, -5, "a", 1) == 0);
	CHECK(letters(t, f, 100000, "a", 1) == 0);
}

static void test_picture(struct text *t, int f)
{
	struct text_picture p;
	bool restarted = false;

	text_shown(t);
	CHECK(text_picture(t).width == 0);
	letters(t, f, 17, "q", 1);
	p = text_picture(t);
	CHECK(p.width > 0 && p.height > 0 && !p.restarted);
	text_shown(t);
	letters(t, f, 17, "q", 1);
	CHECK(text_picture(t).width == 0);
	// Many sizes, until it is full and starts again.
	for (float h = 10; h < 400; h++) {
		letters(t, f, h, "ABCDEFGHIJKLMNOPQRSTUVWXYZ", 26);
		restarted = restarted || text_picture(t).restarted;
		p = text_picture(t);
		CHECK(p.x >= 0 && p.y >= 0 && p.x + p.width <= TEXT_PICTURE && p.y + p.height <= TEXT_PICTURE);
	}
	CHECK(restarted);
	CHECK(letters(t, f, 17, "after", 5) == 5);
}

static void test_wrap(struct text *t, int f)
{
	static const char s[] = "some words, and a_long_one_without_a_space\n\nend";
	struct text_style style = { .family = f, .size = 12 };
	const struct point one = text_extent(t, 1, &style, s, sizeof(s) - 1);

	for (float w = 1; w < 400; w += 3.3f) {
		struct point size;

		style.wrap = w;
		size = text_extent(t, 1, &style, s, sizeof(s) - 1);
		CHECK(size.y >= one.y && (size.x <= w + 0.5f || w < 15) && size.x > 0);
		CHECK(w < one.x || (size.x == one.x && size.y == one.y));
	}
}

static void test_fit(struct text *t, int f)
{
	static const char s[] = "/home/someone/\xc3\xa9\xc3\xa9n long folder/with \xf0\x9f\x8e\xb5 music";
	static const char bad[] = "ab\x80\x80\x80\x80\x80\xc3\xf0\x9f";
	const struct text_style style = { .family = f, .size = 12 };
	const size_t length = sizeof(s) - 1;
	const float all = text_extent(t, 1, &style, s, length).x;
	size_t before[2] = { 0, 0 };
	struct text_part p;

	for (float room = 0; room < all + 20; room += 0.7f) {
		for (int keep = TEXT_KEEP_START; keep <= TEXT_KEEP_END; keep++) {
			char shown[sizeof(s) + 3];
			size_t n;

			p = text_fit(t, 1, &style, s, length, room, (enum text_keep)keep);
			n = p.to - p.from;
			CHECK(p.from <= p.to && p.to <= length && n >= before[keep]);
			CHECK(p.cut == (n < length) && (keep == TEXT_KEEP_START ? p.from == 0 : p.to == length));
			CHECK(p.from == length || ((uint8_t)s[p.from] & 0xc0) != 0x80);
			CHECK(p.to == length || ((uint8_t)s[p.to] & 0xc0) != 0x80);
			before[keep] = n;
			if (!p.cut || n == 0)
				continue;
			memcpy(shown + (keep == TEXT_KEEP_END ? 3 : 0), s + p.from, n);
			memcpy(shown + (keep == TEXT_KEEP_END ? 0 : n), "\xe2\x80\xa6", 3);
			CHECK(text_extent(t, 1, &style, shown, n + 3).x <= room + (keep == TEXT_KEEP_START ? 1.04f : 2));
		}
	}
	CHECK(before[0] == length && before[1] == length);

	p = text_fit(t, 1, &style, "one\ntwo", 7, 1000, TEXT_KEEP_START);
	CHECK(p.from == 0 && p.to == 3 && p.cut);
	p = text_fit(t, 1, &style, "", 0, 10, TEXT_KEEP_START);
	CHECK(p.from == 0 && p.to == 0 && !p.cut);
	for (float room = -5; room < 100; room += 0.9f) {
		for (int keep = TEXT_KEEP_START; keep <= TEXT_KEEP_END; keep++) {
			p = text_fit(t, 1, &style, bad, sizeof(bad) - 1, room, (enum text_keep)keep);
			CHECK(p.from <= p.to && p.to <= sizeof(bad) - 1);
		}
	}
}

// Lines at the left, in the middle and at the right; the spaces around them only count at the left.
static void test_align(struct text *t, int f)
{
	static const char *const one[] = { "a longer line", " short  ", "", "   " };
	static const char s[] = "a longer line\n short  \n\n   ";
	const float widest = width(t, f, one[0]);

	for (int i = 0; i < 3; i++) {
		const float align = 0.5f * (float)i;
		const struct text_style style = { .family = f, .size = 24, .align = align };
		struct mesh m = { 0 };
		const struct paint p = { &m, 1 };
		float x0 = 1000;
		float x1 = 0;

		CHECK(text_extent(t, 1, &style, s, strlen(s)).x == text_extent(t, 1, &style, one[0], strlen(one[0])).x);
		text_draw(t, &p, &style, (struct point){ 200, 0 }, s, strlen(s));
		CHECK(!m.failed && m.vertex_count == 4 * (11 + 5));
		for (size_t v = 4 * 11; v < m.vertex_count; v++) {
			x0 = fminf(x0, m.vertices[v].x);
			x1 = fmaxf(x1, m.vertices[v].x);
		}
		CHECK(i != 0 || x0 > 200 + 3);
		CHECK(i != 1 || fabsf((x0 + x1) / 2 - 200) < 2.5f);
		CHECK(i != 2 || (x1 <= 201 && x1 > 196));
		mesh_free(&m);
	}
	CHECK(widest > 0);
}

static void test_nearly_full(struct text *t, int f)
{
	bool restarted = false;
	bool emptied = false;

	// With text_begin before each of them the picture never gets full in the middle.
	for (float h = 10; h < 150; h++) {
		text_shown(t);
		text_begin(t);
		emptied = emptied || text_picture(t).width == TEXT_PICTURE;
		letters(t, f, h, "ABCDEFGHIJKLM", 13);
		restarted = restarted || text_picture(t).restarted;
	}
	CHECK(emptied && !restarted);
}

int main(int argc, char **argv)
{
	static const uint8_t none[64];
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;
	struct text *t = text_new();
	int f;

	if (!data || !t) {
		printf("usage: test_text FONT\n");
		return 2;
	}
	CHECK(!font_open(none, 0) && !font_open((const uint8_t *)"no font at all, only some words", 0));
	CHECK(text_add_family(t, &(struct text_face){ .data = none, .scale = 1 }, 1) < 0 && text_add_family(t, NULL, 0) < 0);
	f = text_add_family(t, (struct text_face[]){ { .data = none, .scale = 1 }, { .data = data, .scale = 1 } }, 2);
	// Letters that are not taken from a font count as missing in it.
	{
		const int some = text_add_family(t, &(struct text_face){ .data = data, .scale = 1, .skip_from = 'a', .skip_to = 'c' }, 1);

		CHECK(width(t, some, "a") == width(t, f, "\U0010fffd") && width(t, some, "c") == width(t, some, "a"));
		CHECK(width(t, some, "d") == width(t, f, "d") && width(t, some, "m") != width(t, some, "a"));
	}
	CHECK(f >= 0);
	test_sizes(t, f);
	test_broken(t, f);
	test_picture(t, f);
	test_wrap(t, f);
	test_fit(t, f);
	test_align(t, f);
	test_nearly_full(t, f);
	text_free(t);
	free(data);
	printf("%s\n", failures ? "FAILED" : "text: all ok");
	return failures ? 1 : 0;
}
