#include "database_write.h"

#include <sqlite3.h>

#include "database_statement.h"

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
		bound = sql_bind_text(s, at++, t->texts[i]);
	return bound && sql_bind_number(s, at++, t->file_size)
		&& sql_bind_number(s, at++, t->raw_samples)
		&& sql_bind_double(s, at++, t->duration)
		&& sql_bind_number(s, at++, t->sample_rate)
		&& sql_bind_number(s, at++, t->bitrate)
		&& sql_bind_number(s, at++, t->bit_depth)
		&& sql_bind_number(s, at++, t->year)
		&& sql_bind_number(s, at++, t->track_no)
		&& sql_bind_number(s, at++, t->disc_no)
		&& sql_bind_number(s, at++, t->play_count)
		&& sql_bind_number(s, at++, t->rating)
		&& sql_bind_number(s, at++, t->color)
		&& sql_bind_number(s, at++, t->autoload)
		&& sql_bind_number(s, at++, t->analyzed)
		&& sql_bind_number(s, at++, t->grid_locked)
		&& sql_bind_number(s, at++, t->key_manual)
		&& sql_bind_number(s, at++, t->key)
		&& sql_bind_double(s, at++, t->bpm)
		&& sql_bind_double(s, at, t->gain);
}

// The id of a removed track is not given to another: what is stored by id elsewhere, such as the phrases that a track
// was given, is not for a new one. That also lets a track come back with its own id.
#define LAST_ID "SELECT COALESCE(MAX(id), 0) AS n FROM tracks UNION ALL SELECT COALESCE(MAX(track_id), 0) FROM trash " \
	"UNION ALL SELECT COALESCE(MAX(CAST(value AS INTEGER)), 0) FROM settings WHERE key = 'last_track_id'"

bool db_add_track(sqlite3 *db, const struct db_track *t, int64_t *id, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "INSERT INTO tracks(id, " COLUMNS ") VALUES((SELECT MAX(n) + 1 FROM (" LAST_ID ")), " VALUES ")");

	return sql_added(db, sql_run(db, s, s && bind_track(s, t), error), id);
}

bool db_change_track(sqlite3 *db, const struct db_track *t, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "UPDATE tracks SET (" COLUMNS ") = (" VALUES ") WHERE id = ?1");

	return sql_run(db, s, s && sql_bind_number(s, 1, t->id) && bind_track(s, t), error);
}

bool db_change_track_id(sqlite3 *db, int64_t id, int64_t new_id, struct buf *error)
{
	return sql_run_two(db, "UPDATE tracks SET id = ?2 WHERE id = ?1", id, new_id, error);
}

bool db_delete_track(sqlite3 *db, int64_t id, struct buf *error)
{
	bool own;

	return sql_begin(db, &own, error) && sql_finish(db, own,
		sql_run_one(db, "INSERT OR REPLACE INTO settings(key, value) SELECT 'last_track_id', (SELECT MAX(n) FROM (" LAST_ID ")) FROM tracks WHERE id = ?1", id, error)
			&& sql_run_one(db, "DELETE FROM tracks WHERE id = ?1", id, error), error);
}

//
// Cues
//

static bool bind_cue(sqlite3_stmt *s, int64_t id, const struct db_cue *c)
{
	return sql_bind_number(s, 1, id)
		&& sql_bind_number(s, 2, c->hot)
		&& sql_bind_number(s, 3, c->slot)
		&& sql_bind_double(s, 4, c->start)
		&& sql_bind_double(s, 5, c->end)
		&& sql_bind_number(s, 6, c->color)
		&& sql_bind_text(s, 7, c->comment)
		&& sql_bind_number(s, 8, c->active_loop);
}

static bool add_cue(sqlite3 *db, int64_t track, const struct db_cue *c, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "INSERT INTO cues(track_id, kind, slot, start, end_, color, comment, active_loop) "
		"VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)");

	return sql_run(db, s, s && bind_cue(s, track, c), error);
}

bool db_save_cue(sqlite3 *db, const struct db_cue *c, int64_t *id, struct buf *error)
{
	sqlite3_stmt *s;

	if (c->id <= 0)
		return sql_added(db, add_cue(db, c->track, c, error), id);
	s = sql_prepare(db, "UPDATE cues SET kind = ?2, slot = ?3, start = ?4, end_ = ?5, color = ?6, comment = ?7, active_loop = ?8 WHERE id = ?1");
	*id = c->id;
	return sql_run(db, s, s && bind_cue(s, c->id, c), error);
}

bool db_delete_cue(sqlite3 *db, int64_t id, struct buf *error)
{
	return sql_run_one(db, "DELETE FROM cues WHERE id = ?1", id, error);
}

bool db_replace_cues(sqlite3 *db, int64_t track, const struct db_cue *cues, size_t count, struct buf *error)
{
	bool own;
	bool done;

	if (!sql_begin(db, &own, error))
		return false;
	done = sql_run_one(db, "DELETE FROM cues WHERE track_id = ?1", track, error);
	for (size_t i = 0; done && i < count; i++)
		done = add_cue(db, track, &cues[i], error);
	return sql_finish(db, own, done, error);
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
		return sql_run_one(db, sql[kind].delete, track, error);
	s = sql_prepare(db, sql[kind].set);
	return sql_run(db, s, s && sql_bind_number(s, 1, track) && (kind == DB_VOCAL ? sql_bind_bytes(s, 2, bytes) : sql_bind_text(s, 2, bytes)), error);
}

bool db_set_wave(sqlite3 *db, int64_t track, struct text wave, struct text preview, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "INSERT OR REPLACE INTO waves(track_id, data, preview) VALUES(?1, ?2, ?3)");

	return sql_run(db, s, s && sql_bind_number(s, 1, track) && sql_bind_bytes(s, 2, wave) && sql_bind_bytes(s, 3, preview), error);
}

bool db_set_peak(sqlite3 *db, int64_t track, double peak, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "INSERT OR REPLACE INTO peaks(track_id, peak) VALUES(?1, ?2)");

	return sql_run(db, s, s && sql_bind_number(s, 1, track) && sql_bind_double(s, 2, peak), error);
}

bool db_set_file_stamp(sqlite3 *db, int64_t track, int64_t size, int64_t time, struct buf *error)
{
	return sql_run_three(db, "INSERT OR REPLACE INTO media_stamps(track_id, size, mtime) VALUES(?1, ?2, ?3)", track, size, time, error);
}

bool db_delete_vocals(sqlite3 *db, struct buf *error)
{
	return sql_run_numbers(db, "DELETE FROM vocals", NULL, 0, error);
}

bool db_set_setting(sqlite3 *db, struct text key, struct text value, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "INSERT OR REPLACE INTO settings(key, value) VALUES(?1, ?2)");

	return sql_run(db, s, s && sql_bind_text(s, 1, key) && sql_bind_text(s, 2, value), error);
}

//
// Playlists
//

bool db_add_playlist(sqlite3 *db, int64_t parent, int64_t kind, struct text name, struct text smart, int64_t *id, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "INSERT INTO playlists(parent, kind, name, smart, seq) "
		"VALUES(?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(seq) + 1, 0) FROM playlists WHERE parent = ?1))");

	return sql_added(db, sql_run(db, s, s && sql_bind_number(s, 1, parent) && sql_bind_number(s, 2, kind) && sql_bind_text(s, 3, name) && sql_bind_text_or_null(s, 4, smart), error), id);
}

bool db_rename_playlist(sqlite3 *db, int64_t id, struct text name, struct buf *error)
{
	return sql_run_text(db, "UPDATE playlists SET name = ?2 WHERE id = ?1", id, name, error);
}

bool db_set_smart(sqlite3 *db, int64_t id, struct text smart, struct buf *error)
{
	return sql_run_text(db, "UPDATE playlists SET smart = ?2 WHERE id = ?1", id, smart, error);
}

bool db_set_playlist_seq(sqlite3 *db, int64_t id, int64_t seq, struct buf *error)
{
	return sql_run_two(db, "UPDATE playlists SET seq = ?2 WHERE id = ?1", id, seq, error);
}

bool db_move_playlist(sqlite3 *db, int64_t id, int64_t parent, int64_t seq, struct buf *error)
{
	bool own;
	bool done;

	if (!sql_begin(db, &own, error))
		return false;
	done = sql_run_two(db, "UPDATE playlists SET seq = seq + 1 WHERE parent = ?1 AND seq >= ?2", parent, seq, error)
		&& sql_run_three(db, "UPDATE playlists SET parent = ?2, seq = ?3 WHERE id = ?1", id, parent, seq, error);
	return sql_finish(db, own, done, error);
}

bool db_delete_playlist(sqlite3 *db, int64_t id, struct buf *error)
{
	bool own;

// UNION, not UNION ALL: this ends when folders are in each other.
#define INSIDE "WITH RECURSIVE inside(id) AS (VALUES(?1) UNION SELECT p.id FROM playlists p JOIN inside ON p.parent = inside.id) "
	// Another playlist can get the id, but not the picture.
	return sql_begin(db, &own, error) && sql_finish(db, own,
		sql_run_one(db, INSIDE "DELETE FROM settings WHERE key IN (SELECT 'playlist_art_' || id FROM inside)", id, error)
			&& sql_run_one(db, INSIDE "DELETE FROM playlists WHERE id IN (SELECT id FROM inside)", id, error), error);
}

bool db_set_playlist_tracks(sqlite3 *db, int64_t id, const int64_t *tracks, size_t count, struct buf *error)
{
	bool own;
	bool done;

	if (!sql_begin(db, &own, error))
		return false;
	done = sql_run_one(db, "DELETE FROM playlist_tracks WHERE playlist_id = ?1", id, error)
		&& sql_run_list(db, "INSERT INTO playlist_tracks(playlist_id, track_id, seq) VALUES(?1, ?2, ?3)", id, tracks, count, error);
	return sql_finish(db, own, done, error);
}

//
// Tags, the tag list, and tracks that go well together
//

bool db_add_tag(sqlite3 *db, int64_t parent, struct text name, int64_t *id, struct buf *error)
{
	return sql_added(db, sql_run_text(db, "INSERT INTO mytags(parent, name, seq) "
		"VALUES(?1, ?2, (SELECT COALESCE(MAX(seq) + 1, 0) FROM mytags WHERE parent = ?1))", parent, name, error), id);
}

bool db_rename_tag(sqlite3 *db, int64_t id, struct text name, struct buf *error)
{
	return sql_run_text(db, "UPDATE mytags SET name = ?2 WHERE id = ?1", id, name, error);
}

bool db_delete_tag(sqlite3 *db, int64_t id, struct buf *error)
{
	return sql_run_one(db, "DELETE FROM mytags WHERE id = ?1 OR parent = ?1", id, error);
}

bool db_set_track_tag(sqlite3 *db, int64_t track, int64_t tag, bool on, struct buf *error)
{
	return sql_run_two(db, on ? "INSERT OR IGNORE INTO track_tags(track_id, tag_id) VALUES(?1, ?2)" : "DELETE FROM track_tags WHERE track_id = ?1 AND tag_id = ?2",
		track, tag, error);
}

bool db_set_tag_list(sqlite3 *db, const int64_t *tracks, size_t count, struct buf *error)
{
	bool own;
	bool done;

	if (!sql_begin(db, &own, error))
		return false;
	done = sql_run_numbers(db, "DELETE FROM tag_list", NULL, 0, error)
		&& sql_run_list(db, "INSERT OR IGNORE INTO tag_list(track_id, seq) VALUES(?2, ?3)", 0, tracks, count, error);
	return sql_finish(db, own, done, error);
}

bool db_set_match(sqlite3 *db, int64_t a, int64_t b, bool on, struct buf *error)
{
	if (a == b)
		return true;
	return sql_run_two(db, on ? "INSERT OR IGNORE INTO track_matches(a, b) VALUES(?1, ?2)" : "DELETE FROM track_matches WHERE a = ?1 AND b = ?2",
		a < b ? a : b, a < b ? b : a, error);
}

//
// Histories
//

bool db_history_of(sqlite3 *db, struct text date, int64_t *id, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "SELECT id FROM histories WHERE date = ?1 ORDER BY id LIMIT 1");
	const int step = s && sql_bind_text(s, 1, date) ? sqlite3_step(s) : SQLITE_ERROR;

	if (step == SQLITE_ROW)
		*id = sqlite3_column_int64(s, 0);
	sql_ok(db, step == SQLITE_ROW || step == SQLITE_DONE, error);
	sqlite3_finalize(s);
	if (step != SQLITE_DONE)
		return step == SQLITE_ROW;
	s = sql_prepare(db, "INSERT INTO histories(name, date) VALUES('HISTORY ' || ?1, ?1)");
	return sql_added(db, sql_run(db, s, s && sql_bind_text(s, 1, date), error), id);
}

bool db_add_to_history(sqlite3 *db, int64_t history, int64_t track, int64_t time, struct buf *error)
{
	return sql_run_three(db, "INSERT INTO history_entries(history_id, track_id, played_at) VALUES(?1, ?2, ?3)", history, track, time, error);
}

bool db_remove_from_history(sqlite3 *db, int64_t history, const int64_t *tracks, size_t count, struct buf *error)
{
	bool own;

	if (!sql_begin(db, &own, error))
		return false;
	return sql_finish(db, own, sql_run_list(db, "DELETE FROM history_entries WHERE history_id = ?1 AND track_id = ?2", history, tracks, count, error), error);
}

bool db_delete_history(sqlite3 *db, int64_t id, struct buf *error)
{
	return sql_run_one(db, "DELETE FROM histories WHERE id = ?1", id, error);
}

bool db_delete_histories(sqlite3 *db, struct buf *error)
{
	return sql_run_numbers(db, "DELETE FROM histories", NULL, 0, error);
}

//
// Tracks that were removed
//

bool db_add_removed(sqlite3 *db, int64_t track, const struct db_removed *r, struct text json, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "INSERT INTO trash(track_id, path, title, artist, removed_at, json, wave, preview) VALUES(?1, ?2, ?3, ?4, ?5, ?6, "
		"(SELECT data FROM waves WHERE track_id = ?1), (SELECT preview FROM waves WHERE track_id = ?1))");

	return sql_run(db, s, s && sql_bind_number(s, 1, track) && sql_bind_text(s, 2, r->path) && sql_bind_text(s, 3, r->title) && sql_bind_text(s, 4, r->artist)
		&& sql_bind_number(s, 5, r->time) && sql_bind_text(s, 6, json), error);
}

bool db_restore_wave(sqlite3 *db, int64_t track, int64_t removed, struct buf *error)
{
	return sql_run_two(db, "INSERT OR REPLACE INTO waves(track_id, data, preview) "
		"SELECT ?1, wave, preview FROM trash WHERE id = ?2 AND wave IS NOT NULL AND preview IS NOT NULL", track, removed, error);
}

bool db_delete_removed(sqlite3 *db, int64_t id, struct buf *error)
{
	return sql_run_one(db, "DELETE FROM trash WHERE id = ?1", id, error);
}

bool db_purge_removed(sqlite3 *db, int64_t before, int64_t *count, struct buf *error)
{
	const bool done = before == INT64_MAX ? sql_run_numbers(db, "DELETE FROM trash", NULL, 0, error)
		: sql_run_one(db, "DELETE FROM trash WHERE removed_at < ?1", before, error);

	*count = done ? sqlite3_changes(db) : 0;
	return done;
}
