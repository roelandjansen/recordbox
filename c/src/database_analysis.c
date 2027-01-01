#include "database_analysis.h"

#include <math.h>

#include <sqlite3.h>

#include "database_statement.h"

static bool has_table(sqlite3 *db, struct text name)
{
	sqlite3_stmt *s = sql_start_with_text(db, "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1", name);
	const bool has = sql_next(s) == DB_ROW;

	sqlite3_finalize(s);
	return has;
}

static bool make(sqlite3 *db, const char *sql, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, sql);

	return sql_run(db, s, true, error);
}

//
// Keys
//

sqlite3_stmt *db_keys(sqlite3 *db, struct text network)
{
	if (!has_table(db, TEXT("key_nn")))
		return sql_start(db, "SELECT 1 WHERE 0");
	if (!has_table(db, TEXT("key_nn_pitch")))
		return sql_start_with_text(db, "SELECT track_id, rb_key, nn_key, conf, applied, -1, NULL FROM key_nn WHERE model = ?1", network);
	return sql_start_with_text(db, "SELECT k.track_id, k.rb_key, k.nn_key, k.conf, k.applied, p.pitch_key, p.confidence "
		"FROM key_nn k LEFT JOIN key_nn_pitch p ON p.track_id = k.track_id WHERE k.model = ?1", network);
}

enum db_step db_next_keys(sqlite3_stmt *rows, struct db_keys *k)
{
	const enum db_step step = sql_next(rows);

	if (step == DB_ROW) {
		k->track = sqlite3_column_int64(rows, 0);
		k->standard = sql_get_i32(rows, 1);
		k->enhanced = sql_get_i32(rows, 2);
		k->sure = sqlite3_column_double(rows, 3);
		k->applied = sql_get_bool(rows, 4);
		k->pitch = sql_is_null(rows, 5) ? -1 : sql_get_i32(rows, 5);
		k->pitch_sure = sql_get_double(rows, 6);
	}
	return step;
}

enum db_step db_keys_of(sqlite3 *db, int64_t track, struct db_keys *k, struct buf *network)
{
	sqlite3_stmt *rows;
	enum db_step step;

	if (!has_table(db, TEXT("key_nn")))
		return DB_END;
	rows = sql_start_with(db, has_table(db, TEXT("key_nn_pitch"))
		? "SELECT k.track_id, k.rb_key, k.nn_key, k.conf, k.applied, p.pitch_key, p.confidence, k.model "
			"FROM key_nn k LEFT JOIN key_nn_pitch p ON p.track_id = k.track_id WHERE k.track_id = ?1"
		: "SELECT track_id, rb_key, nn_key, conf, applied, -1, NULL, model FROM key_nn WHERE track_id = ?1", track);
	step = db_next_keys(rows, k);
	if (step == DB_ROW) {
		const struct text t = sql_get_text(rows, 7);

		buf_add(network, t.s, t.len);
	}
	sqlite3_finalize(rows);
	return step;
}

static bool set_keys(sqlite3 *db, const struct db_keys *k, struct text network, struct buf *error)
{
	sqlite3_stmt *s;

	if (!make(db, "CREATE TABLE IF NOT EXISTS key_nn(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, rb_key INTEGER NOT NULL, "
			"nn_key INTEGER NOT NULL, conf REAL NOT NULL, applied INTEGER NOT NULL, model TEXT NOT NULL)", error))
		return false;
	// What a check at 12 pitches found before goes with the old row.
	s = sql_prepare(db, "INSERT OR REPLACE INTO key_nn(track_id, rb_key, nn_key, conf, applied, model) VALUES(?1, ?2, ?3, ?4, ?5, ?6)");
	if (!sql_run(db, s, s && sql_bind_number(s, 1, k->track) && sql_bind_number(s, 2, k->standard) && sql_bind_number(s, 3, k->enhanced)
			&& sql_bind_double(s, 4, k->sure) && sql_bind_number(s, 5, k->applied) && sql_bind_text(s, 6, network), error))
		return false;
	if (isnan(k->pitch_sure))
		return true;
	if (!make(db, "CREATE TABLE IF NOT EXISTS key_nn_pitch(track_id INTEGER PRIMARY KEY REFERENCES key_nn(track_id) ON DELETE CASCADE, "
			"pitch_key INTEGER NOT NULL, confidence REAL NOT NULL)", error))
		return false;
	s = sql_prepare(db, "INSERT INTO key_nn_pitch(track_id, pitch_key, confidence) VALUES(?1, ?2, ?3)");
	return sql_run(db, s, s && sql_bind_number(s, 1, k->track) && sql_bind_number(s, 2, k->pitch) && sql_bind_double(s, 3, k->pitch_sure), error);
}

bool db_set_keys(sqlite3 *db, const struct db_keys *k, struct text network, struct buf *error)
{
	bool own;

	return sql_begin(db, &own, error) && sql_finish(db, own, set_keys(db, k, network, error), error);
}

bool db_delete_keys(sqlite3 *db, int64_t track, struct buf *error)
{
	return sql_run_one(db, "DELETE FROM key_nn WHERE track_id = ?1", track, error);
}

static bool change_keys(sqlite3 *db, struct db_key_change *changes, size_t count, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "UPDATE tracks SET key = ?3 WHERE id = ?1 AND key = ?2 AND key_manual = 0 AND grid_locked = 0 AND key_text = ''");
	bool done = s != NULL;

	for (size_t i = 0; done && i < count; i++) {
		done = sql_bind_number(s, 1, changes[i].track) && sql_bind_number(s, 2, changes[i].from) && sql_bind_number(s, 3, changes[i].to)
			&& sqlite3_step(s) == SQLITE_DONE && sqlite3_reset(s) == SQLITE_OK;
		changes[i].done = done && sqlite3_changes(db) == 1;
	}
	sql_ok(db, done, error);
	sqlite3_finalize(s);
	return done;
}

bool db_change_keys(sqlite3 *db, struct db_key_change *changes, size_t count, struct text prefs, struct buf *error)
{
	bool own;
	bool done;

	if (!sql_begin(db, &own, error))
		return false;
	done = change_keys(db, changes, count, error);
	if (done && prefs.s) {
		sqlite3_stmt *s = sql_prepare(db, "INSERT OR REPLACE INTO settings(key, value) VALUES('prefs', ?1)");

		done = sql_run(db, s, s && sql_bind_text(s, 1, prefs), error);
	}
	return sql_finish(db, own, done, error);
}

//
// Parts that are censored
//

sqlite3_stmt *db_censors(sqlite3 *db, int64_t track)
{
	return sql_start_with(db, "SELECT id, in_ms, out_ms, params FROM active_censor WHERE track_id = ?1 ORDER BY in_ms", track);
}

enum db_step db_next_censor(sqlite3_stmt *rows, struct db_censor *c)
{
	const enum db_step step = sql_next(rows);

	if (step == DB_ROW) {
		c->id = sqlite3_column_int64(rows, 0);
		c->start = sqlite3_column_double(rows, 1);
		c->end = sqlite3_column_double(rows, 2);
		c->beats = sql_get_text(rows, 3);
	}
	return step;
}

static bool run_censor(sqlite3 *db, const char *sql, int64_t id, const struct db_censor *c, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, sql);

	return sql_run(db, s, s && sql_bind_number(s, 1, id) && sql_bind_double(s, 2, c->start) && sql_bind_double(s, 3, c->end) && sql_bind_text(s, 4, c->beats), error);
}

bool db_add_censor(sqlite3 *db, int64_t track, const struct db_censor *c, int64_t *id, struct buf *error)
{
	return sql_added(db, run_censor(db, "INSERT INTO active_censor(track_id, in_ms, out_ms, params) VALUES(?1, ?2, ?3, ?4)", track, c, error), id);
}

bool db_change_censor(sqlite3 *db, const struct db_censor *c, struct buf *error)
{
	return run_censor(db, "UPDATE active_censor SET in_ms = ?2, out_ms = ?3, params = ?4 WHERE id = ?1", c->id, c, error);
}

bool db_delete_censor(sqlite3 *db, int64_t id, struct buf *error)
{
	return sql_run_one(db, "DELETE FROM active_censor WHERE id = ?1", id, error);
}

bool db_set_censor_state(sqlite3 *db, int64_t track, bool on, int64_t effect, struct buf *error)
{
	return sql_run_three(db, "INSERT OR REPLACE INTO active_censor_content(track_id, enabled, effect) VALUES(?1, ?2, ?3)", track, on, effect, error);
}

//
// Gain
//

static bool add_to_gains(sqlite3 *db, const char *sql, double more, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, sql);

	return sql_run(db, s, s && sql_bind_double(s, 1, more), error);
}

bool db_add_to_gains(sqlite3 *db, double db_more, struct buf *error)
{
	bool own;

	return sql_begin(db, &own, error) && sql_finish(db, own,
		add_to_gains(db, "UPDATE tracks SET gain_db = gain_db + ?1 WHERE analyzed = 1 AND gain_db IS NOT NULL", db_more, error)
			&& add_to_gains(db, "UPDATE trash SET json = JSON_SET(json, '$.track.gain_db', JSON_EXTRACT(json, '$.track.gain_db') + ?1) "
				"WHERE JSON_EXTRACT(json, '$.track.analyzed') = 1 AND JSON_EXTRACT(json, '$.track.gain_db') IS NOT NULL", db_more, error), error);
}
