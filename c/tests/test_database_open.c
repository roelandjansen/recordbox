// Makes a library in a file, upgrades older ones, and makes upgrades fail. That a library gets the
// tables it got before is checked by the app's own test (app/src/db/old_open.rs).

#define _GNU_SOURCE

#include <dirent.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include <sqlite3.h>

#include "../src/database.h"
#include "../src/database_open.h"
#include "../src/database_write.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static int64_t query(sqlite3 *db, const char *sql)
{
	sqlite3_stmt *s = NULL;
	int64_t n = -999;

	if (sqlite3_prepare_v2(db, sql, -1, &s, NULL) == SQLITE_OK && sqlite3_step(s) == SQLITE_ROW)
		n = sqlite3_column_int64(s, 0);
	sqlite3_finalize(s);
	return n;
}

static bool says(struct buf *error, const char *part)
{
	bool found;

	buf_add(error, "", 1);
	found = error->data && strstr((const char *)error->data, part);
	error->len = 0;
	return found;
}

// Opens a new file with what `sql` makes, and removes everything that is in the folder.
static sqlite3 *start(const char *dir, const char *path, const char *sql)
{
	DIR *d = opendir(dir);
	struct dirent *e;
	sqlite3 *db = NULL;

	while (d && (e = readdir(d))) {
		if (e->d_name[0] != '.')
			unlinkat(dirfd(d), e->d_name, 0);
	}
	if (d)
		closedir(d);
	CHECK(sqlite3_open(path, &db) == SQLITE_OK && sqlite3_exec(db, sql, NULL, NULL, NULL) == SQLITE_OK);
	return db;
}

// Number of copies; `name` gets the path of one.
static int copies(const char *dir, const char *start_of_name, char *name, size_t size)
{
	DIR *d = opendir(dir);
	struct dirent *e;
	int count = 0;

	while (d && (e = readdir(d))) {
		if (strstr(e->d_name, ".bak.db")) {
			CHECK(strncmp(e->d_name, start_of_name, strlen(start_of_name)) == 0 && strlen(e->d_name) == strlen("library.v2-20240131-235959.bak.db"));
			snprintf(name, size, "%s/%s", dir, e->d_name);
			count++;
		}
	}
	if (d)
		closedir(d);
	return count;
}

#define OLD "CREATE TABLE tracks(id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL); INSERT INTO tracks VALUES(5, '/a');"

static void test_open(const char *dir)
{
	char path[200];
	char copy[600] = "";
	struct text p;
	struct buf error = { 0 };
	sqlite3 *db;
	sqlite3 *other;

	snprintf(path, sizeof(path), "%s/library.db", dir);
	p = (struct text){ path, strlen(path) };

	// A new one, and the same again.
	db = start(dir, path, "");
	for (int i = 0; i < 2; i++) {
		CHECK(db_make_ready(db, p, &error) && error.len == 0 && sqlite3_get_autocommit(db));
		CHECK(query(db, "PRAGMA user_version") == DB_VERSION && query(db, "PRAGMA foreign_keys") == 1 && query(db, "PRAGMA synchronous") == 1);
		CHECK(query(db, "SELECT COUNT(*) FROM mytags") == 28 && query(db, "SELECT COUNT(*) FROM mytags WHERE parent=0") == 4);
		CHECK(query(db, "SELECT COUNT(*) FROM sqlite_master WHERE type='table'") == 23 && query(db, "SELECT COUNT(*) FROM sqlite_master WHERE sql LIKE 'CREATE INDEX%'") == 4);
	}
	CHECK(copies(dir, "", copy, sizeof(copy)) == 0 && db_make_sampler(db, &error) && sqlite3_close(db) == SQLITE_OK);

	// An older one.
	db = start(dir, path, OLD "PRAGMA user_version=2");
	CHECK(db_make_ready(db, p, &error) && query(db, "SELECT id FROM tracks WHERE raw_samples=0 AND key_text=''") == 5);
	CHECK(copies(dir, "library.v2-", copy, sizeof(copy)) == 1 && sqlite3_close(db) == SQLITE_OK);
	CHECK(sqlite3_open(copy, &db) == SQLITE_OK && query(db, "PRAGMA user_version") == 2 && query(db, "SELECT COUNT(*) FROM sqlite_master WHERE type='table'") == 1);
	CHECK(query(db, "SELECT id FROM tracks") == 5 && sqlite3_close(db) == SQLITE_OK);

	// A newer one.
	db = start(dir, path, OLD "PRAGMA user_version=4");
	CHECK(!db_make_ready(db, p, &error) && says(&error, "newer version of recordbox (schema 4)") && !db_make_ready(db, p, NULL));
	CHECK(query(db, "SELECT COUNT(*) FROM sqlite_master WHERE type='table'") == 1 && query(db, "PRAGMA user_version") == 4 && copies(dir, "", copy, sizeof(copy)) == 0);
	CHECK(sqlite3_close(db) == SQLITE_OK);

	// One that cannot be upgraded stays as it was.
	db = start(dir, path, OLD "CREATE VIEW cues AS SELECT 1 AS track_id");
	CHECK(!db_make_ready(db, p, &error) && says(&error, "views may not be indexed") && sqlite3_get_autocommit(db));
	CHECK(query(db, "SELECT COUNT(*) FROM sqlite_master WHERE type='table'") == 1 && query(db, "PRAGMA user_version") == 0);
	CHECK(copies(dir, "library.v0-", copy, sizeof(copy)) == 1 && sqlite3_close(db) == SQLITE_OK);

	// Without a copy it is not upgraded.
	db = start(dir, path, OLD);
	CHECK(!db_make_ready(db, TEXT("/nowhere/at/all/library.db"), &error) && error.len > 0);
	error.len = 0;
	CHECK(query(db, "SELECT COUNT(*) FROM sqlite_master WHERE type='table'") == 1 && sqlite3_close(db) == SQLITE_OK);

	// Another program is writing.
	db = start(dir, path, "PRAGMA journal_mode=WAL");
	CHECK(sqlite3_open(path, &other) == SQLITE_OK && sqlite3_exec(other, "BEGIN IMMEDIATE", NULL, NULL, NULL) == SQLITE_OK);
	CHECK(!db_make_ready(db, p, &error) && says(&error, "locked") && sqlite3_get_autocommit(db));
	CHECK(sqlite3_exec(other, "COMMIT", NULL, NULL, NULL) == SQLITE_OK && sqlite3_close(other) == SQLITE_OK && db_make_ready(db, p, &error));
	CHECK(sqlite3_close(db) == SQLITE_OK);

	// No library at all.
	db = start(dir, path, "");
	CHECK(sqlite3_close(db) == SQLITE_OK);
	{
		FILE *f = fopen(path, "w");

		CHECK(f && fputs("This is a text, and one that is long enough to be the start of a database if it were one. It is not.", f) >= 0 && fclose(f) == 0);
	}
	CHECK(sqlite3_open(path, &db) == SQLITE_OK && !db_make_ready(db, p, &error) && says(&error, "not a database") && sqlite3_close(db) == SQLITE_OK);
	CHECK(sqlite3_close(start(dir, path, "")) == SQLITE_OK && unlink(path) == 0);
	buf_free(&error);
}

int main(void)
{
	char dir[] = "/tmp/recordbox-open-XXXXXX";

	if (!mkdtemp(dir)) {
		perror("mkdtemp");
		return 1;
	}
	test_open(dir);
	CHECK(rmdir(dir) == 0);
	printf("%s (making a database)\n", failures ? "failed" : "ok");
	return failures != 0;
}
