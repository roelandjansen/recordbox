// Changes a small library and reads it back, and makes changes fail halfway. That the app's library is
// changed as before is checked by the app's own test (app/src/db/old_writes.rs).

#include <math.h>
#include <stdio.h>
#include <string.h>

#include <sqlite3.h>

#include "../src/database_write.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static const char schema[] =
	"PRAGMA foreign_keys=ON;"
	"CREATE TABLE tracks(id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, title TEXT, artist TEXT, album TEXT, album_artist TEXT, genre TEXT, label TEXT,"
	" remixer TEXT, original_artist TEXT, composer TEXT, lyricist TEXT, mix_name TEXT, comment TEXT, grouping TEXT, message TEXT,"
	" year INTEGER, track_no INTEGER, disc_no INTEGER, release_date TEXT, duration REAL, sample_rate INTEGER, bitrate INTEGER, bit_depth INTEGER,"
	" file_size INTEGER, file_type TEXT, bpm REAL, key INTEGER, rating INTEGER, color INTEGER, date_added TEXT, date_created TEXT, play_count INTEGER,"
	" analyzed INTEGER, grid_locked INTEGER, autoload_hotcue INTEGER, gain_db REAL, artwork TEXT, raw_samples INTEGER, key_manual INTEGER, key_text TEXT);"
	"CREATE TABLE cues(id INTEGER PRIMARY KEY, track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE, kind INTEGER, slot INTEGER,"
	" start REAL NOT NULL, end_ REAL, color INTEGER, comment TEXT, active_loop INTEGER);"
	"CREATE TABLE grids(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, json TEXT NOT NULL);"
	"CREATE TABLE waves(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, data BLOB NOT NULL, preview BLOB NOT NULL);"
	"CREATE TABLE playlists(id INTEGER PRIMARY KEY, parent INTEGER NOT NULL, name TEXT NOT NULL, kind INTEGER NOT NULL, seq INTEGER NOT NULL, smart TEXT);"
	"CREATE TABLE playlist_tracks(playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,"
	" track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE, seq INTEGER NOT NULL);"
	"CREATE TABLE mytags(id INTEGER PRIMARY KEY, parent INTEGER NOT NULL, name TEXT NOT NULL, seq INTEGER NOT NULL);"
	"CREATE TABLE track_tags(track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,"
	" tag_id INTEGER NOT NULL REFERENCES mytags(id) ON DELETE CASCADE, PRIMARY KEY(track_id, tag_id));"
	"CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);"
	"CREATE TABLE peaks(track_id INTEGER PRIMARY KEY, peak REAL NOT NULL);"
	"CREATE TABLE media_stamps(track_id INTEGER PRIMARY KEY, size INTEGER NOT NULL, mtime INTEGER NOT NULL);"
	"CREATE TABLE vocals(track_id INTEGER PRIMARY KEY, data BLOB NOT NULL);"
	"CREATE TABLE xml_extra(track_id INTEGER PRIMARY KEY, json TEXT NOT NULL);"
	"CREATE TABLE trash(id INTEGER PRIMARY KEY, track_id INTEGER NOT NULL, path TEXT NOT NULL, title TEXT NOT NULL, artist TEXT NOT NULL,"
	" removed_at INTEGER NOT NULL, json TEXT NOT NULL, wave BLOB, preview BLOB);"
	"CREATE TABLE histories(id INTEGER PRIMARY KEY, name TEXT NOT NULL, date TEXT NOT NULL);"
	"CREATE TABLE history_entries(id INTEGER PRIMARY KEY, history_id INTEGER NOT NULL REFERENCES histories(id) ON DELETE CASCADE,"
	" track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE, played_at INTEGER NOT NULL);"
	"CREATE TABLE tag_list(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, seq INTEGER NOT NULL);"
	"CREATE TABLE track_matches(a INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE, b INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE, PRIMARY KEY(a, b));";

// The first number of a query's result.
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

// A track with something else in every field.
static struct db_track some_track(struct text path)
{
	static const char letters[] = "abcdefghijklmnopqrstuvwxyz";
	struct db_track t = {
		.file_size = 8000000000, .raw_samples = 9000000000, .duration = 200.5, .sample_rate = 4000000000, .bitrate = 320, .bit_depth = 24,
		.year = -5, .track_no = 3, .disc_no = 1, .play_count = 12, .rating = 5, .color = 8, .autoload = true,
		.analyzed = 2, .grid_locked = false, .key_manual = true, .key = -1, .bpm = 127.5, .gain = (double)NAN,
	};

	for (size_t i = 0; i < DB_TRACK_TEXTS; i++)
		t.texts[i] = (struct text){ letters + i, 1 + i % 3 };
	t.texts[DB_PATH] = path;
	t.texts[DB_MESSAGE] = (struct text){ 0 };
	return t;
}

static void check_track(sqlite3 *db, int64_t id, const struct db_track *t)
{
	sqlite3_stmt *rows = db_track(db, id);
	struct db_track r;

	CHECK(db_next_track(rows, &r) == DB_ROW);
	for (size_t i = 0; i < DB_TRACK_TEXTS; i++)
		CHECK(text_equal(r.texts[i], t->texts[i]));
	CHECK(r.id == id && r.file_size == t->file_size && r.raw_samples == t->raw_samples && r.duration == t->duration);
	CHECK(r.sample_rate == t->sample_rate && r.bitrate == t->bitrate && r.bit_depth == t->bit_depth);
	CHECK(r.year == t->year && r.track_no == t->track_no && r.disc_no == t->disc_no && r.play_count == t->play_count);
	CHECK(r.rating == t->rating && r.color == t->color && r.autoload == t->autoload && r.analyzed == t->analyzed);
	CHECK(r.grid_locked == t->grid_locked && r.key_manual == t->key_manual && r.key == t->key && r.bpm == t->bpm);
	CHECK(isnan(t->gain) ? isnan(r.gain) : r.gain == t->gain);
	db_end(rows);
}

static void test_tracks(sqlite3 *db)
{
	struct buf error = { 0 };
	struct db_track t = some_track(TEXT("/a.mp3"));
	int64_t a = 0;
	int64_t b = 0;

	CHECK(db_add_track(db, &t, &a, &error) && a == 1);
	check_track(db, a, &t);
	CHECK(!db_add_track(db, &t, &b, &error) && b == 0 && says(&error, "UNIQUE constraint failed: tracks.path"));
	CHECK(!db_add_track(db, &t, &b, NULL));
	t = some_track(TEXT("/b.mp3"));
	CHECK(db_add_track(db, &t, &b, &error) && b == 2);
	t.id = b;
	t.texts[DB_TITLE] = TEXT("New");
	t.gain = -3.25;
	t.key = 7;
	t.grid_locked = true;
	t.autoload = false;
	CHECK(db_change_track(db, &t, &error));
	check_track(db, b, &t);
	CHECK(db_change_track_id(db, b, 9, &error) && !db_change_track_id(db, 9, a, NULL));
	check_track(db, 9, &t);
	CHECK(db_change_track_id(db, 9, 2, &error) && error.len == 0);
	buf_free(&error);
}

static void test_cues(sqlite3 *db)
{
	struct buf error = { 0 };
	struct db_cue c = { .track = 1, .hot = true, .slot = 3, .start = 1.5, .end = (double)NAN, .comment = TEXT("Drop"), .color = 200 };
	struct db_cue list[2];
	int64_t id = 0;

	CHECK(db_save_cue(db, &c, &id, &error) && id == 1);
	c.id = id;
	c.end = 2.5;
	c.active_loop = true;
	CHECK(db_save_cue(db, &c, &id, &error) && id == 1);
	CHECK(query(db, "SELECT COUNT(*) FROM cues WHERE track_id=1 AND kind=1 AND slot=3 AND start=1.5 AND end_=2.5 AND color=200 AND comment='Drop' AND active_loop=1") == 1);
	list[0] = c;
	list[1] = c;
	list[1].start = (double)NAN;
	CHECK(!db_replace_cues(db, 1, list, 2, &error) && says(&error, "NOT NULL") && query(db, "SELECT COUNT(*) FROM cues") == 1);
	list[1].start = 9;
	list[1].hot = false;
	CHECK(db_replace_cues(db, 1, list, 2, &error) && query(db, "SELECT SUM(start * 2) FROM cues") == 21);
	CHECK(db_delete_cue(db, query(db, "SELECT MAX(id) FROM cues"), &error) && query(db, "SELECT COUNT(*) FROM cues") == 1);
	buf_free(&error);
}

static void test_values(sqlite3 *db)
{
	struct buf error = { 0 };
	int64_t n;

	CHECK(db_set_value(db, DB_GRID, 1, TEXT("{}"), &error) && query(db, "SELECT typeof(json)='text' FROM grids") == 1);
	CHECK(db_set_value(db, DB_VOCAL, 1, TEXT(""), &error) && query(db, "SELECT typeof(data)='blob' AND length(data)=0 FROM vocals") == 1);
	CHECK(db_delete_vocals(db, &error) && query(db, "SELECT COUNT(*) FROM vocals") == 0);
	CHECK(db_set_value(db, DB_XML_EXTRA, 1, TEXT("{}"), &error) && db_set_value(db, DB_XML_EXTRA, 1, (struct text){ 0 }, &error));
	CHECK(query(db, "SELECT COUNT(*) FROM xml_extra") == 0);
	CHECK(!db_set_value(db, DB_WAVE, 1, TEXT("x"), &error) && says(&error, "not a value that can be set"));
	CHECK(!db_set_value(db, DB_REMOVED, 1, TEXT("x"), NULL) && !db_set_value(db, DB_VALUES, 1, TEXT("x"), NULL));
	CHECK(db_set_wave(db, 1, (struct text){ "\0\1", 2 }, (struct text){ 0 }, &error) && query(db, "SELECT data=x'0001' AND length(preview)=0 FROM waves") == 1);
	CHECK(db_set_peak(db, 1, 0.5, &error) && !db_set_peak(db, 1, (double)NAN, &error) && says(&error, "NOT NULL") && query(db, "SELECT peak*2 FROM peaks") == 1);
	CHECK(db_set_file_stamp(db, 1, 10, 20, &error) && db_set_file_stamp(db, 1, 30, 40, &error) && query(db, "SELECT size+mtime FROM media_stamps") == 70);
	CHECK(db_set_setting(db, TEXT("a"), TEXT("b"), &error) && db_set_setting(db, TEXT("a"), (struct text){ 0 }, &error) && query(db, "SELECT value='' FROM settings") == 1);

	CHECK(db_add_removed(db, 1, &(struct db_removed){ .time = 50, .title = TEXT("T"), .path = TEXT("/a") }, TEXT("{1}"), &error));
	CHECK(db_add_removed(db, 2, &(struct db_removed){ .time = 60, .path = TEXT("/b") }, TEXT("{2}"), &error));
	CHECK(query(db, "SELECT wave=x'0001' AND track_id=1 AND removed_at=50 AND title='T' AND artist='' AND json='{1}' FROM trash WHERE id=1") == 1);
	CHECK(query(db, "SELECT wave IS NULL FROM trash WHERE id=2") == 1);
	CHECK(db_restore_wave(db, 2, 2, &error) && query(db, "SELECT COUNT(*) FROM waves") == 1);
	CHECK(db_restore_wave(db, 2, 1, &error) && query(db, "SELECT data=x'0001' FROM waves WHERE track_id=2") == 1);
	CHECK(db_purge_removed(db, 60, &n, &error) && n == 1 && db_purge_removed(db, INT64_MAX, &n, &error) && n == 1);
	CHECK(db_delete_removed(db, 1, &error) && error.len == 0);
	buf_free(&error);
}

static void test_playlists(sqlite3 *db)
{
	struct buf error = { 0 };
	int64_t folder = 0;
	int64_t set = 0;
	int64_t smart = 0;

	CHECK(db_add_playlist(db, 0, 1, TEXT("Folder"), (struct text){ 0 }, &folder, &error));
	CHECK(db_add_playlist(db, folder, 0, TEXT("Set"), (struct text){ 0 }, &set, &error));
	CHECK(db_add_playlist(db, folder, 2, TEXT("Smart"), TEXT("{}"), &smart, &error) && query(db, "SELECT seq FROM playlists WHERE smart='{}'") == 1);
	CHECK(query(db, "SELECT COUNT(*) FROM playlists WHERE smart IS NULL AND seq=0") == 2);
	CHECK(db_move_playlist(db, smart, folder, 0, &error) && query(db, "SELECT seq FROM playlists WHERE name='Set'") == 1);
	CHECK(db_rename_playlist(db, set, TEXT("S"), &error) && db_set_smart(db, smart, TEXT("[]"), &error) && db_set_playlist_seq(db, set, 5, &error));
	CHECK(query(db, "SELECT seq FROM playlists WHERE name='S'") == 5 && query(db, "SELECT COUNT(*) FROM playlists WHERE smart='[]'") == 1);

	CHECK(db_set_playlist_tracks(db, set, (const int64_t[]){ 2, 1, 2 }, 3, &error) && query(db, "SELECT SUM(track_id * seq) FROM playlist_tracks") == 5);
	CHECK(!db_set_playlist_tracks(db, set, (const int64_t[]){ 1, 77 }, 2, &error) && says(&error, "FOREIGN KEY") && query(db, "SELECT COUNT(*) FROM playlist_tracks") == 3);
	CHECK(sqlite3_get_autocommit(db));
	// In a transaction of the caller.
	CHECK(sqlite3_exec(db, "BEGIN", NULL, NULL, NULL) == SQLITE_OK);
	CHECK(db_set_playlist_tracks(db, set, NULL, 0, &error) && !sqlite3_get_autocommit(db) && query(db, "SELECT COUNT(*) FROM playlist_tracks") == 0);
	CHECK(sqlite3_exec(db, "ROLLBACK", NULL, NULL, NULL) == SQLITE_OK && query(db, "SELECT COUNT(*) FROM playlist_tracks") == 3);

	// Folders in each other.
	CHECK(db_move_playlist(db, folder, set, 0, &error) && db_delete_playlist(db, folder, &error));
	CHECK(query(db, "SELECT COUNT(*) FROM playlists") == 0 && query(db, "SELECT COUNT(*) FROM playlist_tracks") == 0 && error.len == 0);
	buf_free(&error);
}

static void test_tags(sqlite3 *db)
{
	struct buf error = { 0 };
	int64_t a = 0;
	int64_t b = 0;
	int64_t history = 0;

	CHECK(db_add_tag(db, 0, TEXT("A"), &a, &error) && db_add_tag(db, a, TEXT("B"), &b, &error) && db_rename_tag(db, b, TEXT("C"), &error));
	CHECK(db_set_track_tag(db, 1, b, true, &error) && db_set_track_tag(db, 1, b, true, &error) && query(db, "SELECT COUNT(*) FROM track_tags") == 1);
	CHECK(!db_set_track_tag(db, 1, 99, true, &error) && says(&error, "FOREIGN KEY"));
	CHECK(db_set_track_tag(db, 1, b, false, &error) && query(db, "SELECT COUNT(*) FROM track_tags") == 0);
	CHECK(db_delete_tag(db, a, &error) && query(db, "SELECT COUNT(*) FROM mytags") == 0);

	CHECK(db_set_tag_list(db, (const int64_t[]){ 2, 1, 2 }, 3, &error) && query(db, "SELECT SUM(track_id * 10 + seq) FROM tag_list") == 31);
	CHECK(!db_set_tag_list(db, (const int64_t[]){ 2, 99 }, 2, &error) && says(&error, "FOREIGN KEY") && query(db, "SELECT COUNT(*) FROM tag_list") == 2);
	CHECK(db_set_match(db, 2, 1, true, &error) && db_set_match(db, 1, 2, true, &error) && db_set_match(db, 1, 1, true, &error));
	CHECK(query(db, "SELECT SUM(a * 10 + b) FROM track_matches") == 12);
	CHECK(db_set_match(db, 2, 1, false, &error) && query(db, "SELECT COUNT(*) FROM track_matches") == 0);

	CHECK(db_history_of(db, TEXT("2024-01-01"), &history, &error) && query(db, "SELECT name='HISTORY 2024-01-01' FROM histories") == 1);
	b = 0;
	CHECK(db_history_of(db, TEXT("2024-01-01"), &b, &error) && b == history && query(db, "SELECT COUNT(*) FROM histories") == 1);
	CHECK(db_add_to_history(db, history, 1, 5, &error) && db_add_to_history(db, history, 2, 6, &error) && !db_add_to_history(db, 99, 2, 6, NULL));
	CHECK(db_remove_from_history(db, history, (const int64_t[]){ 1, 7 }, 2, &error) && query(db, "SELECT SUM(played_at) FROM history_entries") == 6);
	CHECK(db_delete_history(db, history, &error) && query(db, "SELECT COUNT(*) FROM history_entries") == 0);
	CHECK(db_history_of(db, TEXT("x"), &history, &error) && db_delete_histories(db, &error) && query(db, "SELECT COUNT(*) FROM histories") == 0);

	CHECK(db_delete_track(db, 1, &error) && query(db, "SELECT COUNT(*) FROM tracks") == 1 && query(db, "SELECT COUNT(*) FROM cues") == 0 && error.len == 0);

	// An id is never used again: not after the last track went, nor that of one that can come back.
	struct db_track t = some_track(TEXT("/new.mp3"));
	CHECK(db_add_track(db, &t, &b, &error) && b == 3 && db_delete_track(db, 3, &error) && db_delete_track(db, 99, &error));
	CHECK(db_add_track(db, &t, &b, &error) && b == 4 && db_delete_track(db, 4, &error) && db_delete_track(db, 2, &error));
	CHECK(sqlite3_exec(db, "DELETE FROM settings WHERE key='last_track_id'; INSERT INTO trash VALUES(1, 20, '/old', '', '', 0, '', NULL, NULL)", NULL, NULL, NULL) == SQLITE_OK);
	CHECK(db_add_track(db, &t, &b, &error) && b == 21 && query(db, "SELECT COUNT(*) FROM tracks") == 1);

	// The picture goes with its playlist, also in a folder.
	CHECK(sqlite3_exec(db, "INSERT INTO playlists VALUES(50, 0, 'F', 1, 9, NULL), (51, 50, 'P', 0, 0, NULL);"
		"INSERT INTO settings VALUES('playlist_art_51', '/x.png'), ('playlist_art_5', '/y.png')", NULL, NULL, NULL) == SQLITE_OK);
	CHECK(db_delete_playlist(db, 50, &error) && query(db, "SELECT COUNT(*) FROM settings WHERE key GLOB 'playlist_art_*'") == 1);
	CHECK(query(db, "SELECT COUNT(*) FROM playlists WHERE id IN (50, 51)") == 0);
	buf_free(&error);
}

// A database without tables, and one that cannot be written.
static void test_errors(void)
{
	struct buf error = { 0 };
	struct db_track t = some_track(TEXT("/a"));
	struct db_cue c = { 0 };
	sqlite3 *db;
	int64_t id;

	CHECK(sqlite3_open(":memory:", &db) == SQLITE_OK);
	CHECK(!db_add_track(db, &t, &id, &error) && says(&error, "no such table: tracks"));
	CHECK(!db_history_of(db, TEXT("x"), &id, &error) && says(&error, "no such table: histories"));
	CHECK(!db_set_playlist_tracks(db, 1, &id, 1, &error) && says(&error, "no such table") && sqlite3_get_autocommit(db));
	CHECK(!db_replace_cues(db, 1, &c, 1, NULL) && !db_purge_removed(db, 1, &id, NULL) && id == 0);
	CHECK(sqlite3_exec(db, schema, NULL, NULL, NULL) == SQLITE_OK && sqlite3_exec(db, "PRAGMA query_only=ON", NULL, NULL, NULL) == SQLITE_OK);
	CHECK(!db_add_track(db, &t, &id, &error) && says(&error, "readonly") && !db_set_tag_list(db, &id, 1, &error) && says(&error, "readonly"));
	CHECK(sqlite3_get_autocommit(db) && sqlite3_close(db) == SQLITE_OK);
	buf_free(&error);
}

int main(void)
{
	sqlite3 *db;

	if (sqlite3_open(":memory:", &db) != SQLITE_OK || sqlite3_exec(db, schema, NULL, NULL, NULL) != SQLITE_OK) {
		printf("%s\n", sqlite3_errmsg(db));
		return 1;
	}
	test_tracks(db);
	test_cues(db);
	test_values(db);
	test_playlists(db);
	test_tags(db);
	// It does not close while there is a statement that was not freed.
	CHECK(sqlite3_close(db) == SQLITE_OK);
	test_errors();
	printf("%s (changes to the database)\n", failures ? "failed" : "ok");
	return failures != 0;
}
