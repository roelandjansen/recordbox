// Searching lists and putting them in order

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "../src/order.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static struct text of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

static bool has(const char *typed, const char *a, const char *b)
{
	struct search s = { 0 };
	const struct text texts[] = { of(a), of(b) };
	bool found;

	CHECK(search_start(&s, of(typed)));
	found = search_has(&s, texts, 2) && search_has(&s, texts, 2);
	search_free(&s);
	return found;
}

static const char *places(const struct order_row *rows, size_t count)
{
	static char out[64];

	for (size_t i = 0; i < count; i++)
		out[i] = (char)('0' + rows[i].place);
	out[count] = 0;
	return out;
}

static const char *order(const char *const *texts, size_t count, enum order_by by, bool down)
{
	struct order_row rows[16];

	for (size_t i = 0; i < count; i++)
		rows[i] = (struct order_row){ .text = of(texts[i]), .place = i };
	CHECK(order_rows(rows, count, by, down));
	return places(rows, count);
}

static const char *names(const char *const *texts, size_t count)
{
	struct order_row rows[16];

	for (size_t i = 0; i < count; i++)
		rows[i] = (struct order_row){ .text = of(texts[i]), .place = i };
	CHECK(order_names(rows, count));
	return places(rows, count);
}

static void test_numbers(void)
{
	static const double numbers[] = { 3, NAN, -1, 3, INFINITY, 0 };
	struct order_row rows[6];

	for (int down = 0; down < 2; down++) {
		for (size_t i = 0; i < 6; i++)
			rows[i] = (struct order_row){ .number = numbers[i], .place = i };
		CHECK(order_rows(rows, 6, ORDER_NUMBERS, down) && strcmp(places(rows, 6), down ? "403152" : "215034") == 0);
	}
	for (size_t i = 0; i < 4; i++)
		rows[i] = (struct order_row){ .text = of(i < 2 ? "2026" : "2025"), .second = (double)(10 - i), .place = i };
	CHECK(order_rows(rows, 4, ORDER_BYTES, false) && strcmp(places(rows, 4), "3210") == 0);
	CHECK(order_rows(NULL, 0, ORDER_NUMBERS, false) && order_rows(NULL, 0, ORDER_LETTERS, false));
}

int main(void)
{
	static const char *const words[] = { "b", "\xc3\x84", "a", "", "B", "ab", "Z" };
	static const char *const sets[] = { "Set 10", "set 2", "Set", "2 x", "Set 02", "10", "Set 2b", "99999999999999999999999", "", "Set 99999999999999999999998" };
	static const char *const genres[] = { " House", "house", "", "House", "Techno ", "\xc3\x84lter", "  ", "House" };
	struct text texts[8];
	struct buf out = { 0 };

	CHECK(has("", "a", "b") && has("  ", "a", "b") && has("CAFE ann", "Ann", "caf\xc3\xa9 del mar") && has("del  mar\tca", "Ann", "Caf\xc3\xa9 Del Mar"));
	CHECK(!has("cafe bob", "Ann", "caf\xc3\xa9") && !has("ab", "a", "b") && has("aab", "aaab", "") && !has("aab", "aa", "b") && has("\xef\xbc\xa1\xe3\x80\x80x", "ax", ""));
	CHECK(strcmp(order(words, 7, ORDER_LETTERS, false), "3125046") == 0);
	CHECK(strcmp(order(words, 7, ORDER_LETTERS, true), "6045123") == 0);
	CHECK(strcmp(order(words, 7, ORDER_BYTES, false), "3462501") == 0);
	test_numbers();
	CHECK(strcmp(names(sets, 10), "8357214609") == 0 || (printf("%s\n", names(sets, 10)), false));
	for (size_t i = 0; i < 8; i++)
		texts[i] = of(genres[i]);
	CHECK(order_values(&out, texts, 8) && out.len == 5 * sizeof(struct order_value));
	if (out.len == 5 * sizeof(struct order_value)) {
		const struct order_value *const v = (const struct order_value *)(const void *)out.data;

		CHECK(text_equal(v[0].text, of("\xc3\x84lter")) && v[0].count == 1 && text_equal(v[1].text, of("House")) && v[1].count == 3 && text_equal(v[2].text, of("house")) && v[2].count == 1);
		CHECK(text_equal(v[3].text, of("Techno")) && v[3].count == 1 && v[4].text.len == 0 && v[4].count == 2);
	}
	out.len = 0;
	CHECK(order_values(&out, NULL, 0) && out.len == 0);
	buf_free(&out);
	printf("%s (order)\n", failures ? "failed" : "ok");
	return failures != 0;
}
