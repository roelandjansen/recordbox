// Intelligent playlists: which tracks are in them; texts as they are compared, and names of keys.

#include <stdio.h>
#include <string.h>

#include "../src/fold.h"
#include "../src/key_name.h"
#include "../src/rule.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static struct text of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

static bool folds(const char *s, const char *wanted)
{
	struct buf out = { 0 };
	bool same;

	fold_text(&out, of(s));
	same = text_equal((struct text){ (const char *)out.data, out.len }, of(wanted));
	buf_free(&out);
	return same;
}

static uint8_t place(const char *name, const char *const *list, size_t count)
{
	for (size_t i = 0; i < count; i++) {
		if (strcmp(list[i], name) == 0)
			return (uint8_t)i;
	}
	printf("no %s\n", name);
	failures++;
	return 0;
}

static struct stored_condition condition(const char *field, const char *test, const char *value, const char *value2)
{
	return (struct stored_condition){ .value = of(value), .value2 = of(value2), .field = place(field, stored_fields, STORED_FIELDS), .test = place(test, stored_tests, STORED_TESTS) };
}

static int64_t day(const char *s)
{
	int64_t n = -1;

	return rule_day(of(s), &n) ? n : -1;
}

static bool has(const struct rule_track *t, const struct stored_condition *c, size_t count, bool all)
{
	const struct stored_rule s = { .conditions = c, .count = count, .all = all };
	struct rule r = { 0 };
	bool found;

	CHECK(rule_start(&r, &s, day("2026-11-17")));
	found = rule_has(&r, t);
	CHECK(rule_has(&r, t) == found);
	rule_free(&r);
	return found;
}

static bool one(const struct rule_track *t, const char *field, const char *test, const char *value, const char *value2)
{
	const struct stored_condition c = condition(field, test, value, value2);

	return has(t, &c, 1, true);
}

static void test_tracks(void)
{
	static const int64_t tags[] = { 5, 42 };
	const struct rule_track t = { .title = of("Caf\xc3\xa9 del Mar"), .path = of("/m/a.b.mp3"), .artist = of("Energy 52"), .genre = of("Trance"), .bpm = 128, .duration = 300, .rating = 4, .color = 3, .key = 7, .year = 1997, .date_added = of("2026-11-10 12:00"), .tags = tags, .tag_count = 2 };
	struct rule_track other = t;
	struct stored_condition c[2] = { condition("Genre", "Is", "trance", ""), condition("Bpm", "Greater", "130", "") };
	struct stored_condition month = condition("DateAdded", "InLast", "1", "");

	CHECK(one(&t, "Title", "Contains", " cafe", "") && one(&t, "Title", "StartsWith", "CAF\xc3\x89", "") && one(&t, "Title", "EndsWith", "MAR", "") && !one(&t, "Title", "EndsWith", "cafe", ""));
	CHECK(one(&t, "Artist", "NotContains", "techno", "") && one(&t, "Artist", "Contains", "", "") && one(&t, "Album", "Is", "", "") && !one(&t, "Genre", "IsNot", "TRANCE", ""));
	CHECK(one(&t, "FileName", "Is", "a.b.mp3", ""));
	other.title = of(" ");
	CHECK(one(&other, "Title", "Is", "a.b", ""));
	CHECK(one(&t, "Bpm", "InRange", "130", "126") && one(&t, "Bpm", "Is", "128,00", "") && !one(&t, "Bpm", "Is", "128.02", "") && one(&t, "Rating", "Greater", "3", "") && one(&t, "Time", "Less", "5:01", "") && one(&t, "Year", "Is", " +1997 ", "") && one(&t, "Time", "Less", "0:05:01", ""));
	CHECK(one(&t, "DateAdded", "InLast", "7", "") && !one(&t, "DateAdded", "InLast", "6", "") && one(&t, "DateAdded", "NotInLast", "6", "") && one(&t, "DateAdded", "InRange", "2026-12-01", "2026-11-10") && one(&t, "DateAdded", "Greater", "2026-11-09", "") && !one(&t, "DateAdded", "Less", "x", ""));
	month.months = true;
	CHECK(has(&t, &month, 1, true));
	CHECK(!one(&t, "ReleaseDate", "InLast", "7", "") && one(&t, "ReleaseDate", "NotInLast", "7", "") && one(&t, "ReleaseDate", "IsNot", "2026-11-10", "") && !one(&t, "ReleaseDate", "Is", "", ""));
	CHECK(one(&t, "Key", "Is", "8A", "") && one(&t, "Key", "IsNot", "x", "") && one(&t, "Color", "Is", "3", "") && one(&t, "MyTag", "Contains", "42", "") && one(&t, "MyTag", "NotContains", "41", "") && !one(&t, "MyTag", "Contains", "x", ""));
	other.key = -1;
	CHECK(!one(&other, "Key", "Is", "x", ""));
	CHECK(!has(&t, c, 2, true) && has(&t, c, 2, false) && !has(&t, c, 0, true) && !has(&t, c, 0, false));
	// A test that is not for this kind of value
	CHECK(!one(&t, "Title", "Greater", "a", "") && !one(&t, "Bpm", "Contains", "1", "") && !one(&t, "MyTag", "Is", "42", ""));
}

int main(void)
{
	static const struct { const char *name; int key; } keys[] = {
		{ "Am", 7 }, { " C ", 19 }, { "F#m", 10 }, { "Abm", 0 }, { "E", 23 }, { "8a", 7 }, { "08A", 7 }, { "1m", 7 }, { "1d", 19 }, { "Eb minor", 1 }, { "B\xe2\x99\xad", 17 }, { "cMaj", 19 }, { "", -1 }, { "H", -1 }, { "13A", -1 }, { "0A", -1 }, { "8", -1 }, { "8Am", -1 }, { "Detuned", -1 }, { "B\xc3\xa9", -1 },
	};

	for (size_t i = 0; i < sizeof(keys) / sizeof(keys[0]); i++) {
		if (key_from_name(of(keys[i].name)) != keys[i].key) {
			printf("%s is %d\n", keys[i].name, key_from_name(of(keys[i].name)));
			failures++;
		}
	}
	CHECK(folds("", "") && folds("ABC xyz 1!", "abc xyz 1!") && folds("\xc3\x89t\xc3\xa9 \xef\xac\x81ve \xe2\x91\xa0", "ete five 1") && folds("e\xcc\x81", "e") && folds("\xc4\xb0", "i") && folds("\xea\xb0\x81", "\xe1\x84\x80\xe1\x85\xa1\xe1\x86\xa8") && folds("\xff" "A\xc3", "\xff" "a\xc3"));
	CHECK(day("0001-01-01") == 1 && day("1970-01-01") == 719163 && day("2024-02-29") == day("2024-03-01") - 1 && day("2000-03-01") - day("2000-02-28") == 2 && day("1900-03-01") - day("1900-02-28") == 1 && day("0000-12-31") == 0);
	CHECK(day("2026-1-5 10:00") == day("2026-01-05") && day("2023-02-29") == -1 && day("2026-00-01") == -1 && day("2026-04-31") == -1 && day("26-04-01") == -1 && day("2026-04-") == -1 && day("2026") == -1 && day("") == -1);
	test_tracks();
	printf("%s (rules)\n", failures ? "failed" : "ok");
	return failures != 0;
}
