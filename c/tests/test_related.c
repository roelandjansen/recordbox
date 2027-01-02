// How well tracks go together

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "../src/related.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static bool near(double a, double b)
{
	return fabs(a - b) < 1e-9;
}

static struct related_scores compare(const struct related_track *a, const struct related_track *b)
{
	struct related r = { 0 };
	struct related_scores s;

	CHECK(related_start(&r, a));
	related_compare(&r, a);
	s = related_compare(&r, b);
	related_free(&r);
	return s;
}

static double artists(const char *a, const char *title_a, const char *b, const char *title_b)
{
	const struct related_track x = { .artist = { a, strlen(a) }, .title = { title_a, strlen(title_a) }, .key = -1 };
	const struct related_track y = { .artist = { b, strlen(b) }, .title = { title_b, strlen(title_b) }, .key = -1 };

	return compare(&x, &y).association;
}

static void test_names(void)
{
	CHECK(near(artists("Max Styler", "", "Dale Howard, MAX STYLER", ""), 0.5) && near(artists("A feat. B & C", "", "c vs. b", ""), 0.6) && near(artists("A x B ft C and D", "", "D/C;B,A", ""), 0.7));
	CHECK(near(artists("Ann (feat. Bob)", "", "Bob", ""), 0.5) && near(artists("Ann [Bob]", "", "ann bob", ""), 0.5) && near(artists("Ann, Ann", "", "Ann", ""), 0.5));
	CHECK(near(artists("Ann", "", "Someone", "Night (feat. Ann)"), 0.35) && near(artists("Someone", "Ann's Night", "Ann", ""), 0.35));
	CHECK(near(artists("Ann", "", "Someone", "Planning"), 0) && near(artists("Al", "", "Someone", "Al"), 0) && near(artists("", "", "", ""), 0) && near(artists(",", "x", "&", "x"), 0));
}

int main(void)
{
	static const int64_t tags_a[] = { 1, 2, 3 };
	static const int64_t tags_b[] = { 3, 9 };
	struct related_track a = { .bpm = 128, .key = 0, .year = 2020, .label = TEXT(" Nervous"), .genre = TEXT("House"), .album = TEXT("x") };
	struct related_track b = a;
	struct related_scores s;
	uint8_t levels[400 * 8] = { 0 };
	double sound[4] = { 0 };

	test_names();
	b.label = TEXT("NERVOUS ");
	s = compare(&a, &b);
	CHECK(near(s.association, 0.55) && near(s.era, 1) && near(s.mood, 1) && near(s.rank, 0.2 * 0.55 + 0.8));
	b = (struct related_track){ .bpm = 64, .key = 12 + 11, .release_date = TEXT("2015-01-02"), .matched = true };
	s = compare(&a, &b);
	// (The key is one step away, and not the same kind.)
	CHECK(near(s.era, 0.5) && near(s.association, 0) && near(s.mood, 0.15 / 0.4) && near(s.rank, 1 + 0.45 * (0.55 + 0.45 / 3) + 0.2 * 0.375 + 0.15 * 0.5));
	// Nothing is known
	b = (struct related_track){ .key = -1, .release_date = TEXT("20") };
	s = compare(&a, &b);
	CHECK(s.rank == 0 && s.era == 0 && s.mood == 0 && s.association == 0);
	a = (struct related_track){ .key = -1, .tags = tags_a, .tag_count = 3, .sound = { 0.5, 0.25, 0.25, 0.5 }, .has_sound = true };
	b = (struct related_track){ .key = -1, .tags = tags_b, .tag_count = 2 };
	CHECK(near(compare(&a, &b).mood, 0.4));
	b.has_sound = true;
	memcpy(b.sound, a.sound, sizeof(b.sound));
	b.sound[3] = 0.75;
	CHECK(near(compare(&a, &b).mood, (0.45 * 0.5 + 0.15 * 0.4) / 0.6));
	// Every other column has a beat in it
	CHECK(!related_sound(levels, 400, sound) && !related_sound(levels, 0, sound));
	for (size_t i = 0; i < 400; i += 2) {
		levels[i * 8 + 4] = 200;
		levels[i * 8 + 5] = 90;
		levels[i * 8 + 7] = 30;
	}
	CHECK(related_sound(levels, 400, sound) && near(sound[0], 0.75) && near(sound[1], 0) && near(sound[2], 0.25) && near(sound[3], 1));
	printf("%s (related tracks)\n", failures ? "failed" : "ok");
	return failures != 0;
}
