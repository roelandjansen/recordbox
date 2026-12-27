// Reads a small library, with rows as they should be and rows as they should not. That the app's
// library is read as before is checked by the app's own test (app/src/db/old_reads.rs).

#include <math.h>
#include <stdio.h>
#include <string.h>

#include <sqlite3.h>

#include "../src/database.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static bool same(struct text t, const char *s)
{
	return t.len == strlen(s) && (t.len == 0 || memcmp(t.s, s, t.len) == 0);
}

static const char schema[] =
	"CREATE TABLE tracks(id INTEGER PRIMARY KEY, path TEXT, title TEXT, artist TEXT, album TEXT, album_artist TEXT, genre TEXT, label TEXT,"
	" remixer TEXT, original_artist TEXT, composer TEXT, lyricist TEXT, mix_name TEXT, comment TEXT, grouping TEXT, message TEXT,"
	" year INTEGER, track_no INTEGER, disc_no INTEGER, release_date TEXT, duration REAL, sample_rate INTEGER, bitrate INTEGER, bit_depth INTEGER,"
	" file_size INTEGER, file_type TEXT, bpm REAL, key INTEGER, rating INTEGER, color INTEGER, date_added TEXT, date_created TEXT, play_count INTEGER,"
	" analyzed INTEGER, grid_locked INTEGER, autoload_hotcue INTEGER, gain_db REAL, artwork TEXT, raw_samples INTEGER, key_manual INTEGER, key_text TEXT);"
	"CREATE TABLE cues(id INTEGER PRIMARY KEY, track_id INTEGER, kind INTEGER, slot INTEGER, start REAL, end_ REAL, color INTEGER, comment TEXT, active_loop INTEGER);"
	"CREATE TABLE grids(track_id INTEGER PRIMARY KEY, json TEXT);"
	"CREATE TABLE waves(track_id INTEGER PRIMARY KEY, data BLOB, preview BLOB);"
	"CREATE TABLE playlists(id INTEGER PRIMARY KEY, parent INTEGER, name TEXT, kind INTEGER, seq INTEGER, smart TEXT);"
	"CREATE TABLE playlist_tracks(playlist_id INTEGER, track_id INTEGER, seq INTEGER);"
	"CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT);"
	"CREATE TABLE peaks(track_id INTEGER PRIMARY KEY, peak REAL);"
	"INSERT INTO tracks VALUES(7,'/a.mp3','T\xc3\xaftle','Artist','c','d','e','f','g','h','i','j','k','l','m','n',2024,3,1,'2024-05-31',200.5,44100,320,16,"
	" 8000000000,'mp3',127.5,-1,5,8,'2024-06-01','2024-06-02',12,1,1,0,-2.5,'/art.jpg',9000000000,1,'8A');"
	"INSERT INTO tracks(id,path,year,sample_rate,rating) VALUES(8,'/b''.mp3',99999999999,-1,300);"
	"INSERT INTO cues VALUES(1,7,1,2,10.5,20.25,33,'Drop',1),(2,7,0,-1,1,NULL,0,NULL,0),(3,8,1,0,5,NULL,1,'',0);"
	"INSERT INTO grids VALUES(7,'{}'),(8,'');"
	"INSERT INTO waves VALUES(7,x'020001',x'00ff'),(8,x'',x'');"
	"INSERT INTO playlists VALUES(1,0,'Folder',1,1,NULL),(2,1,'Set',0,0,NULL),(3,0,'Smart',2,0,'{\"x\":1}');"
	"INSERT INTO playlist_tracks VALUES(2,8,1),(2,7,0),(2,8,2);"
	"INSERT INTO settings VALUES('a','one'),('b',''),('c',NULL);"
	"INSERT INTO peaks VALUES(7,0.5);";

static void test_tracks(sqlite3 *db)
{
	static const char *const texts[DB_TRACK_TEXTS] = {
		"/a.mp3", "T\xc3\xaftle", "Artist", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "2024-05-31", "mp3", "2024-06-01", "2024-06-02", "/art.jpg", "8A",
	};
	sqlite3_stmt *rows = db_tracks(db);
	struct db_track t;
	int64_t id = 0;

	CHECK(db_next_track(rows, &t) == DB_ROW);
	for (size_t i = 0; i < DB_TRACK_TEXTS; i++)
		CHECK(same(t.texts[i], texts[i]));
	CHECK(t.id == 7 && t.file_size == 8000000000 && t.raw_samples == 9000000000);
	CHECK(t.duration == 200.5 && t.sample_rate == 44100 && t.bitrate == 320 && t.bit_depth == 16);
	CHECK(t.year == 2024 && t.track_no == 3 && t.disc_no == 1 && t.play_count == 12 && t.rating == 5 && t.color == 8 && !t.autoload);
	CHECK(t.analyzed == 1 && t.grid_locked && t.key_manual && t.key == -1 && t.bpm == 127.5 && t.gain == -2.5);
	// Numbers that do not fit, and nothing where something should be.
	CHECK(db_next_track(rows, &t) == DB_ROW);
	CHECK(t.id == 8 && same(t.texts[DB_PATH], "/b'.mp3") && same(t.texts[DB_TITLE], "") && t.year == 0 && t.sample_rate == 0 && t.rating == 0);
	CHECK(t.key == -1 && isnan(t.gain) && t.bpm == 0);
	CHECK(db_next_track(rows, &t) == DB_END);
	db_end(rows);

	rows = db_track(db, 8);
	CHECK(db_next_track(rows, &t) == DB_ROW && t.id == 8);
	db_end(rows);
	rows = db_track(db, 9);
	CHECK(db_next_track(rows, &t) == DB_END);
	db_end(rows);
	CHECK(db_track_id(db, TEXT("/b'.mp3"), &id) && id == 8);
	CHECK(!db_track_id(db, TEXT("/b"), &id) && !db_track_id(db, (struct text){ 0 }, &id));
}

static void test_cues(sqlite3 *db)
{
	sqlite3_stmt *rows = db_cues(db, 7);
	struct db_cue c;
	int64_t n[3];

	CHECK(db_next_cue(rows, &c) == DB_ROW && c.id == 2 && !c.hot && c.slot == -1 && isnan(c.end) && same(c.comment, ""));
	CHECK(db_next_cue(rows, &c) == DB_ROW && c.id == 1 && c.track == 7 && c.hot && c.slot == 2 && c.start == 10.5 && c.end == 20.25);
	CHECK(c.color == 33 && c.active_loop && same(c.comment, "Drop"));
	CHECK(db_next_cue(rows, &c) == DB_END);
	db_end(rows);
	rows = db_hot_cues(db);
	CHECK(db_next_cue(rows, &c) == DB_ROW && c.id == 1);
	CHECK(db_next_cue(rows, &c) == DB_ROW && c.id == 3);
	CHECK(db_next_cue(rows, &c) == DB_END);
	db_end(rows);
	rows = db_numbers(db, DB_CUE_COUNTS, 0);
	CHECK(db_next_numbers(rows, n, 3) == DB_ROW && n[0] == 7 && n[1] == 1 && n[2] == 1);
	db_end(rows);
}

static void test_playlists(sqlite3 *db)
{
	sqlite3_stmt *rows = db_playlists(db);
	struct db_playlist p;
	int64_t n[2];

	CHECK(db_next_playlist(rows, &p) == DB_ROW && p.id == 3 && p.kind == 2 && same(p.name, "Smart") && same(p.smart, "{\"x\":1}"));
	CHECK(db_next_playlist(rows, &p) == DB_ROW && p.id == 1 && p.kind == 1 && p.seq == 1 && same(p.smart, ""));
	CHECK(db_next_playlist(rows, &p) == DB_ROW && p.id == 2 && p.parent == 1);
	CHECK(db_next_playlist(rows, &p) == DB_END);
	db_end(rows);
	rows = db_numbers(db, DB_PLAYLIST_TRACKS, 2);
	CHECK(db_next_numbers(rows, n, 1) == DB_ROW && n[0] == 7);
	CHECK(db_next_numbers(rows, n, 1) == DB_ROW && n[0] == 8);
	CHECK(db_next_numbers(rows, n, 1) == DB_ROW && db_next_numbers(rows, n, 1) == DB_END);
	db_end(rows);
	rows = db_numbers(db, DB_PLAYLISTS_WITH, 8);
	CHECK(db_next_numbers(rows, n, 1) == DB_ROW && n[0] == 2 && db_next_numbers(rows, n, 1) == DB_END);
	db_end(rows);
	rows = db_numbers(db, DB_PLAYLIST_COUNTS, 0);
	CHECK(db_next_numbers(rows, n, 2) == DB_ROW && n[0] == 2 && n[1] == 3);
	db_end(rows);
}

static void test_values(sqlite3 *db)
{
	struct buf b = { 0 };
	struct text bytes;
	sqlite3_stmt *rows;
	int64_t id;
	double peak = 0;

	CHECK(db_setting(db, TEXT("a"), &b) && b.len == 3 && memcmp(b.data, "one", 3) == 0);
	b.len = 0;
	CHECK(db_setting(db, TEXT("b"), &b) && b.len == 0);
	CHECK(!db_setting(db, TEXT("c"), &b) && !db_setting(db, TEXT("d"), &b));
	CHECK(db_value(db, DB_WAVE, 7, &b) && b.len == 3 && b.data[2] == 1);
	b.len = 0;
	CHECK(db_value(db, DB_WAVE, 8, &b) && b.len == 0 && !db_value(db, DB_WAVE, 9, &b));
	CHECK(db_value(db, DB_GRID, 7, &b) && b.len == 2);
	buf_free(&b);
	CHECK(db_has_wave(db, 8) && !db_has_wave(db, 9));
	CHECK(db_peak(db, 7, &peak) && peak == 0.5 && !db_peak(db, 8, &peak));
	rows = db_previews(db);
	CHECK(db_next_preview(rows, &id, &bytes) == DB_ROW && id == 7 && bytes.len == 2 && (uint8_t)bytes.s[1] == 0xff);
	CHECK(db_next_preview(rows, &id, &bytes) == DB_ROW && id == 8 && bytes.len == 0);
	db_end(rows);
}

// Tables that are not there.
static void test_errors(sqlite3 *db)
{
	struct db_tag t;
	struct db_history h;
	struct db_removed r;
	struct buf b = { 0 };
	int64_t n[3];

	CHECK(!db_tags(db) && !db_histories(db) && !db_removed(db) && !db_numbers(db, DB_TAG_LIST, 0) && !db_numbers(db, DB_NUMBER_LISTS, 0));
	CHECK(db_next_tag(NULL, &t) == DB_ERROR && db_next_history(NULL, &h) == DB_ERROR && db_next_removed(NULL, &r) == DB_ERROR);
	CHECK(db_next_numbers(NULL, n, 3) == DB_ERROR && !db_value(db, DB_VOCAL, 1, &b));
	db_end(NULL);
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
	test_playlists(db);
	test_values(db);
	test_errors(db);
	// It does not close while there is a list that was not freed.
	CHECK(sqlite3_close(db) == SQLITE_OK);
	printf("%s (database)\n", failures ? "failed" : "ok");
	return failures != 0;
}
