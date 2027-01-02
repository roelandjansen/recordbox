// Giving new files their names

#define _POSIX_C_SOURCE 200809L

#include <dirent.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "../src/files.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static char folder[] = "/tmp/files_XXXXXX";

// Saves one, and checks the name that it gets and what is in it.
static bool saves(const char *name, const char *data, const char *want)
{
	struct buf path = { 0 };
	char base[200];
	char full[200];
	char got[20] = "";
	FILE *f;
	bool ok;

	snprintf(base, sizeof(base), "%s/%s", folder, name);
	snprintf(full, sizeof(full), "%s/%s", folder, want);
	ok = files_save_new(&path, (struct text){ base, strlen(base) }, TEXT(".wav"), data, strlen(data)) && strcmp((const char *)path.data, full) == 0;
	buf_free(&path);
	f = fopen(full, "rb");
	if (f) {
		ok = ok && fread(got, 1, sizeof(got) - 1, f) == strlen(data) && strcmp(got, data) == 0;
		fclose(f);
	}
	return ok && f;
}

static int count(void)
{
	DIR *d = opendir(folder);
	int n = 0;

	while (d && readdir(d))
		n++;
	if (d)
		closedir(d);
	return n - 2;
}

int main(void)
{
	static const char *const made[] = { "a.wav", "a(1).wav", "a(3).wav", "a(2).wav" };
	char link[200];

	CHECK(mkdtemp(folder));
	CHECK(saves("a", "one", "a.wav") && saves("a", "two", "a(1).wav"));
	// A link that leads nowhere has its name too.
	snprintf(link, sizeof(link), "%s/a(2).wav", folder);
	CHECK(symlink("/nonexistent/x", link) == 0);
	CHECK(saves("a", "", "a(3).wav"));
	CHECK(count() == 4);
	CHECK(!saves("none/a", "x", "none/a.wav") && errno == ENOENT);
	CHECK(count() == 4);

	for (size_t i = 0; i < sizeof(made) / sizeof(*made); i++) {
		snprintf(link, sizeof(link), "%s/%s", folder, made[i]);
		CHECK(unlink(link) == 0);
	}
	CHECK(rmdir(folder) == 0);
	printf("%s (files)\n", failures ? "failed" : "ok");
	return failures != 0;
}
