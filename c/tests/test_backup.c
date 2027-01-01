// Backups of a small library: made, read, put back, stopped at every step, and damaged.

#define _GNU_SOURCE

#include <dirent.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include <sqlite3.h>

#include "../src/backup.h"
#include "../src/database.h"
#include "../src/database_file.h"
#include "../src/database_write.h"
#include "../src/zip.h"

static int failures;
static struct buf error;
static char root[] = "/tmp/recordbox-backup-XXXXXX";

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static bool says(const char *part)
{
	bool found;

	buf_add(&error, "", 1);
	found = error.data && strstr((const char *)error.data, part);
	if (!found)
		printf("it says: %s\n", error.data ? (const char *)error.data : "");
	error.len = 0;
	return found;
}

static const char *in(const char *name)
{
	static char path[64][200];
	static int next;

	next = (next + 1) % 64;
	snprintf(path[next], sizeof(path[next]), "%s/%s", root, name);
	return path[next];
}

static struct text of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

static bool put(const char *name, const char *what)
{
	FILE *f = fopen(in(name), "w");

	return f && fputs(what, f) >= 0 && fclose(f) == 0;
}

static bool has(const char *name, const char *what)
{
	char s[200] = "";
	FILE *f = fopen(in(name), "r");
	const size_t n = f ? fread(s, 1, sizeof(s) - 1, f) : 0;

	if (f)
		fclose(f);
	return f && n == strlen(what) && strcmp(s, what) == 0;
}

static bool there(const char *name)
{
	struct stat s;

	return lstat(in(name), &s) == 0;
}

// How many files a folder has, and how many of them are not complete.
static int files_in(const char *name, int *partial)
{
	DIR *d = opendir(in(name));
	int count = 0;

	*partial = 0;
	if (!d)
		return -1;
	for (const struct dirent *e; (e = readdir(d));) {
		if (e->d_name[0] == '.')
			continue;
		count++;
		*partial += strstr(e->d_name, ".partial") || strstr(e->d_name, ".snapshot");
	}
	closedir(d);
	return count;
}

struct steps {
	int left;					// until it is stopped; less than 0: never
	int count;
	uint64_t done;
	uint64_t total;
	bool back;					// it went back, or beyond the end
};

static bool progress(void *context, uint64_t done, uint64_t total, struct text what)
{
	struct steps *s = context;

	(void)what;
	if (s->total == total && done < s->done)
		s->back = true;
	if (done > total)
		s->back = true;
	s->done = done;
	s->total = total;
	s->count++;
	return s->left < 0 || s->left-- > 0;
}

static struct backup_request request(const char *archive, const char *library, struct steps *s)
{
	*s = (struct steps){ .left = -1 };
	return (struct backup_request){ of(in(archive)), of(in(library)), of(in("artwork")), true, progress, s };
}

static int64_t query(struct sqlite3 *db, const char *sql)
{
	sqlite3_stmt *s = NULL;
	int64_t n = -999;

	if (sqlite3_prepare_v2(db, sql, -1, &s, NULL) == SQLITE_OK && sqlite3_step(s) == SQLITE_ROW)
		n = sqlite3_column_int64(s, 0);
	sqlite3_finalize(s);
	return n;
}

static void add_track(struct sqlite3 *db, const char *path, const char *title, const char *artwork)
{
	struct db_track t = { .key = -1 };
	int64_t id;

	t.texts[DB_PATH] = of(path);
	t.texts[DB_TITLE] = of(title);
	t.texts[DB_ARTWORK] = of(artwork);
	CHECK(db_add_track(db, &t, &id, &error));
}

static struct sqlite3 *make(void)
{
	struct sqlite3 *db = NULL;

	CHECK(mkdir(in("artwork"), 0777) == 0 && mkdir(in("music"), 0777) == 0 && mkdir(in("music/deep"), 0777) == 0 && mkdir(in("artwork/folder"), 0777) == 0);
	CHECK(put("artwork/a.jpg", "picture a") && put("artwork/\xc3\xa9.png", "picture b") && put("artwork/\xff.jpg", "no name"));
	CHECK(put("music/one.mp3", "song one") && put("music/deep/two \"2\".FLAC", "song two") && put("music/tool", "no music"));
	CHECK(db_open(of(in("library.db")), &db, &error));
	add_track(db, in("music/one.mp3"), "One", "/other/artwork/a.jpg");
	add_track(db, in("music/deep/two \"2\".FLAC"), "Two", "");
	add_track(db, in("music/gone.mp3"), "Gone", "");
	add_track(db, in("music/tool"), "Tool", "");
	CHECK(db_set_setting(db, TEXT("prefs"), TEXT("{\"x\":1}"), &error));
	return db;
}

static void test_whole(struct sqlite3 *db)
{
	struct steps s;
	struct backup_request r = request("b.zip", "library.db", &s);
	struct backup_contents c = { 0 };
	struct backup_unpacked u = { 0 };
	struct buf copy = { 0 };
	struct sqlite3 *old = NULL;
	struct stat file;
	struct zip z;
	uint64_t size = 0;
	int partial;

	// Files of the user with names that are like it stay.
	CHECK(put("b.partial", "mine") && put("b.snapshot.db", "mine"));
	CHECK(backup_write(&r, &c, &size, &error) == BACKUP_DONE && error.len == 0);
	CHECK(c.tracks == 4 && c.pictures == 2 && c.music == 3 && c.missing == 1 && c.created.len == 25);
	CHECK(stat(r.archive.s, &file) == 0 && (uint64_t)file.st_size == size && !s.back && s.done == s.total && s.total > 0);
	CHECK(has("b.partial", "mine") && has("b.snapshot.db", "mine") && !there("b.zip.partial") && !there("b.zip.snapshot.db"));
	backup_free_contents(&c);
	CHECK(zip_open(&z, r.archive.s) && z.count == 8 && zip_find(&z, TEXT("preferences.json")) && zip_find(&z, TEXT("artwork/\xc3\xa9.png")));
	zip_close(&z);

	CHECK(backup_read(r.archive, &c, &error) && c.tracks == 4 && c.pictures == 2 && c.music == 3 && c.missing == 1 && c.created.len == 25);
	backup_free_contents(&c);

	// Afterwards there are other tracks, one file is another one, and others are not there.
	CHECK(sqlite3_exec(db, "DELETE FROM tracks WHERE title <> 'One'; UPDATE tracks SET title = 'Changed'", NULL, NULL, NULL) == SQLITE_OK);
	CHECK(put("music/one.mp3", "edited") && unlink(in("music/deep/two \"2\".FLAC")) == 0 && rmdir(in("music/deep")) == 0 && unlink(in("music/tool")) == 0);
	CHECK(put("artwork/a.jpg", "new a") && unlink(in("artwork/\xc3\xa9.png")) == 0);
	r = request("b.zip", "work/deeper", &s);
	CHECK(backup_unpack(&r, &u, &error) == BACKUP_DONE && error.len == 0 && !s.back && s.done == s.total);
	// Only music comes back outside of the folders of the app.
	CHECK(u.music == 1 && u.failed == 1 && u.contents.tracks == 4 && !there("music/tool"));
	CHECK(has("music/one.mp3", "edited") && has("music/deep/two \"2\".FLAC", "song two") && has("artwork/a.jpg", "new a") && has("artwork/\xc3\xa9.png", "picture b"));
	CHECK(files_in("artwork", &partial) == 4 && partial == 0 && files_in("music", &partial) == 2 && partial == 0);
	CHECK(files_in("work/deeper", &partial) == 1 && query(db, "SELECT COUNT(*) FROM tracks") == 1);
	backup_free_contents(&u.contents);

	CHECK(backup_restore(db, of(in("work/deeper")), of(in("copies/x")), &copy, &error) && error.len == 0 && !there("work/deeper"));
	CHECK(query(db, "SELECT COUNT(*) FROM tracks WHERE title IN ('One', 'Two', 'Gone', 'Tool')") == 4);
	CHECK(db_open_copy((struct text){ (const char *)copy.data, copy.len }, &old, &error) && query(old, "SELECT COUNT(*) FROM tracks WHERE title = 'Changed'") == 1);
	db_close(old);
	// Without a library to put back, nothing changes.
	CHECK(!backup_restore(db, of(in("work/deeper")), of(in("copies/x")), &copy, &error) && error.len > 0 && query(db, "SELECT COUNT(*) FROM tracks") == 4);
	error.len = 0;
	buf_free(&copy);
}

// Stopped at each step: only a backup that was complete already stays.
static void test_stopped(struct sqlite3 *db)
{
	struct steps s;
	struct backup_request r;
	struct backup_contents c = { 0 };
	struct backup_unpacked u = { 0 };
	uint64_t size = 0;
	int partial;
	int steps;

	r = request("s.zip", "library.db", &s);
	CHECK(backup_write(&r, &c, &size, &error) == BACKUP_DONE);
	backup_free_contents(&c);
	steps = s.count;
	CHECK(steps > 8 && unlink(in("s.zip")) == 0);
	for (int i = 0; i < steps - 1; i++) {
		r = request("s.zip", "library.db", &s);
		s.left = i;
		CHECK(backup_write(&r, &c, &size, &error) == BACKUP_CANCELLED && error.len == 0 && !there("s.zip") && !there("s.zip.partial") && !there("s.zip.snapshot.db"));
		backup_free_contents(&c);
	}
	r = request("b.zip", "work", &s);
	CHECK(backup_unpack(&r, &u, &error) == BACKUP_DONE);
	backup_free_contents(&u.contents);
	steps = s.count;
	for (int i = 0; i < steps; i++) {
		unlink(in("music/deep/two \"2\".FLAC"));
		unlink(in("artwork/a.jpg"));
		r = request("b.zip", "work", &s);
		s.left = i;
		u = (struct backup_unpacked){ 0 };
		CHECK(backup_unpack(&r, &u, &error) == BACKUP_CANCELLED && error.len == 0 && !there("work"));
		CHECK(files_in("artwork", &partial) >= 3 && partial == 0 && files_in("music/deep", &partial) >= 0 && partial == 0);
		backup_free_contents(&u.contents);
	}
	CHECK(query(db, "SELECT COUNT(*) FROM tracks") == 4);
}

static bool pack(const char *manifest, const char *library)
{
	struct zip_writer w;
	const bool done = zip_create(&w, in("x.zip")) && (!library || (zip_begin(&w, TEXT("library.db")) && zip_add(&w, library, strlen(library)) && zip_end(&w)))
		&& (!manifest || (zip_begin(&w, TEXT("manifest.json")) && zip_add(&w, manifest, strlen(manifest)) && zip_end(&w))) && zip_finish(&w);

	zip_close_writer(&w);
	return done;
}

static bool refused(const char *why)
{
	struct steps s;
	struct backup_request r = request("x.zip", "work", &s);
	struct backup_unpacked u = { 0 };
	const bool failed = backup_unpack(&r, &u, &error) == BACKUP_FAILED && !there("work");

	backup_free_contents(&u.contents);
	return failed && says(why);
}

static void test_refused(void)
{
	struct steps s;
	struct backup_request r = request("nowhere/b.zip", "library.db", &s);
	struct backup_contents c = { 0 };
	uint64_t size;

	CHECK(put("x.zip", "no zip") && refused("not a recordbox library backup"));
	CHECK(unlink(in("x.zip")) == 0 && refused("No such file"));
	CHECK(pack(NULL, "x") && refused("not a recordbox library backup"));
	CHECK(pack("{\"app\":\"other\",\"format\":1}", "x") && refused("not a recordbox library backup"));
	CHECK(pack("{\"app\":\"Recordbox\",\"format\":2}", "x") && refused("newer version"));
	CHECK(pack("{\"app\":\"Recordbox\"}", "x") && refused("contents list"));
	CHECK(pack("{\"app\":\"Recordbox\",\"format\":1,\"music\":[[\"a\"]]}", "x") && refused("contents list"));
	CHECK(pack("{\"app\":\"Recordbox\",\"format\":1}", NULL) && refused("no database file"));
	CHECK(pack("{\"app\":\"Recordbox\",\"format\":1}", "no database, and long enough to be seen as one that is damaged: 0123456789 0123456789 0123456789 0123456789") && refused("damaged"));
	CHECK(backup_write(&r, &c, &size, &error) == BACKUP_FAILED && error.len > 0);
	error.len = 0;
	backup_free_contents(&c);
	r = request("y.zip", "no library", &s);
	CHECK(backup_write(&r, &c, &size, &error) == BACKUP_FAILED && error.len > 0 && !there("y.zip") && !there("no library"));
	error.len = 0;
	backup_free_contents(&c);
}

static void remove_all(const char *path)
{
	DIR *d = opendir(path);

	if (d) {
		for (const struct dirent *e; (e = readdir(d));) {
			char next[600];

			if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0)
				continue;
			snprintf(next, sizeof(next), "%s/%s", path, e->d_name);
			if (unlink(next) != 0)
				remove_all(next);
		}
		closedir(d);
		rmdir(path);
	}
}

int main(void)
{
	struct sqlite3 *db;

	if (!mkdtemp(root))
		return 1;
	db = make();
	test_whole(db);
	test_stopped(db);
	test_refused();
	db_close(db);
	remove_all(root);
	buf_free(&error);
	printf("%s (backups)\n", failures ? "failed" : "ok");
	return failures != 0;
}
