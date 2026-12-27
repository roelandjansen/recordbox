// The file with the places of the windows.

#define _DEFAULT_SOURCE

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "../ui/places.h"

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

static char dir[] = "/tmp/places-XXXXXX";
static char path[64];

static void put(const char *text)
{
	FILE *f = fopen(path, "w");

	fputs(text, f);
	fclose(f);
}

static void test_file(void)
{
	const struct place a = { "main", true, -120, 80, 1512, 943, false };
	const struct place b = { "browser", false, 0, 0, 900, 240, true };
	const struct place moved = { "main", true, 5, 6, 1512, 943, true };
	struct places p = { 0 };
	struct places q;

	CHECK(!places_load(&q, path) && q.count == 0);
	places_set(&p, &a);
	places_set(&p, &b);
	CHECK(places_save(&p, path) && places_load(&q, path) && q.count == 2);
	CHECK(places_same(&q.list[0], &a) && places_same(places_find(&q, "browser"), &b));
	CHECK(!places_find(&q, "preferences"));

	places_set(&p, &moved);
	CHECK(p.count == 2 && places_save(&p, path) && places_load(&q, path) && places_same(places_find(&q, "main"), &moved));
	CHECK(!places_save(&p, "/tmp/no/such/folder/windows.txt"));
}

static void test_bad_lines(void)
{
	struct places p;

	put("main 1 2 3\n"
		"main x 2 300 400 normal\n"
		"main 1 2 0 400 normal\n"
		"main 1 2 300 99999999999999999999 normal\n"
		"main 1 - 300 400 normal\n"
		"main 1 2 300 400 large\n"
		"\n"
		"averyveryverylongname 1 2 300 400 normal\n"
		"browser 1 2 300 400 normal\n");
	CHECK(places_load(&p, path) && p.count == 1 && strcmp(p.list[0].name, "browser") == 0);

	put("a 1 2 3 4 normal\nb 1 2 3 4 normal\nc 1 2 3 4 normal\nd 1 2 3 4 normal\ne 1 2 3 4 normal\n"
		"f 1 2 3 4 normal\ng 1 2 3 4 normal\nh 1 2 3 4 normal\ni 1 2 3 4 normal\n");
	CHECK(places_load(&p, path) && p.count == PLACES_MAX);
}

static bool on(int x, int y)
{
	const struct screen screens[] = { { 0, 0, 1920, 1080 }, { 1920, 200, 1280, 1024 } };
	const struct place p = { "main", true, x, y, 1000, 700, false };

	return places_reachable(&p, screens, 2);
}

static void test_screens(void)
{
	CHECK(on(0, 0) && on(100, 30) && on(2000, 250));
	CHECK(on(-900, 0) && !on(-901, 0));		// a strip of 100 is left
	CHECK(on(500, 1040) && !on(500, 1041));		// and one of 40 high
	CHECK(!on(500, -1));				// the title bar is out of reach
	CHECK(!on(4000, 300) && !on(2500, 1300));
}

int main(void)
{
	if (!mkdtemp(dir))
		return 1;
	snprintf(path, sizeof(path), "%s/windows.txt", dir);
	test_file();
	test_bad_lines();
	test_screens();
	remove(path);
	rmdir(dir);
	printf("%s\n", failures ? "FAILED" : "places: all ok");
	return failures ? 1 : 0;
}
