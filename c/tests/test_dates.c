// Dates and times

#define _POSIX_C_SOURCE 200809L

#include <locale.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/dates.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static bool is(const char *format, int64_t time, const char *want)
{
	struct buf b = { 0 };
	bool same;

	dates_write(&b, format, time);
	same = b.len == strlen(want) && memcmp(b.data ? (const char *)b.data : "", want, b.len) == 0;
	if (!same)
		printf("%.*s, not %s\n", (int)b.len, (const char *)b.data, want);
	buf_free(&b);
	return same;
}

int main(void)
{
	setenv("TZ", "UTC0", 1);
	CHECK(is("%Y-%m-%d %H:%M:%S", 0, "1970-01-01 00:00:00"));
	CHECK(is("%Y-%m-%d %H:%M:%S", -1, "1969-12-31 23:59:59"));
	CHECK(is("%Y-%m-%d %H:%M:%S", -1000, "1969-12-31 23:59:59"));
	CHECK(is("%Y%m%d", 951782400000, "20000229"));
	CHECK(is("%Y-%m-%d %I:%M %p", 1700000000999, "2023-11-14 10:13 PM"));
	CHECK(dates_day(0) == 719163 && dates_day(-1) == 719162 && dates_day(951782400000) == 730179 && dates_day(951868800000) == 730180);
	CHECK(dates_day(-62135596800000) == 1 && dates_day(-62135596800001) == 0);
	// With summer time; and the zone can change while the program runs.
	setenv("TZ", "CET-1CEST,M3.5.0,M10.5.0/3", 1);
	CHECK(is("%-H:%M", 1700000000000, "23:13"));
	CHECK(is("%-H:%M", 1720000000000, "11:46"));
	CHECK(is("%-H:%M", 1719792000000, "2:00"));
	CHECK(dates_day(1719788400000) == dates_day(1719792000000));
	setlocale(LC_ALL, "C.UTF-8");
	CHECK(is("%p %a %b", 1700000000000, "PM Tue Nov"));
	CHECK(dates_now() > 1700000000000);
	printf("%s (dates)\n", failures ? "failed" : "ok");
	return failures != 0;
}
