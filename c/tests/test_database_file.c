// Opens, copies and replaces databases, with other programs that hold them, and files that are damaged. The app's
// own tests do the same with an encrypted library.

#define _GNU_SOURCE

#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include <sqlite3.h>

#include "../src/database_file.h"
#include "../src/database_open.h"

static int failures;
static char folder[] = "/tmp/recordbox-file-XXXXXX";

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

static bool run(sqlite3 *db, const char *sql)
{
	return sqlite3_exec(db, sql, NULL, NULL, NULL) == SQLITE_OK;
}

static bool says(struct buf *error, const char *part)
{
	bool found;

	buf_add(error, "", 1);
	found = error->data && strstr((const char *)error->data, part);
	if (!found)
		printf("it says: %s\n", error->data ? (const char *)error->data : "");
	error->len = 0;
	return found;
}

// A name in the folder; the last four are kept.
static struct text at(const char *name)
{
	static char names[4][300];
	static int n;

	n = (n + 1) % 4;
	snprintf(names[n], sizeof(names[n]), "%s/%s", folder, name);
	return (struct text){ names[n], strlen(names[n]) };
}

static bool there(const char *name)
{
	return access(at(name).s, F_OK) == 0;
}

static void gone(const char *name)
{
	const char *const ends[] = { "", "-wal", "-shm", "-journal" };

	for (size_t i = 0; i < 4; i++) {
		char file[200];

		snprintf(file, sizeof(file), "%s%s", name, ends[i]);
		unlink(at(file).s);
	}
}

static void test_open(void)
{
	struct buf error = { 0 };
	sqlite3 *db;
	sqlite3_stmt *s;

	CHECK(db_open(at("library.db"), &db, &error) && error.len == 0 && db_version(db) == DB_VERSION);
	CHECK(query(db, "PRAGMA busy_timeout") == 5000 && query(db, "SELECT COUNT(*) FROM mytags") == 28);
	// Somebody still has a list.
	CHECK(sqlite3_prepare_v2(db, "SELECT 7", -1, &s, NULL) == SQLITE_OK);
	db_close(db);
	CHECK(sqlite3_step(s) == SQLITE_ROW && sqlite3_column_int(s, 0) == 7 && sqlite3_finalize(s) == SQLITE_OK);
	CHECK(!there("library.db-wal"));
	db_close(NULL);

	CHECK(db_open(TEXT(":memory:"), &db, &error) && db_version(db) == DB_VERSION);
	db_close(db);
	CHECK(!db_open(at("no/such/folder.db"), &db, &error) && !db && says(&error, "no/such/folder.db"));
	CHECK(!db_open((struct text){ "/tmp/a\0b", 8 }, &db, &error) && !db && says(&error, "not the name"));
	CHECK(!db_open(at("no/such/folder.db"), &db, NULL) && !db);
	// A copy has to be there, and is not made.
	CHECK(!db_open_copy(at("none.db"), &db, &error) && !db && says(&error, "none.db") && !there("none.db"));

	// A newer one is closed again, and not changed.
	CHECK(db_open_copy(at("library.db"), &db, &error) && run(db, "PRAGMA user_version = 99"));
	db_close(db);
	CHECK(!db_open(at("library.db"), &db, &error) && !db && says(&error, "schema 99"));
	gone("library.db");
	buf_free(&error);
}

static void test_transactions(void)
{
	struct buf error = { 0 };
	sqlite3 *db;
	sqlite3 *other;
	struct stat file;

	CHECK(db_open(at("library.db"), &db, &error) && db_open_copy(at("library.db"), &other, &error));
	CHECK(db_begin(db, &error) && run(db, "INSERT INTO tracks(id, path) VALUES(1, '/a')") && query(other, "SELECT COUNT(*) FROM tracks") == 0);
	CHECK(!db_begin(db, &error) && says(&error, "within a transaction") && db_commit(db, &error) && query(other, "SELECT COUNT(*) FROM tracks") == 1);
	CHECK(!db_commit(db, &error) && says(&error, "no transaction"));
	CHECK(db_begin(db, &error) && run(db, "DELETE FROM tracks"));
	db_rollback(db);
	db_rollback(db);
	CHECK(query(db, "SELECT COUNT(*) FROM tracks") == 1 && sqlite3_get_autocommit(db));

	// It cannot be saved: nothing of it stays, and the next one can begin.
	CHECK(db_begin(db, &error) && run(db, "PRAGMA defer_foreign_keys = ON") && run(db, "INSERT INTO tracks(id, path) VALUES(2, '/b')"));
	CHECK(run(db, "INSERT INTO cues(track_id, kind, slot, start) VALUES(77, 0, 0, 0)") && !db_commit(db, &error) && says(&error, "FOREIGN KEY"));
	CHECK(sqlite3_get_autocommit(db) && query(db, "SELECT COUNT(*) FROM tracks") == 1 && db_begin(db, &error) && db_commit(db, &error));

	// The log.
	CHECK(stat(at("library.db-wal").s, &file) == 0 && file.st_size > 0 && db_flush(db, false, &error) && db_flush(db, true, &error));
	CHECK(stat(at("library.db-wal").s, &file) == 0 && file.st_size == 0);
	// Somebody else is reading what is older.
	CHECK(run(other, "BEGIN") && query(other, "SELECT COUNT(*) FROM tracks") == 1 && run(db, "DELETE FROM tracks") && sqlite3_busy_timeout(db, 1) == SQLITE_OK);
	CHECK(db_flush(db, false, &error) && !db_flush(db, true, &error) && says(&error, "locked") && run(other, "COMMIT"));
	db_close(other);
	CHECK(db_make_single(db, &error) && !there("library.db-wal"));
	db_close(db);
	gone("library.db");
	buf_free(&error);
}

static void *let_go(void *db)
{
	usleep(300 * 1000);
	CHECK(run(db, "COMMIT"));
	return NULL;
}

static void test_backup(void)
{
	struct buf error = { 0 };
	sqlite3 *db;
	sqlite3 *other;
	pthread_t thread;
	FILE *f;

	CHECK(db_open(at("library.db"), &db, &error) && run(db, "INSERT INTO tracks(id, path, title) VALUES(1, '/a', 'One'), (2, '/b', 'Two')"));
	CHECK(run(db, "INSERT INTO waves VALUES(1, zeroblob(300000), x'')"));
	CHECK(db_copy(db, at("it's a copy.db"), &error) && !db_copy(db, at("it's a copy.db"), &error) && says(&error, "already exists"));
	CHECK(!db_copy(db, at("no/folder/copy.db"), &error) && error.len > 0);
	error.len = 0;
	CHECK(db_check(at("it's a copy.db")) == DB_SOUND && db_check(at("library.db")) == DB_SOUND);

	// The library changes after that, and comes back.
	CHECK(run(db, "DELETE FROM tracks WHERE id = 1") && run(db, "UPDATE tracks SET title = 'Other'") && run(db, "CREATE TABLE more(a)"));
	CHECK(db_replace(db, at("it's a copy.db"), &error) && query(db, "SELECT COUNT(*) FROM tracks WHERE title IN ('One', 'Two')") == 2);
	CHECK(query(db, "SELECT COUNT(*) FROM sqlite_master WHERE name = 'more'") == 0 && query(db, "SELECT LENGTH(data) FROM waves") == 300000);
	CHECK(query(db, "SELECT COUNT(*) FROM pragma_journal_mode WHERE journal_mode = 'wal'") == 1);

	// Another program is writing, and ends in time; then one that does not.
	CHECK(db_open_copy(at("library.db"), &other, &error) && run(db, "DELETE FROM tracks") && run(other, "BEGIN IMMEDIATE"));
	CHECK(pthread_create(&thread, NULL, let_go, other) == 0 && db_replace(db, at("it's a copy.db"), &error) && pthread_join(thread, NULL) == 0);
	CHECK(query(db, "SELECT COUNT(*) FROM tracks") == 2 && run(db, "DELETE FROM tracks") && run(other, "BEGIN IMMEDIATE"));
	CHECK(!db_replace(db, at("it's a copy.db"), &error) && says(&error, "locked") && query(db, "SELECT COUNT(*) FROM tracks") == 0);
	CHECK(run(other, "COMMIT"));
	db_close(other);

	// What is no library does not come in its place.
	CHECK(!db_replace(db, at("none.db"), &error) && says(&error, "none.db") && !there("none.db") && query(db, "SELECT COUNT(*) FROM mytags") == 28);
	db_close(db);

	CHECK(db_check(at("none.db")) == DB_DAMAGED && !there("none.db"));
	CHECK(sqlite3_open(at("other.db").s, &db) == SQLITE_OK && run(db, "CREATE TABLE a(b); CREATE INDEX tracks ON a(b)") && sqlite3_close(db) == SQLITE_OK);
	CHECK(db_check(at("other.db")) == DB_OTHER);
	f = fopen(at("it's a copy.db").s, "r+");
	CHECK(f && fseek(f, 8192, SEEK_SET) == 0);
	for (int i = 0; i < 8192; i++)
		fputc(0x5a, f);
	CHECK(fclose(f) == 0 && db_check(at("it's a copy.db")) == DB_DAMAGED);
	gone("it's a copy.db");
	gone("other.db");
	gone("library.db");
	buf_free(&error);
}

static void test_artwork(void)
{
	struct buf error = { 0 };
	sqlite3 *db;

	CHECK(db_open(TEXT(":memory:"), &db, &error));
	CHECK(run(db, "INSERT INTO tracks(id, path, artwork) VALUES(-3, 'a', '/old/artwork/x.jpg'), (1, 'b', ''), (2, 'c', '/music/cover.jpg'),"
		"(3, 'd', '/new/artwork/y.jpg'), (4, 'e', 'artwork/z é.png'), (5, 'f', '/artwork'), (6, 'g', '/old/artwork//w.jpg')"));
	for (int i = 0; i < 2; i++) {
		CHECK(db_move_artwork(db, i ? TEXT("/new/artwork/") : TEXT("/new/artwork"), &error) && sqlite3_get_autocommit(db));
		CHECK(query(db, "SELECT COUNT(*) FROM tracks WHERE (id, artwork) IN (VALUES(-3, '/new/artwork/x.jpg'), (1, ''), (2, '/music/cover.jpg'),"
			"(3, '/new/artwork/y.jpg'), (4, '/new/artwork/z é.png'), (5, '/artwork'), (6, '/new/artwork/w.jpg'))") == 7);
	}
	// All or none.
	CHECK(run(db, "CREATE TRIGGER no BEFORE UPDATE ON tracks WHEN NEW.id = 4 BEGIN SELECT RAISE(ABORT, 'forced'); END"));
	CHECK(!db_move_artwork(db, TEXT("/third"), &error) && says(&error, "forced") && query(db, "SELECT COUNT(*) FROM tracks WHERE artwork LIKE '/third%'") == 0);
	CHECK(sqlite3_get_autocommit(db));
	db_close(db);
	buf_free(&error);
}

static void test_waves(void)
{
	struct buf error = { 0 };
	sqlite3 *db;
	sqlite3_blob *wave = NULL;
	size_t size = 0;
	char part[4] = "";

	CHECK(db_open(TEXT(":memory:"), &db, &error) && run(db, "INSERT INTO tracks(id, path) VALUES(5, 'a'); INSERT INTO waves VALUES(5, CAST('0123456789' AS BLOB), x'')"));
	CHECK(!db_open_wave(db, 6, &size) && (wave = db_open_wave(db, 5, &size)) && size == 10);
	CHECK(db_read_wave(wave, 7, part, 3) && strcmp(part, "789") == 0 && !db_read_wave(wave, 8, part, 3) && !db_read_wave(wave, SIZE_MAX, part, 3) && db_read_wave(wave, 0, part, 0));
	db_close_wave(wave);
	db_close_wave(NULL);
	db_close(db);
	buf_free(&error);
}

static const char of_rekordbox[] =
	"CREATE TABLE djmdContent(ID, FolderPath, AnalysisDataPath, FileType, Rating, ColorID, DJPlayCount, BPM, rb_local_deleted);"
	"CREATE TABLE djmdCue(ContentID, InMsec, OutMsec, Kind, Color, ActiveLoop, Comment, updated_at, rb_local_deleted);"
	"CREATE TABLE djmdKey(ID, ScaleName, rb_local_deleted); CREATE TABLE djmdMyTag(ID, Name, ParentID, Seq, Attribute, rb_local_deleted);"
	"CREATE TABLE djmdSongMyTag(ContentID, MyTagID, rb_local_deleted);"
	"CREATE TABLE djmdPlaylist(id, seq, name, Attribute, ParentID, SmartList, rb_local_deleted);"
	"CREATE TABLE djmdSongPlaylist(PlaylistID, ContentID, TrackNo, rb_local_deleted);";

static void test_rekordbox(void)
{
	struct buf error = { 0 };
	sqlite3 *db;
	FILE *f;

	CHECK(sqlite3_open(at("master.db").s, &db) == SQLITE_OK);
	CHECK(run(db, of_rekordbox) && sqlite3_close(db) == SQLITE_OK);
	CHECK(db_open_rekordbox(at("master.db"), &db, &error) && error.len == 0 && query(db, "SELECT COUNT(*) FROM djmdCue") == 0);
	CHECK(!run(db, "INSERT INTO djmdKey VALUES(1, 2, 3)"));
	db_close(db);

	CHECK(sqlite3_open(at("master.db").s, &db) == SQLITE_OK && run(db, "ALTER TABLE djmdCue RENAME COLUMN InMsec TO InMs; ALTER TABLE djmdCue RENAME COLUMN Kind TO K; DROP TABLE djmdKey"));
	CHECK(sqlite3_close(db) == SQLITE_OK && !db_open_rekordbox(at("master.db"), &db, &error) && !db);
	CHECK(says(&error, "(missing: djmdCue.InMsec, djmdCue.Kind, djmdKey); nothing was imported"));
	CHECK(!db_open_rekordbox(at("master.db"), &db, NULL));
	gone("master.db");

	CHECK(!db_open_rekordbox(at("master.db"), &db, &error) && !db && says(&error, "master.db") && !there("master.db"));
	f = fopen(at("master.db").s, "w");
	CHECK(f && fclose(f) == 0 && !db_open_rekordbox(at("master.db"), &db, &error) && says(&error, "empty or unreadable"));
	f = fopen(at("master.db").s, "w");
	for (int i = 0; i < 4096; i++)
		fputc('a' + i % 26, f);
	CHECK(fclose(f) == 0 && !db_open_rekordbox(at("master.db"), &db, &error) && says(&error, "(unsupported version?): file is not a database"));
	gone("master.db");
	buf_free(&error);
}

int main(void)
{
	if (!mkdtemp(folder)) {
		perror("mkdtemp");
		return 1;
	}
	test_open();
	test_transactions();
	test_backup();
	test_artwork();
	test_waves();
	test_rekordbox();
	CHECK(rmdir(folder) == 0);
	printf("%s (files with a database)\n", failures ? "failed" : "ok");
	return failures != 0;
}
