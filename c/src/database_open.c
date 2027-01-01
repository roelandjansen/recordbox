// For localtime_r().
#define _POSIX_C_SOURCE 200809L

#include "database_open.h"

#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

#include <sqlite3.h>

#include "database_file.h"
#include "database_write.h"

#define OF_TRACK "REFERENCES tracks(id) ON DELETE CASCADE"
#define ONE_FOR_TRACK "track_id INTEGER PRIMARY KEY " OF_TRACK

static const char *const tables[] = {
	"CREATE TABLE IF NOT EXISTS tracks("
		"id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, title TEXT DEFAULT '', artist TEXT DEFAULT '', "
		"album TEXT DEFAULT '', album_artist TEXT DEFAULT '', genre TEXT DEFAULT '', label TEXT DEFAULT '', "
		"remixer TEXT DEFAULT '', original_artist TEXT DEFAULT '', composer TEXT DEFAULT '', lyricist TEXT DEFAULT '', "
		"mix_name TEXT DEFAULT '', comment TEXT DEFAULT '', grouping TEXT DEFAULT '', message TEXT DEFAULT '', "
		"year INTEGER DEFAULT 0, track_no INTEGER DEFAULT 0, disc_no INTEGER DEFAULT 0, release_date TEXT DEFAULT '', "
		"duration REAL DEFAULT 0, sample_rate INTEGER DEFAULT 0, bitrate INTEGER DEFAULT 0, bit_depth INTEGER DEFAULT 0, "
		"file_size INTEGER DEFAULT 0, file_type TEXT DEFAULT '', bpm REAL DEFAULT 0, key INTEGER DEFAULT -1, "
		"rating INTEGER DEFAULT 0, color INTEGER DEFAULT 0, date_added TEXT DEFAULT '', date_created TEXT DEFAULT '', "
		"play_count INTEGER DEFAULT 0, analyzed INTEGER DEFAULT 0, grid_locked INTEGER DEFAULT 0, "
		"autoload_hotcue INTEGER DEFAULT 1, gain_db REAL DEFAULT 0, artwork TEXT DEFAULT '')",
	"CREATE TABLE IF NOT EXISTS cues("
		"id INTEGER PRIMARY KEY, track_id INTEGER NOT NULL " OF_TRACK ", "
		"kind INTEGER NOT NULL, slot INTEGER NOT NULL, start REAL NOT NULL, end_ REAL, "
		"color INTEGER DEFAULT 0, comment TEXT DEFAULT '', active_loop INTEGER DEFAULT 0)",
	"CREATE INDEX IF NOT EXISTS cues_track ON cues(track_id)",
	"CREATE TABLE IF NOT EXISTS grids(" ONE_FOR_TRACK ", json TEXT NOT NULL)",
	"CREATE TABLE IF NOT EXISTS waves(" ONE_FOR_TRACK ", data BLOB NOT NULL, preview BLOB NOT NULL)",
	"CREATE TABLE IF NOT EXISTS playlists(id INTEGER PRIMARY KEY, parent INTEGER NOT NULL, name TEXT NOT NULL, "
		"kind INTEGER NOT NULL, seq INTEGER NOT NULL, smart TEXT)",
	"CREATE TABLE IF NOT EXISTS playlist_tracks(playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE, "
		"track_id INTEGER NOT NULL " OF_TRACK ", seq INTEGER NOT NULL)",
	"CREATE INDEX IF NOT EXISTS pt_pl ON playlist_tracks(playlist_id, seq)",
	"CREATE TABLE IF NOT EXISTS mytags(id INTEGER PRIMARY KEY, parent INTEGER NOT NULL, name TEXT NOT NULL, seq INTEGER NOT NULL)",
	"CREATE TABLE IF NOT EXISTS track_tags(track_id INTEGER NOT NULL " OF_TRACK ", "
		"tag_id INTEGER NOT NULL REFERENCES mytags(id) ON DELETE CASCADE, PRIMARY KEY(track_id, tag_id))",
	"CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL)",
	"CREATE TABLE IF NOT EXISTS peaks(" ONE_FOR_TRACK ", peak REAL NOT NULL)",
	"CREATE TABLE IF NOT EXISTS media_stamps(" ONE_FOR_TRACK ", size INTEGER NOT NULL, mtime INTEGER NOT NULL)",
	"CREATE TABLE IF NOT EXISTS vocals(" ONE_FOR_TRACK ", data BLOB NOT NULL)",
	"CREATE TABLE IF NOT EXISTS xml_extra(" ONE_FOR_TRACK ", json TEXT NOT NULL)",
	"CREATE TABLE IF NOT EXISTS trash(id INTEGER PRIMARY KEY, track_id INTEGER NOT NULL, path TEXT NOT NULL, "
		"title TEXT NOT NULL, artist TEXT NOT NULL, removed_at INTEGER NOT NULL, json TEXT NOT NULL, wave BLOB, preview BLOB)",
	"CREATE TABLE IF NOT EXISTS histories(id INTEGER PRIMARY KEY, name TEXT NOT NULL, date TEXT NOT NULL)",
	"CREATE TABLE IF NOT EXISTS history_entries(id INTEGER PRIMARY KEY, history_id INTEGER NOT NULL REFERENCES histories(id) ON DELETE CASCADE, "
		"track_id INTEGER NOT NULL " OF_TRACK ", played_at INTEGER NOT NULL DEFAULT 0)",
	"CREATE INDEX IF NOT EXISTS he_hist ON history_entries(history_id, id)",
	"CREATE TABLE IF NOT EXISTS tag_list(" ONE_FOR_TRACK ", seq INTEGER NOT NULL)",
	"CREATE TABLE IF NOT EXISTS track_matches(a INTEGER NOT NULL " OF_TRACK ", b INTEGER NOT NULL " OF_TRACK ", PRIMARY KEY(a, b))",
};

// Parts of tracks that are censored. (Not for tracks only that are there: they stay for one that comes back.)
static const char *const censor_tables[] = {
	"CREATE TABLE IF NOT EXISTS active_censor(id INTEGER PRIMARY KEY, track_id INTEGER NOT NULL, in_ms REAL NOT NULL, out_ms REAL NOT NULL, "
		"params TEXT NOT NULL DEFAULT '')",
	"CREATE INDEX IF NOT EXISTS active_censor_track ON active_censor(track_id)",
	"CREATE TABLE IF NOT EXISTS active_censor_content(track_id INTEGER PRIMARY KEY, enabled INTEGER NOT NULL DEFAULT 0, effect INTEGER NOT NULL DEFAULT 0)",
};

static const char *const sampler_tables[] = {
	"CREATE TABLE IF NOT EXISTS sampler_lists(id INTEGER PRIMARY KEY, seq INTEGER NOT NULL, name TEXT NOT NULL, "
		"attribute INTEGER NOT NULL, parent_id INTEGER NOT NULL)",
	"CREATE TABLE IF NOT EXISTS sampler_samples(id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, name TEXT NOT NULL, "
		"mode INTEGER NOT NULL DEFAULT 0, bpm100 INTEGER NOT NULL DEFAULT 0, duration REAL NOT NULL DEFAULT 0, "
		"track_id INTEGER NOT NULL DEFAULT 0)",
	"CREATE TABLE IF NOT EXISTS sampler_list_tracks(id INTEGER PRIMARY KEY, sampler_id INTEGER NOT NULL, "
		"content_id INTEGER NOT NULL, track_no INTEGER NOT NULL)",
	"CREATE INDEX IF NOT EXISTS slt_list ON sampler_list_tracks(sampler_id, track_no)",
	"CREATE TABLE IF NOT EXISTS sampler_pack_grids(sample_id INTEGER PRIMARY KEY REFERENCES sampler_samples(id) ON DELETE CASCADE, "
		"bytes INTEGER NOT NULL, modified_ns INTEGER NOT NULL, json TEXT NOT NULL)",
	"CREATE TABLE IF NOT EXISTS sampler_pack_roots(dir TEXT PRIMARY KEY, list_id INTEGER NOT NULL REFERENCES sampler_lists(id) ON DELETE CASCADE)",
};

// Columns that `tracks` did not always have. A new library gets them this way too.
static const struct {
	const char *test;
	const char *add;
} columns[] = {
	{ "SELECT raw_samples FROM tracks LIMIT 0", "ALTER TABLE tracks ADD COLUMN raw_samples INTEGER DEFAULT 0" },
	{ "SELECT key_manual FROM tracks LIMIT 0", "ALTER TABLE tracks ADD COLUMN key_manual INTEGER DEFAULT 0" },
	{ "SELECT key_text FROM tracks LIMIT 0", "ALTER TABLE tracks ADD COLUMN key_text TEXT DEFAULT ''" },
};

#define COUNT(list) (sizeof(list) / sizeof((list)[0]))
#define TAGS_IN_CATEGORY 8

static const struct {
	const char *name;
	const char *tags[TAGS_IN_CATEGORY];
} standard_tags[] = {
	{ "Genre", { "Acid House", "Deep House", "Techno", "Nu Disco", "Electro House", "Bass Music", "Trap" } },
	{ "Components", { "Synth", "Vocal", "Beat", "Sub Bass", "Percussion", "Piano", "Dark", "Upper" } },
	{ "Situation", { "Main Floor", "Second Floor", "Lounge", "Mid Night", "Morning", "Build up", "Peak Time", "Build down" } },
	{ "Untitled Column", { "My Comment" } },
};

static bool ok(sqlite3 *db, bool done, struct buf *error)
{
	if (!done && error) {
		const char *text = sqlite3_errmsg(db);

		buf_add(error, text, strlen(text));
	}
	return done;
}

static bool run(sqlite3 *db, const char *sql, struct buf *error)
{
	return ok(db, sqlite3_exec(db, sql, NULL, NULL, NULL) == SQLITE_OK, error);
}

// The number that a query gives.
static bool number(sqlite3 *db, const char *sql, int64_t *n, struct buf *error)
{
	sqlite3_stmt *s = NULL;
	const bool found = sqlite3_prepare_v2(db, sql, -1, &s, NULL) == SQLITE_OK && sqlite3_step(s) == SQLITE_ROW;

	if (found)
		*n = sqlite3_column_int64(s, 0);
	ok(db, found, error);
	sqlite3_finalize(s);
	return found;
}

static struct text text_of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

// Beside the library itself, with its version and the time.
static bool copy_library(sqlite3 *db, struct text path, int64_t version, struct buf *error)
{
	const time_t now = time(NULL);
	struct tm t = { 0 };
	char name[80];
	struct buf copy = { 0 };
	size_t dir = path.len;
	bool done;

	while (dir > 0 && path.s[dir - 1] != '/')
		dir--;
	localtime_r(&now, &t);
	snprintf(name, sizeof(name), "library.v%lld-%04d%02d%02d-%02d%02d%02d.bak.db", (long long)version,
		t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec);
	buf_add(&copy, path.s, dir);
	buf_add(&copy, name, strlen(name));
	if (copy.failed && error)
		buf_add(error, "out of memory", 13);
	done = !copy.failed && db_copy(db, (struct text){ (const char *)copy.data, copy.len }, error);
	buf_free(&copy);
	return done;
}

static bool add_standard_tags(sqlite3 *db, struct buf *error)
{
	int64_t count;
	int64_t category;
	int64_t id;

	if (!number(db, "SELECT COUNT(*) FROM mytags", &count, error))
		return false;
	if (count > 0)
		return true;
	for (size_t i = 0; i < COUNT(standard_tags); i++) {
		if (!db_add_tag(db, 0, text_of(standard_tags[i].name), &category, error))
			return false;
		for (size_t j = 0; j < TAGS_IN_CATEGORY && standard_tags[i].tags[j]; j++) {
			if (!db_add_tag(db, category, text_of(standard_tags[i].tags[j]), &id, error))
				return false;
		}
	}
	return true;
}

static bool has(sqlite3 *db, const char *sql)
{
	sqlite3_stmt *s = NULL;
	const bool found = sqlite3_prepare_v2(db, sql, -1, &s, NULL) == SQLITE_OK;

	sqlite3_finalize(s);
	return found;
}

static bool run_all(sqlite3 *db, const char *const *list, size_t count, struct buf *error)
{
	for (size_t i = 0; i < count; i++) {
		if (!run(db, list[i], error))
			return false;
	}
	return true;
}

bool db_make_sampler(sqlite3 *db, struct buf *error)
{
	return run_all(db, sampler_tables, COUNT(sampler_tables), error);
}

static bool upgrade(sqlite3 *db, struct buf *error)
{
	char version[40];

	if (!run_all(db, tables, COUNT(tables), error) || !db_make_sampler(db, error) || !run_all(db, censor_tables, COUNT(censor_tables), error))
		return false;
	for (size_t i = 0; i < COUNT(columns); i++) {
		if (!has(db, columns[i].test) && !run(db, columns[i].add, error))
			return false;
	}
	snprintf(version, sizeof(version), "PRAGMA user_version = %d", DB_VERSION);
	return run(db, version, error) && add_standard_tags(db, error);
}

bool db_make_ready(sqlite3 *db, struct text path, struct buf *error)
{
	int64_t version;
	int64_t used;

	if (!number(db, "PRAGMA user_version", &version, error) || !number(db, "SELECT COUNT(*) FROM sqlite_master WHERE name = 'tracks'", &used, error))
		return false;
	if (version > DB_VERSION) {
		char text[200];

		snprintf(text, sizeof(text), "This library was written by a newer version of recordbox (schema %lld); update recordbox to open it. It was not changed.",
			(long long)version);
		if (error)
			buf_add(error, text, strlen(text));
		return false;
	}
	if (version < DB_VERSION && used > 0 && !copy_library(db, path, version, error))
		return false;
	// These cannot be in a transaction.
	if (!run(db, "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON", error) || !run(db, "BEGIN IMMEDIATE", error))
		return false;
	if (upgrade(db, error) && run(db, "COMMIT", error))
		return true;
	sqlite3_exec(db, "ROLLBACK", NULL, NULL, NULL);
	return false;
}
