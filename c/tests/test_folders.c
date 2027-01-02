// The folders of the user

#define _POSIX_C_SOURCE 200809L

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "../src/folders.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static const char settings[] =
	"# XDG_MUSIC_DIR=\"/comment\"\n"
	"XDG_DESKTOP_DIR=\"$HOME/Desktop\"\n"
	" XDG_MUSIC_DIR\t= \"$HOME/Muziek \\\"mooi\\\"\" \n"
	"XDG_MUSIC_DIR=\"/second\"\n"
	"XDG_TEMPLATES_DIR=\"\"\n"
	"XDG_PUBLICSHARE_DIR=\"$HOME\"\n"
	"XDG_DOCUMENTS_DIR=\"$HOME/\"\n"
	"XDG_PICTURES_DIR=\"/data/pictures\"\n"
	"XDG_DOWNLOAD_DIR=downloads\n"
	"XDG_VIDEOS_DIR=\"videos\"\n"
	"XDG__DIR=\"/none\"\n"
	"XDG_DIR=\"/none\"\n"
	"XDG_END_DIR=\"/last\\";

static bool same(struct buf *b, bool found, const char *want)
{
	const bool good = want ? found && b->len == strlen(want) && memcmp(b->data, want, b->len) == 0 : !found && !b->len;

	if (!good)
		printf("%.*s, not %s\n", (int)b->len, (const char *)b->data, want ? want : "nothing");
	buf_free(b);
	return good;
}

static bool reads(const char *which, const char *home, const char *want)
{
	struct buf b = { 0 };
	const bool found = folders_read(&b, (struct text){ settings, sizeof(settings) - 1 }, (struct text){ home, strlen(home) }, which);

	return same(&b, found, want);
}

int main(void)
{
	char folder[] = "/tmp/folders_XXXXXX";
	char path[64];
	char want[64];
	struct buf b = { 0 };
	FILE *f;

	CHECK(reads("DESKTOP", "/home/a", "/home/a/Desktop"));
	CHECK(reads("DESKTOP", "/", "/Desktop"));
	CHECK(reads("MUSIC", "/home/a", "/home/a/Muziek \"mooi\""));
	CHECK(reads("PICTURES", "/home/a", "/data/pictures"));
	CHECK(reads("TEMPLATES", "/home/a", NULL) && reads("PUBLICSHARE", "/home/a", NULL) && reads("DOCUMENTS", "/home/a", NULL));
	CHECK(reads("DOWNLOAD", "/home/a", NULL) && reads("VIDEOS", "/home/a", NULL) && reads("", "/home/a", NULL) && reads("END", "/home/a", NULL));

	if (!mkdtemp(folder))
		return 1;
	setenv("HOME", folder, 1);
	unsetenv("XDG_DATA_HOME");
	unsetenv("XDG_CONFIG_HOME");
	CHECK(same(&b, folders_home(&b), folder));
	snprintf(want, sizeof(want), "%s/.local/share", folder);
	CHECK(same(&b, folders_data(&b), want));
	setenv("XDG_DATA_HOME", "not/from/the/root", 1);
	CHECK(same(&b, folders_data(&b), want));
	setenv("XDG_DATA_HOME", "/data", 1);
	CHECK(same(&b, folders_data(&b), "/data"));
	CHECK(same(&b, folders_user(&b, "DESKTOP"), NULL));
	snprintf(path, sizeof(path), "%s/.config", folder);
	mkdir(path, 0700);
	strncat(path, "/user-dirs.dirs", sizeof(path) - strlen(path) - 1);
	f = fopen(path, "w");
	if (f) {
		fputs(settings, f);
		fclose(f);
	}
	snprintf(want, sizeof(want), "%s/Desktop", folder);
	CHECK(same(&b, folders_user(&b, "DESKTOP"), want));
	setenv("XDG_CONFIG_HOME", folder, 1);
	CHECK(same(&b, folders_user(&b, "DESKTOP"), NULL));
	snprintf(path, sizeof(path), "%s/.config", folder);
	setenv("XDG_CONFIG_HOME", path, 1);
	CHECK(same(&b, folders_user(&b, "PICTURES"), "/data/pictures"));
	unsetenv("HOME");
	CHECK(folders_home(&b) && b.len && b.data[0] == '/');
	buf_free(&b);
	strncat(path, "/user-dirs.dirs", sizeof(path) - strlen(path) - 1);
	unlink(path);
	path[strlen(path) - 15] = 0;
	rmdir(path);
	rmdir(folder);
	printf("%s (folders)\n", failures ? "failed" : "ok");
	return failures != 0;
}
