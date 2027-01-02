// For strftime_l() and localtime_r().
#define _POSIX_C_SOURCE 200809L

#include "dates.h"

#include <locale.h>
#include <string.h>
#include <time.h>

int64_t dates_now(void)
{
	struct timespec t;

	clock_gettime(CLOCK_REALTIME, &t);
	return (int64_t)t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

static bool local(int64_t time, struct tm *t)
{
	const time_t seconds = (time_t)(time / 1000 - (time % 1000 < 0));

	tzset();
	return localtime_r(&seconds, t) != NULL;
}

void dates_write(struct buf *out, const char *format, int64_t time)
{
	char s[256];
	struct tm t;
	// (Another part of the program can have chosen the language of the user, which may have no AM and PM.)
	const locale_t english = newlocale(LC_ALL_MASK, "C", (locale_t)0);

	if (english == (locale_t)0)
		return;
	if (local(time, &t))
		buf_add(out, s, strftime_l(s, sizeof(s), format, &t, english));
	freelocale(english);
}

int64_t dates_day(int64_t time)
{
	static const int before[] = { 0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334 };
	struct tm t;
	int64_t past;
	bool leap;

	if (!local(time, &t) || t.tm_year < -1899)
		return 0;
	past = (int64_t)t.tm_year + 1899;
	leap = (past + 1) % 4 == 0 && ((past + 1) % 100 != 0 || (past + 1) % 400 == 0);
	return past * 365 + past / 4 - past / 100 + past / 400 + before[t.tm_mon] + (leap && t.tm_mon > 1) + t.tm_mday;
}
