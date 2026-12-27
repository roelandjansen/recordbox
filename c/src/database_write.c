#include "database_write.h"

#include <string.h>

#include <sqlite3.h>

//
// Statements. A value is bound without a copy: it is there until the statement is finished.
//

static bool ok(sqlite3 *db, bool done, struct buf *error)
{
	if (!done && error) {
		const char *text = sqlite3_errmsg(db);

		buf_add(error, text, strlen(text));
	}
	return done;
}

static sqlite3_stmt *prepare(sqlite3 *db, const char *sql)
{
	sqlite3_stmt *s = NULL;

	return sqlite3_prepare_v2(db, sql, -1, &s, NULL) == SQLITE_OK ? s : NULL;
}

static bool bind_number(sqlite3_stmt *s, int at, int64_t v)
{
	return sqlite3_bind_int64(s, at, v) == SQLITE_OK;
}

// NaN becomes NULL.
static bool bind_double(sqlite3_stmt *s, int at, double v)
{
	return sqlite3_bind_double(s, at, v) == SQLITE_OK;
}

static bool bind_text(sqlite3_stmt *s, int at, struct text t)
{
	return sqlite3_bind_text64(s, at, t.s ? t.s : "", t.len, SQLITE_STATIC, SQLITE_UTF8) == SQLITE_OK;
}

static bool bind_text_or_null(sqlite3_stmt *s, int at, struct text t)
{
	return t.s ? bind_text(s, at, t) : sqlite3_bind_null(s, at) == SQLITE_OK;
}

static bool bind_bytes(sqlite3_stmt *s, int at, struct text t)
{
	return sqlite3_bind_blob64(s, at, t.s ? t.s : "", t.len, SQLITE_STATIC) == SQLITE_OK;
}

// Runs a statement, and frees it.
static bool run(sqlite3 *db, sqlite3_stmt *s, bool bound, struct buf *error)
{
	const bool done = ok(db, s && bound && sqlite3_step(s) == SQLITE_DONE, error);

	sqlite3_finalize(s);
	return done;
}

// Runs a statement with up to three numbers.
static bool run_numbers(sqlite3 *db, const char *sql, const int64_t *numbers, int count, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, sql);
	bool bound = s != NULL;

	for (int i = 0; bound && i < count; i++)
		bound = bind_number(s, i + 1, numbers[i]);
	return run(db, s, bound, error);
}

static bool run_one(sqlite3 *db, const char *sql, int64_t a, struct buf *error)
{
	return run_numbers(db, sql, &a, 1, error);
}

static bool run_two(sqlite3 *db, const char *sql, int64_t a, int64_t b, struct buf *error)
{
	return run_numbers(db, sql, (const int64_t[]){ a, b }, 2, error);
}

static bool run_three(sqlite3 *db, const char *sql, int64_t a, int64_t b, int64_t c, struct buf *error)
{
	return run_numbers(db, sql, (const int64_t[]){ a, b, c }, 3, error);
}

// Runs a statement with a number and a text.
static bool run_text(sqlite3 *db, const char *sql, int64_t id, struct text t, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, sql);

	return run(db, s, s && bind_number(s, 1, id) && bind_text(s, 2, t), error);
}

static bool added(sqlite3 *db, bool done, int64_t *id)
{
	if (done)
		*id = sqlite3_last_insert_rowid(db);
	return done;
}

//
// Transactions
//

// `own` tells whether this began one: not when the caller has.
static bool begin(sqlite3 *db, bool *own, struct buf *error)
{
	*own = sqlite3_get_autocommit(db) != 0;
	return !*own || ok(db, sqlite3_exec(db, "BEGIN", NULL, NULL, NULL) == SQLITE_OK, error);
}

static bool finish(sqlite3 *db, bool own, bool done, struct buf *error)
{
	if (!own)
		return done;
	done = done && ok(db, sqlite3_exec(db, "COMMIT", NULL, NULL, NULL) == SQLITE_OK, error);
	if (!done)
		sqlite3_exec(db, "ROLLBACK", NULL, NULL, NULL);
	return done;
}

// Runs a statement for each of a list of numbers: ?1 is `id`, ?2 the number, and ?3 its place when
// the statement has that. A statement need not have ?1.
static bool run_list(sqlite3 *db, const char *sql, int64_t id, const int64_t *list, size_t count, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, sql);
	bool done = s && bind_number(s, 1, id);
	const bool placed = s && sqlite3_bind_parameter_count(s) >= 3;

	for (size_t i = 0; done && i < count; i++)
		done = bind_number(s, 2, list[i]) && (!placed || bind_number(s, 3, (int64_t)i)) && sqlite3_step(s) == SQLITE_DONE && sqlite3_reset(s) == SQLITE_OK;
	ok(db, done, error);
	sqlite3_finalize(s);
	return done;
}

//
// Tracks
//

// The texts first, in the order of enum db_track_text; then as bind_track() has them.
#define COLUMNS "path, title, artist, album, album_artist, genre, label, remixer, original_artist, composer, lyricist, " \
	"mix_name, comment, grouping, message, release_date, file_type, date_added, date_created, artwork, key_text, " \
	"file_size, raw_samples, duration, sample_rate, bitrate, bit_depth, year, track_no, disc_no, play_count, rating, color, " \
	"autoload_hotcue, analyzed, grid_locked, key_manual, key, bpm, gain_db"
#define VALUES "?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, " \
	"?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39, ?40, ?41"

static bool bind_track(sqlite3_stmt *s, const struct db_track *t)
{
	int at = 2;
	bool bound = true;

	for (size_t i = 0; bound && i < DB_TRACK_TEXTS; i++)
		bound = bind_text(s, at++, t->texts[i]);
	return bound && bind_number(s, at++, t->file_size)
		&& bind_number(s, at++, t->raw_samples)
		&& bind_double(s, at++, t->duration)
		&& bind_number(s, at++, t->sample_rate)
		&& bind_number(s, at++, t->bitrate)
		&& bind_number(s, at++, t->bit_depth)
		&& bind_number(s, at++, t->year)
		&& bind_number(s, at++, t->track_no)
		&& bind_number(s, at++, t->disc_no)
		&& bind_number(s, at++, t->play_count)
		&& bind_number(s, at++, t->rating)
		&& bind_number(s, at++, t->color)
		&& bind_number(s, at++, t->autoload)
		&& bind_number(s, at++, t->analyzed)
		&& bind_number(s, at++, t->grid_locked)
		&& bind_number(s, at++, t->key_manual)
		&& bind_number(s, at++, t->key)
		&& bind_double(s, at++, t->bpm)
		&& bind_double(s, at, t->gain);
}

bool db_add_track(sqlite3 *db, const struct db_track *t, int64_t *id, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, "INSERT INTO tracks(" COLUMNS ") VALUES(" VALUES ")");

	return added(db, run(db, s, s && bind_track(s, t), error), id);
}

bool db_change_track(sqlite3 *db, const struct db_track *t, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, "UPDATE tracks SET (" COLUMNS ") = (" VALUES ") WHERE id = ?1");

	return run(db, s, s && bind_number(s, 1, t->id) && bind_track(s, t), error);
}

bool db_change_track_id(sqlite3 *db, int64_t id, int64_t new_id, struct buf *error)
{
	return run_two(db, "UPDATE tracks SET id = ?2 WHERE id = ?1", id, new_id, error);
}

bool db_delete_track(sqlite3 *db, int64_t id, struct buf *error)
{
	return run_one(db, "DELETE FROM tracks WHERE id = ?1", id, error);
}

//
// Cues
//

static bool bind_cue(sqlite3_stmt *s, int64_t id, const struct db_cue *c)
{
	return bind_number(s, 1, id)
		&& bind_number(s, 2, c->hot)
		&& bind_number(s, 3, c->slot)
		&& bind_double(s, 4, c->start)
		&& bind_double(s, 5, c->end)
		&& bind_number(s, 6, c->color)
		&& bind_text(s, 7, c->comment)
		&& bind_number(s, 8, c->active_loop);
}

static bool add_cue(sqlite3 *db, int64_t track, const struct db_cue *c, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, "INSERT INTO cues(track_id, kind, slot, start, end_, color, comment, active_loop) "
		"VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)");

	return run(db, s, s && bind_cue(s, track, c), error);
}

bool db_save_cue(sqlite3 *db, const struct db_cue *c, int64_t *id, struct buf *error)
{
	sqlite3_stmt *s;

	if (c->id <= 0)
		return added(db, add_cue(db, c->track, c, error), id);
	s = prepare(db, "UPDATE cues SET kind = ?2, slot = ?3, start = ?4, end_ = ?5, color = ?6, comment = ?7, active_loop = ?8 WHERE id = ?1");
	*id = c->id;
	return run(db, s, s && bind_cue(s, c->id, c), error);
}

bool db_delete_cue(sqlite3 *db, int64_t id, struct buf *error)
{
	return run_one(db, "DELETE FROM cues WHERE id = ?1", id, error);
}

bool db_replace_cues(sqlite3 *db, int64_t track, const struct db_cue *cues, size_t count, struct buf *error)
{
	bool own;
	bool done;

	if (!begin(db, &own, error))
		return false;
	done = run_one(db, "DELETE FROM cues WHERE track_id = ?1", track, error);
	for (size_t i = 0; done && i < count; i++)
		done = add_cue(db, track, &cues[i], error);
	return finish(db, own, done, error);
}

//
// What is stored with a track
//

bool db_set_value(sqlite3 *db, enum db_value kind, int64_t track, struct text bytes, struct buf *error)
{
	static const struct {
		const char *set;
		const char *delete;
	} sql[DB_VALUES] = {
		[DB_GRID] = { "INSERT OR REPLACE INTO grids(track_id, json) VALUES(?1, ?2)", "DELETE FROM grids WHERE track_id = ?1" },
		[DB_VOCAL] = { "INSERT OR REPLACE INTO vocals(track_id, data) VALUES(?1, ?2)", "DELETE FROM vocals WHERE track_id = ?1" },
		[DB_XML_EXTRA] = { "INSERT OR REPLACE INTO xml_extra(track_id, json) VALUES(?1, ?2)", "DELETE FROM xml_extra WHERE track_id = ?1" },
	};
	sqlite3_stmt *s;

	if (kind >= DB_VALUES || !sql[kind].set) {
		if (error)
			buf_add(error, "not a value that can be set", 27);
		return false;
	}
	if (!bytes.s)
		return run_one(db, sql[kind].delete, track, error);
	s = prepare(db, sql[kind].set);
	return run(db, s, s && bind_number(s, 1, track) && (kind == DB_VOCAL ? bind_bytes(s, 2, bytes) : bind_text(s, 2, bytes)), error);
}

bool db_set_wave(sqlite3 *db, int64_t track, struct text wave, struct text preview, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, "INSERT OR REPLACE INTO waves(track_id, data, preview) VALUES(?1, ?2, ?3)");

	return run(db, s, s && bind_number(s, 1, track) && bind_bytes(s, 2, wave) && bind_bytes(s, 3, preview), error);
}

bool db_set_peak(sqlite3 *db, int64_t track, double peak, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, "INSERT OR REPLACE INTO peaks(track_id, peak) VALUES(?1, ?2)");

	return run(db, s, s && bind_number(s, 1, track) && bind_double(s, 2, peak), error);
}

bool db_set_file_stamp(sqlite3 *db, int64_t track, int64_t size, int64_t time, struct buf *error)
{
	return run_three(db, "INSERT OR REPLACE INTO media_stamps(track_id, size, mtime) VALUES(?1, ?2, ?3)", track, size, time, error);
}

bool db_delete_vocals(sqlite3 *db, struct buf *error)
{
	return run_numbers(db, "DELETE FROM vocals", NULL, 0, error);
}

bool db_set_setting(sqlite3 *db, struct text key, struct text value, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, "INSERT OR REPLACE INTO settings(key, value) VALUES(?1, ?2)");

	return run(db, s, s && bind_text(s, 1, key) && bind_text(s, 2, value), error);
}

//
// Playlists
//

bool db_add_playlist(sqlite3 *db, int64_t parent, int64_t kind, struct text name, struct text smart, int64_t *id, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, "INSERT INTO playlists(parent, kind, name, smart, seq) "
		"VALUES(?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(seq) + 1, 0) FROM playlists WHERE parent = ?1))");

	return added(db, run(db, s, s && bind_number(s, 1, parent) && bind_number(s, 2, kind) && bind_text(s, 3, name) && bind_text_or_null(s, 4, smart), error), id);
}

bool db_rename_playlist(sqlite3 *db, int64_t id, struct text name, struct buf *error)
{
	return run_text(db, "UPDATE playlists SET name = ?2 WHERE id = ?1", id, name, error);
}

bool db_set_smart(sqlite3 *db, int64_t id, struct text smart, struct buf *error)
{
	return run_text(db, "UPDATE playlists SET smart = ?2 WHERE id = ?1", id, smart, error);
}

bool db_set_playlist_seq(sqlite3 *db, int64_t id, int64_t seq, struct buf *error)
{
	return run_two(db, "UPDATE playlists SET seq = ?2 WHERE id = ?1", id, seq, error);
}

bool db_move_playlist(sqlite3 *db, int64_t id, int64_t parent, int64_t seq, struct buf *error)
{
	bool own;
	bool done;

	if (!begin(db, &own, error))
		return false;
	done = run_two(db, "UPDATE playlists SET seq = seq + 1 WHERE parent = ?1 AND seq >= ?2", parent, seq, error)
		&& run_three(db, "UPDATE playlists SET parent = ?2, seq = ?3 WHERE id = ?1", id, parent, seq, error);
	return finish(db, own, done, error);
}

bool db_delete_playlist(sqlite3 *db, int64_t id, struct buf *error)
{
	// UNION, not UNION ALL: this ends when folders are in each other.
	return run_one(db, "WITH RECURSIVE inside(id) AS (VALUES(?1) UNION SELECT p.id FROM playlists p JOIN inside ON p.parent = inside.id) "
		"DELETE FROM playlists WHERE id IN (SELECT id FROM inside)", id, error);
}

bool db_set_playlist_tracks(sqlite3 *db, int64_t id, const int64_t *tracks, size_t count, struct buf *error)
{
	bool own;
	bool done;

	if (!begin(db, &own, error))
		return false;
	done = run_one(db, "DELETE FROM playlist_tracks WHERE playlist_id = ?1", id, error)
		&& run_list(db, "INSERT INTO playlist_tracks(playlist_id, track_id, seq) VALUES(?1, ?2, ?3)", id, tracks, count, error);
	return finish(db, own, done, error);
}

//
// Tags, the tag list, and tracks that go well together
//

bool db_add_tag(sqlite3 *db, int64_t parent, struct text name, int64_t *id, struct buf *error)
{
	return added(db, run_text(db, "INSERT INTO mytags(parent, name, seq) "
		"VALUES(?1, ?2, (SELECT COALESCE(MAX(seq) + 1, 0) FROM mytags WHERE parent = ?1))", parent, name, error), id);
}

bool db_rename_tag(sqlite3 *db, int64_t id, struct text name, struct buf *error)
{
	return run_text(db, "UPDATE mytags SET name = ?2 WHERE id = ?1", id, name, error);
}

bool db_delete_tag(sqlite3 *db, int64_t id, struct buf *error)
{
	return run_one(db, "DELETE FROM mytags WHERE id = ?1 OR parent = ?1", id, error);
}

bool db_set_track_tag(sqlite3 *db, int64_t track, int64_t tag, bool on, struct buf *error)
{
	return run_two(db, on ? "INSERT OR IGNORE INTO track_tags(track_id, tag_id) VALUES(?1, ?2)" : "DELETE FROM track_tags WHERE track_id = ?1 AND tag_id = ?2",
		track, tag, error);
}

bool db_set_tag_list(sqlite3 *db, const int64_t *tracks, size_t count, struct buf *error)
{
	bool own;
	bool done;

	if (!begin(db, &own, error))
		return false;
	done = run_numbers(db, "DELETE FROM tag_list", NULL, 0, error)
		&& run_list(db, "INSERT OR IGNORE INTO tag_list(track_id, seq) VALUES(?2, ?3)", 0, tracks, count, error);
	return finish(db, own, done, error);
}

bool db_set_match(sqlite3 *db, int64_t a, int64_t b, bool on, struct buf *error)
{
	if (a == b)
		return true;
	return run_two(db, on ? "INSERT OR IGNORE INTO track_matches(a, b) VALUES(?1, ?2)" : "DELETE FROM track_matches WHERE a = ?1 AND b = ?2",
		a < b ? a : b, a < b ? b : a, error);
}

//
// Histories
//

bool db_history_of(sqlite3 *db, struct text date, int64_t *id, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, "SELECT id FROM histories WHERE date = ?1 ORDER BY id LIMIT 1");
	const int step = s && bind_text(s, 1, date) ? sqlite3_step(s) : SQLITE_ERROR;

	if (step == SQLITE_ROW)
		*id = sqlite3_column_int64(s, 0);
	ok(db, step == SQLITE_ROW || step == SQLITE_DONE, error);
	sqlite3_finalize(s);
	if (step != SQLITE_DONE)
		return step == SQLITE_ROW;
	s = prepare(db, "INSERT INTO histories(name, date) VALUES('HISTORY ' || ?1, ?1)");
	return added(db, run(db, s, s && bind_text(s, 1, date), error), id);
}

bool db_add_to_history(sqlite3 *db, int64_t history, int64_t track, int64_t time, struct buf *error)
{
	return run_three(db, "INSERT INTO history_entries(history_id, track_id, played_at) VALUES(?1, ?2, ?3)", history, track, time, error);
}

bool db_remove_from_history(sqlite3 *db, int64_t history, const int64_t *tracks, size_t count, struct buf *error)
{
	bool own;

	if (!begin(db, &own, error))
		return false;
	return finish(db, own, run_list(db, "DELETE FROM history_entries WHERE history_id = ?1 AND track_id = ?2", history, tracks, count, error), error);
}

bool db_delete_history(sqlite3 *db, int64_t id, struct buf *error)
{
	return run_one(db, "DELETE FROM histories WHERE id = ?1", id, error);
}

bool db_delete_histories(sqlite3 *db, struct buf *error)
{
	return run_numbers(db, "DELETE FROM histories", NULL, 0, error);
}

//
// Tracks that were removed
//

bool db_add_removed(sqlite3 *db, int64_t track, const struct db_removed *r, struct text json, struct buf *error)
{
	sqlite3_stmt *s = prepare(db, "INSERT INTO trash(track_id, path, title, artist, removed_at, json, wave, preview) VALUES(?1, ?2, ?3, ?4, ?5, ?6, "
		"(SELECT data FROM waves WHERE track_id = ?1), (SELECT preview FROM waves WHERE track_id = ?1))");

	return run(db, s, s && bind_number(s, 1, track) && bind_text(s, 2, r->path) && bind_text(s, 3, r->title) && bind_text(s, 4, r->artist)
		&& bind_number(s, 5, r->time) && bind_text(s, 6, json), error);
}

bool db_restore_wave(sqlite3 *db, int64_t track, int64_t removed, struct buf *error)
{
	return run_two(db, "INSERT OR REPLACE INTO waves(track_id, data, preview) "
		"SELECT ?1, wave, preview FROM trash WHERE id = ?2 AND wave IS NOT NULL AND preview IS NOT NULL", track, removed, error);
}

bool db_delete_removed(sqlite3 *db, int64_t id, struct buf *error)
{
	return run_one(db, "DELETE FROM trash WHERE id = ?1", id, error);
}

bool db_purge_removed(sqlite3 *db, int64_t before, int64_t *count, struct buf *error)
{
	const bool done = before == INT64_MAX ? run_numbers(db, "DELETE FROM trash", NULL, 0, error)
		: run_one(db, "DELETE FROM trash WHERE removed_at < ?1", before, error);

	*count = done ? sqlite3_changes(db) : 0;
	return done;
}
