// Removes tracks from a library and puts them back. That it goes as before is checked by the app's own test
// (app/src/db/old_writes.rs).

#define _GNU_SOURCE

#include <math.h>
#include <stdio.h>
#include <string.h>

#include <sqlite3.h>

#include "../src/database.h"
#include "../src/database_analysis.h"
#include "../src/database_open.h"
#include "../src/database_trash.h"
#include "../src/database_write.h"

static int failures;
static struct buf error;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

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

static bool run(sqlite3 *db, const char *sql)
{
	const bool done = sqlite3_exec(db, sql, NULL, NULL, NULL) == SQLITE_OK;

	if (!done)
		printf("%s\n", sqlite3_errmsg(db));
	return done;
}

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


// (Cues get new ids, in the order of db_cues().)
// Everything there is about the tracks, as text.
static void all_of(sqlite3 *db, struct buf *out)
{
	static const char *const tables[] = {
		"tracks", "cues", "grids", "waves", "playlist_tracks", "track_tags", "peaks", "media_stamps", "vocals", "xml_extra", "history_entries",
		"track_matches", "key_nn", "key_nn_pitch",
	};

	out->len = 0;
	for (size_t i = 0; i < sizeof(tables) / sizeof(tables[0]); i++) {
		char sql[80];
		sqlite3_stmt *s = NULL;

		snprintf(sql, sizeof(sql), "SELECT * FROM %s ORDER BY 1, 2, 3", tables[i]);
		if (sqlite3_prepare_v2(db, sql, -1, &s, NULL) != SQLITE_OK) {
			snprintf(sql, sizeof(sql), "SELECT * FROM %s ORDER BY 1, 2", tables[i]);
			CHECK(sqlite3_prepare_v2(db, sql, -1, &s, NULL) == SQLITE_OK);
		}
		buf_add(out, tables[i], strlen(tables[i]));
		while (sqlite3_step(s) == SQLITE_ROW) {
			buf_add(out, "\n", 1);
			for (int c = 0; c < sqlite3_column_count(s); c++) {
				const void *bytes = sqlite3_column_blob(s, c);

				buf_add_u8(out, (uint8_t)('0' + sqlite3_column_type(s, c)));
				buf_add(out, bytes, (size_t)sqlite3_column_bytes(s, c));
				buf_add(out, "|", 1);
			}
		}
		sqlite3_finalize(s);
	}
}

static const char library[] =
	"DELETE FROM mytags;"
	"INSERT INTO tracks(id, path, title, artist, bpm, duration, gain_db, year, file_size, key, rating, sample_rate) VALUES"
	" (1, '/a.mp3', 'A', 'X', 120.1, 200.123456789, -3.3, -7, 5000000000, 3, 4, 4000000000), (2, '/b \"\xc3\xa9\".flac', '  ', '', 0, 0, NULL, 0, 0, -1, 0, 0),"
	" (3, '/c', 'C', '', 0, 0, 0, 0, 0, -1, 0, 0);"
	"INSERT INTO cues(id, track_id, kind, slot, start, end_, color, comment, active_loop) VALUES(1, 2, 0, -1, 0.3, NULL, 0, '', 0), (2, 2, 1, 3, 1.1, 2.2, 5, 'x', 1);"
	"INSERT INTO grids VALUES(2, '{\"anchors\":[{\"time\":0.5,\"bpm\":120.0,\"beat\":1}],\"bar_origin\":1,\"interval_delta_us\":[1,0]}');"
	"INSERT INTO waves VALUES(2, x'000102', x'03');"
	"INSERT INTO vocals VALUES(2, x'0007ff');"
	"INSERT INTO peaks VALUES(2, 0.75);"
	"INSERT INTO media_stamps VALUES(2, 77, -5);"
	"INSERT INTO xml_extra VALUES(2, '{\"attrs\":[[\"a\",\"b\"]],\"nodes\":[]}');"
	"INSERT INTO playlists(id, parent, name, kind, seq) VALUES(1, 0, 'P', 0, 0), (2, 0, 'Q', 0, 1);"
	"INSERT INTO playlist_tracks VALUES(1, 1, 0), (1, 2, 1), (1, 3, 2), (2, 2, 0);"
	"INSERT INTO mytags VALUES(1, 0, 'T', 0), (2, 1, 'U', 0);"
	"INSERT INTO track_tags VALUES(2, 1), (2, 2), (3, 2);"
	"INSERT INTO track_matches VALUES(1, 2), (2, 3), (1, 3);"
	"INSERT INTO histories VALUES(1, 'H', 'd'), (2, 'I', 'e');"
	"INSERT INTO history_entries VALUES(1, 1, 2, 100), (2, 1, 1, 200), (3, 1, 2, 300), (4, 2, 2, 400);";

static sqlite3 *make(void)
{
	sqlite3 *db = NULL;
	struct db_keys k = { .track = 2, .standard = 3, .enhanced = 4, .sure = 0.1, .pitch = 5, .pitch_sure = 0.7, .applied = true };

	CHECK(sqlite3_open(":memory:", &db) == SQLITE_OK && run(db, "PRAGMA foreign_keys=ON"));
	CHECK(db_make_ready(db, TEXT("/nowhere/library.db"), &error) && run(db, library) && db_set_keys(db, &k, TEXT("v1"), &error));
	return db;
}

static void test_everything(void)
{
	sqlite3 *db = make();
	struct buf before = { 0 };
	struct buf after = { 0 };
	int64_t id = 0;
	int64_t n = 0;

	all_of(db, &before);
	CHECK(db_remove_track(db, 2, 1000, &error) && query(db, "SELECT COUNT(*) FROM tracks") == 2);
	CHECK(query(db, "SELECT (SELECT COUNT(*) FROM cues) + (SELECT COUNT(*) FROM peaks) + (SELECT COUNT(*) FROM key_nn) + (SELECT COUNT(*) FROM vocals)") == 0);
	CHECK(query(db, "SELECT track_id = 2 AND removed_at = 1000 AND title = 'b \"\xc3\xa9\"' AND artist = '' AND wave = x'000102' FROM trash") == 1);
	// An older version of this app knows only the long form of a grid here.
	CHECK(query(db, "SELECT json LIKE '%\"listed\":[[0.5,120.0,1],%' AND json NOT LIKE '%interval%' FROM trash") == 1);
	CHECK(db_restore_track(db, 1, &id, &error) && id == 2 && query(db, "SELECT COUNT(*) FROM trash") == 0);
	all_of(db, &after);
	CHECK(before.len == after.len && memcmp(before.data, after.data, before.len) == 0);
	CHECK(sqlite3_get_autocommit(db) && error.len == 0);

	// One that is not there, and what is removed for good.
	CHECK(db_remove_track(db, 99, 0, &error) && query(db, "SELECT COUNT(*) FROM trash") == 0);
	CHECK(!db_restore_track(db, 1, &id, &error) && id == 0 && says("not there"));
	CHECK(db_remove_track(db, 1, 50, &error) && db_remove_track(db, 3, 60, &error) && query(db, "SELECT wave IS NULL FROM trash WHERE track_id = 3") == 1);
	CHECK(db_purge_removed(db, 60, &n, &error) && n == 1 && query(db, "SELECT track_id FROM trash") == 3);
	CHECK(db_purge_removed(db, INT64_MAX, &n, &error) && n == 1 && db_delete_removed(db, 1, &error) && error.len == 0);
	CHECK(sqlite3_close(db) == SQLITE_OK);
	buf_free(&before);
	buf_free(&after);
}

// What it belonged to is gone, or something else has its place.
static void test_changed(void)
{
	sqlite3 *db = make();
	int64_t id = 0;

	CHECK(db_remove_track(db, 2, 1000, &error));
	CHECK(run(db, "DELETE FROM playlists WHERE id = 1; DELETE FROM mytags WHERE id = 1; DELETE FROM histories WHERE id = 2; DELETE FROM tracks WHERE id = 3;"
		"INSERT INTO history_entries VALUES(3, 1, 1, 9); INSERT INTO tracks(id, path) VALUES(2, '/new'); INSERT INTO playlist_tracks VALUES(2, 1, 0)"));
	CHECK(db_restore_track(db, 1, &id, &error) && id > 3 && error.len == 0);
	CHECK(query(db, "SELECT COUNT(*) FROM track_tags") == 1 && query(db, "SELECT COUNT(*) FROM track_matches") == 1);
	CHECK(query(db, "SELECT SUM(played_at) FROM history_entries WHERE track_id > 3") == 400 && query(db, "SELECT COUNT(*) FROM history_entries") == 4);
	CHECK(query(db, "SELECT track_id > 3 FROM playlist_tracks ORDER BY seq") == 1 && query(db, "SELECT COUNT(*) FROM playlist_tracks") == 2);
	CHECK(query(db, "SELECT track_id > 3 FROM key_nn_pitch") == 1);

	// The same file again: nothing happens.
	CHECK(run(db, "INSERT INTO trash(track_id, path, title, artist, removed_at, json) VALUES(9, '/new', '', '', 0, '{\"track\":{\"path\":\"/new\"}}')"));
	CHECK(db_restore_track(db, query(db, "SELECT id FROM trash"), &id, &error) && id == 0 && query(db, "SELECT COUNT(*) FROM trash") == 1);
	CHECK(sqlite3_close(db) == SQLITE_OK);
}

static bool put(sqlite3 *db, struct text json)
{
	sqlite3_stmt *s = NULL;
	const bool done = sqlite3_prepare_v2(db, "INSERT OR REPLACE INTO trash(id, track_id, path, title, artist, removed_at, json) VALUES(5, 20, '/t', '', '', 0, ?1)", -1, &s, NULL) == SQLITE_OK
		&& sqlite3_bind_text(s, 1, json.s, (int)json.len, SQLITE_TRANSIENT) == SQLITE_OK && sqlite3_step(s) == SQLITE_DONE;

	sqlite3_finalize(s);
	return done;
}

static void test_broken(void)
{
	static const char old[] = "{\"track\":{\"id\":20,\"path\":\"/t\",\"gain_db\":null,\"missing\":false},\"cues\":[{\"id\":1,\"track_id\":20,\"kind\":\"Hot\",\"slot\":0,\"start\":1.0,\"end\":null}],"
		"\"grid\":null,\"playlists\":[[1,0]],\"tags\":[2],\"xml_extra\":{\"attrs\":[],\"nodes\":[],\"orig\":[],\"tempo\":[],\"marks\":[],\"grid_fp\":\"null\",\"cues_fp\":\"\",\"xml_id\":\"\",\"raw\":[]},"
		"\"vocal\":null,\"peak\":null,\"stamp\":null}";
	static const char *const bad[] = {
		"", "{}", "broken", "{\"track\":{}}", "{\"track\":{\"path\":\"/t\"},\"grid\":{}}", "{\"track\":{\"path\":\"/t\"},\"cues\":[{\"kind\":\"Hot\"}]}",
		"{\"track\":{\"path\":\"/t\"},\"playlists\":[[1]]}", "{\"track\":{\"path\":\"/t\"},\"vocal\":[256]}",
	};
	sqlite3 *db = make();
	struct buf before = { 0 };
	struct buf after = { 0 };
	int64_t id = 0;

	// As an older version wrote it: there is no row for XML of which nothing was kept.
	CHECK(put(db, TEXT(old)) && db_restore_track(db, 5, &id, &error) && id == 20 && query(db, "SELECT COUNT(*) FROM xml_extra") == 1);
	CHECK(query(db, "SELECT gain_db IS NULL FROM tracks WHERE id = 20") == 1 && query(db, "SELECT track_id FROM playlist_tracks WHERE playlist_id = 1 ORDER BY seq") == 20);
	CHECK(run(db, "DELETE FROM tracks WHERE id = 20"));
	all_of(db, &before);
	for (size_t i = 0; i < sizeof(bad) / sizeof(bad[0]); i++) {
		CHECK(put(db, (struct text){ bad[i], strlen(bad[i]) }) && !db_restore_track(db, 5, &id, &error) && id == 0 && says("can not be read"));
		CHECK(query(db, "SELECT COUNT(*) FROM trash") == 1);
	}
	for (size_t i = 0; i < sizeof(old) - 1; i++) {
		CHECK(put(db, (struct text){ old, i }) && !db_restore_track(db, 5, &id, &error) && id == 0);
		error.len = 0;
	}

	// An error halfway changes nothing, in both directions.
	CHECK(run(db, "CREATE TRIGGER stop BEFORE DELETE ON trash BEGIN SELECT RAISE(ABORT, 'stopped'); END") && put(db, TEXT("{\"track\":{\"path\":\"/t\"}}")));
	CHECK(!db_restore_track(db, 5, &id, &error) && id == 0 && says("stopped"));
	CHECK(run(db, "DROP TRIGGER stop") && db_restore_track(db, 5, &id, &error) && id > 20 && run(db, "DELETE FROM tracks WHERE id > 20") && put(db, TEXT("{1}")));
	CHECK(run(db, "CREATE TRIGGER stop BEFORE DELETE ON tracks BEGIN SELECT RAISE(ABORT, 'stopped'); END"));
	CHECK(!db_remove_track(db, 2, 0, &error) && says("stopped") && query(db, "SELECT COUNT(*) FROM trash") == 1 && sqlite3_get_autocommit(db));
	all_of(db, &after);
	CHECK(before.len == after.len && memcmp(before.data, after.data, before.len) == 0);

	// A grid or XML that can not be read does not keep a track from being removed.
	CHECK(run(db, "DROP TRIGGER stop; UPDATE grids SET json = 'x'; UPDATE xml_extra SET json = '{'") && db_remove_track(db, 2, 0, &error));
	CHECK(db_restore_track(db, query(db, "SELECT MAX(id) FROM trash"), &id, &error) && id == 2);
	CHECK(query(db, "SELECT (SELECT COUNT(*) FROM grids) + (SELECT COUNT(*) FROM xml_extra)") == 0 && query(db, "SELECT COUNT(*) FROM cues") == 2);
	CHECK(sqlite3_close(db) == SQLITE_OK);
	buf_free(&before);
	buf_free(&after);
}

int main(void)
{
	test_everything();
	test_changed();
	test_broken();
	buf_free(&error);
	printf("%s (removed tracks)\n", failures ? "failed" : "ok");
	return failures != 0;
}
