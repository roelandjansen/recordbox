// Finding files in folders

#define _GNU_SOURCE

#include <ftw.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "../src/found.h"

static int failures;
static char base[] = "/tmp/rbx_found_XXXXXX";

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static struct text in(const char *path)
{
	static char texts[8][256];
	static size_t next;
	char *const s = texts[next++ % 8];

	snprintf(s, sizeof(texts[0]), "%s%s", base, path);
	return (struct text){ s, strlen(s) };
}

static void make(const char *path, size_t size)
{
	FILE *const f = fopen(in(path).s, "w");

	CHECK(f != NULL);
	if (!f)
		return;
	for (size_t i = 0; i < size; i++)
		fputc('x', f);
	fclose(f);
}

// What was found, behind the folder of this test, a space behind each
static bool is(const struct found *f, const char *wanted)
{
	char got[1024] = "";
	size_t n = 0;

	for (size_t i = 0; i < f->count; i++)
		n += (size_t)snprintf(got + n, sizeof(got) - n, "%s ", f->files[i].path.s + strlen(base));
	if (strcmp(got, wanted) == 0)
		return true;
	printf("found %s\n", got);
	return false;
}

static int drop(const char *path, const struct stat *s, int type, struct FTW *w)
{
	(void)s;
	(void)type;
	(void)w;
	return remove(path);
}

int main(void)
{
	static const char *const folders[] = { "/a", "/a/deep", "/b", "/.hidden", "/a/.Trash-1000" };
	struct found f = { 0 };
	struct text places[3];
	size_t first = 0;
	size_t n;

	CHECK(mkdtemp(base) != NULL);
	for (size_t i = 0; i < 5; i++)
		CHECK(mkdir(in(folders[i]).s, 0700) == 0);
	make("/a/Song One.mp3", 5);
	make("/a/deep/song one.MP3", 7);
	make("/a/deep/two.wav", 1);
	make("/a/deep/notes.txt", 1);
	make("/a/._Song One.mp3", 1);
	make("/a/.Trash-1000/gone.mp3", 1);
	make("/b/three.flac", 1);
	make("/.hidden/four.mp3", 1);
	CHECK(symlink(in("").s, in("/a/deep/back").s) == 0 && symlink(in("/b").s, in("/a/link").s) == 0 && symlink(in("/b/three.flac").s, in("/a/five.flac").s) == 0 && symlink(in("/nowhere").s, in("/a/broken.mp3").s) == 0);

	places[0] = in("/a");
	CHECK(find_music(&f, places, 1));
	// (By the links it is found in more than one place.)
	CHECK(is(&f, "/a/Song One.mp3 /a/deep/back/b/three.flac /a/deep/song one.MP3 /a/deep/two.wav /a/five.flac /a/link/three.flac "));
	found_free(&f);
	CHECK(unlink(in("/a/deep/back").s) == 0 && unlink(in("/a/link").s) == 0);
	// A file and a folder that are given twice, a folder within another, and a hidden one that is asked for
	places[0] = in("/b/three.flac");
	places[1] = in("/b");
	places[2] = in("/.hidden");
	CHECK(find_music(&f, places, 3) && is(&f, "/.hidden/four.mp3 /b/three.flac "));
	found_free(&f);
	places[0] = in("/a");
	places[1] = in("/a/deep");
	places[2] = in("/not there");
	CHECK(find_names(&f, places, 3) && f.count == 6);
	n = found_named(&f, (struct text){ "SONG ONE.mp3", 12 }, &first);
	CHECK(n == 2 && text_equal(f.files[first].path, in("/a/Song One.mp3")) && text_equal(f.files[first + 1].path, in("/a/deep/song one.MP3")));
	CHECK(found_named(&f, TEXT("gone.mp3"), &first) == 0 && found_named(&f, TEXT("zzz"), &first) == 0 && found_named(&f, TEXT(""), &first) == 0);
	found_free(&f);
	CHECK(find_names(&f, NULL, 0) && f.count == 0 && found_named(&f, TEXT("x"), &first) == 0);
	found_free(&f);

	places[0] = in("/a/Song One.mp3");
	places[1] = in("/a/deep/song one.MP3");
	places[2] = in("/a/gone");
	CHECK(find_lost(places, 1, 5) == 0 && find_lost(places, 1, 6) == SIZE_MAX && find_lost(places, 1, 0) == 0 && find_lost(places, 2, 0) == SIZE_MAX);
	CHECK(find_lost(places, 3, 7) == 1 && find_lost(places, 3, 9) == SIZE_MAX && find_lost(places, 0, 5) == SIZE_MAX);
	places[2] = places[0];
	CHECK(find_lost(places, 3, 5) == SIZE_MAX);

	CHECK(nftw(base, drop, 8, FTW_DEPTH | FTW_PHYS) == 0);
	printf("%s (finding files)\n", failures ? "failed" : "ok");
	return failures != 0;
}
