// For lstat() and the parts of a second.
#define _POSIX_C_SOURCE 200809L

#include "database_sampler.h"

#include <stdio.h>
#include <string.h>
#include <sys/stat.h>

#include <sqlite3.h>

#include "database_statement.h"

// Takes the first number of the first row, and frees the list.
static bool one(sqlite3_stmt *rows, bool bound, int64_t *n)
{
	const bool found = rows && bound && sql_next(rows) == DB_ROW;

	if (found)
		*n = sqlite3_column_int64(rows, 0);
	sqlite3_finalize(rows);
	return found;
}

//
// Samples
//

#define SAMPLE "SELECT s.id, s.mode, s.bpm100, s.track_id, s.duration, s.path, s.name, "

sqlite3_stmt *db_samples(sqlite3 *db)
{
	return sql_start(db, SAMPLE "0 FROM sampler_samples s ORDER BY s.name COLLATE NOCASE, s.id");
}

sqlite3_stmt *db_samples_of(sqlite3 *db, int64_t list)
{
	return sql_start_with(db, SAMPLE "m.id FROM sampler_list_tracks m JOIN sampler_samples s ON s.id = m.content_id "
		"WHERE m.sampler_id = ?1 ORDER BY m.track_no, m.id", list);
}

enum db_step db_next_sample(sqlite3_stmt *rows, struct db_sample *s)
{
	const enum db_step step = sql_next(rows);

	if (step == DB_ROW) {
		s->id = sqlite3_column_int64(rows, 0);
		s->mode = sqlite3_column_int64(rows, 1);
		s->bpm = sqlite3_column_int64(rows, 2);
		s->track = sqlite3_column_int64(rows, 3);
		s->duration = sqlite3_column_double(rows, 4);
		s->path = sql_get_text(rows, 5);
		s->name = sql_get_text(rows, 6);
		s->place = sqlite3_column_int64(rows, 7);
	}
	return step;
}

bool db_add_sample(sqlite3 *db, const struct db_sample *sample, int64_t *id, struct buf *error)
{
	sqlite3_stmt *s = sql_start_with_text(db, "SELECT id FROM sampler_samples WHERE path = ?1", sample->path);

	if (one(s, true, id))
		return true;
	s = sql_prepare(db, "INSERT INTO sampler_samples(path, name, mode, bpm100, duration, track_id) VALUES(?1, ?2, ?3, ?4, ?5, ?6)");
	return sql_added(db, sql_run(db, s, s && sql_bind_text(s, 1, sample->path) && sql_bind_text(s, 2, sample->name) && sql_bind_number(s, 3, sample->mode)
		&& sql_bind_number(s, 4, sample->bpm) && sql_bind_double(s, 5, sample->duration) && sql_bind_number(s, 6, sample->track), error), id);
}

bool db_set_sample_length(sqlite3 *db, int64_t id, double duration, int64_t bpm, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "UPDATE sampler_samples SET duration = ?2, bpm100 = CASE WHEN mode = ?4 AND bpm100 = 0 THEN ?3 ELSE bpm100 END WHERE id = ?1");

	return sql_run(db, s, s && sql_bind_number(s, 1, id) && sql_bind_double(s, 2, duration) && sql_bind_number(s, 3, bpm) && sql_bind_number(s, 4, DB_LOOP), error);
}

// Runs a statement for each of a list of numbers, completely or not at all.
static bool change_all(sqlite3 *db, const char *sql, int64_t value, const int64_t *list, size_t count, struct buf *error)
{
	bool own;

	return sql_begin(db, &own, error) && sql_finish(db, own, sql_run_list(db, sql, value, list, count, error), error);
}

bool db_set_sample_modes(sqlite3 *db, const int64_t *samples, size_t count, int64_t mode, struct buf *error)
{
	return change_all(db, "UPDATE sampler_samples SET mode = ?1 WHERE id = ?2", mode, samples, count, error);
}

bool db_set_track_modes(sqlite3 *db, const int64_t *tracks, size_t count, int64_t mode, struct buf *error)
{
	return change_all(db, "UPDATE sampler_samples SET mode = ?1 WHERE track_id = ?2", mode, tracks, count, error);
}

//
// Lists of samples
//

sqlite3_stmt *db_sampler_lists(sqlite3 *db)
{
	return sql_start(db, "SELECT id, parent_id, seq, attribute, name FROM sampler_lists ORDER BY parent_id, seq, id");
}

enum db_step db_next_sampler_list(sqlite3_stmt *rows, struct db_sampler_list *l)
{
	const enum db_step step = sql_next(rows);

	if (step == DB_ROW) {
		l->id = sqlite3_column_int64(rows, 0);
		l->parent = sqlite3_column_int64(rows, 1);
		l->seq = sqlite3_column_int64(rows, 2);
		l->kind = sqlite3_column_int64(rows, 3);
		l->name = sql_get_text(rows, 4);
	}
	return step;
}

bool db_free_list_name(sqlite3 *db, int64_t parent, struct text name, struct buf *out)
{
	const size_t start = out->len;

	for (unsigned n = 0;; n++) {
		sqlite3_stmt *s = sql_prepare(db, "SELECT COUNT(*) FROM sampler_lists WHERE parent_id = ?1 AND name = ?2");
		int64_t used = 0;

		buf_add(out, name.s, name.len);
		if (n) {
			char number[16];

			snprintf(number, sizeof(number), "(%u)", n);
			buf_add(out, number, strlen(number));
		}
		if (out->failed) {
			sqlite3_finalize(s);
			return false;
		}
		if (!one(s, s && sql_bind_number(s, 1, parent) && sql_bind_text(s, 2, (struct text){ (const char *)out->data + start, out->len - start }), &used))
			return false;
		if (!used)
			return true;
		out->len = start;
	}
}

bool db_add_sampler_list(sqlite3 *db, int64_t parent, struct text name, int64_t kind, int64_t *id, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "INSERT INTO sampler_lists(seq, name, attribute, parent_id) "
		"VALUES((SELECT COALESCE(MAX(seq), -1) + 1 FROM sampler_lists WHERE parent_id = ?1), ?2, ?3, ?1)");

	return sql_added(db, sql_run(db, s, s && sql_bind_number(s, 1, parent) && sql_bind_text(s, 2, name) && sql_bind_number(s, 3, kind), error), id);
}

bool db_rename_sampler_list(sqlite3 *db, int64_t id, struct text name, struct buf *error)
{
	return sql_run_text(db, "UPDATE sampler_lists SET name = ?2 WHERE id = ?1", id, name, error);
}

bool db_delete_sampler_list(sqlite3 *db, int64_t id, struct buf *error)
{
	bool own;

// UNION, not UNION ALL: this ends when folders are in each other.
#define INSIDE "WITH RECURSIVE inside(id) AS (VALUES(?1) UNION SELECT l.id FROM sampler_lists l JOIN inside ON l.parent_id = inside.id) "
	return sql_begin(db, &own, error) && sql_finish(db, own,
		sql_run_one(db, INSIDE "DELETE FROM sampler_list_tracks WHERE sampler_id IN (SELECT id FROM inside)", id, error)
			&& sql_run_one(db, INSIDE "DELETE FROM sampler_lists WHERE id IN (SELECT id FROM inside)", id, error), error);
}

bool db_is_in_sampler_list(sqlite3 *db, int64_t list, int64_t sample)
{
	sqlite3_stmt *s = sql_prepare(db, "SELECT 1 FROM sampler_list_tracks WHERE sampler_id = ?1 AND content_id = ?2");
	int64_t n;

	return one(s, s && sql_bind_number(s, 1, list) && sql_bind_number(s, 2, sample), &n);
}

bool db_add_to_sampler_list(sqlite3 *db, int64_t list, const int64_t *samples, size_t count, struct buf *error)
{
	return change_all(db, "INSERT INTO sampler_list_tracks(sampler_id, content_id, track_no) "
		"VALUES(?1, ?2, (SELECT COALESCE(MAX(track_no), 0) + 1 FROM sampler_list_tracks WHERE sampler_id = ?1))", list, samples, count, error);
}

bool db_remove_from_sampler_list(sqlite3 *db, int64_t list, const int64_t *places, size_t count, struct buf *error)
{
	bool own;

	// The others are numbered from 1 again.
	return sql_begin(db, &own, error) && sql_finish(db, own,
		sql_run_list(db, "DELETE FROM sampler_list_tracks WHERE sampler_id = ?1 AND id = ?2", list, places, count, error)
			&& sql_run_one(db, "UPDATE sampler_list_tracks SET track_no = n.place FROM (SELECT id, ROW_NUMBER() OVER (ORDER BY track_no, id) AS place "
				"FROM sampler_list_tracks WHERE sampler_id = ?1) AS n WHERE n.id = sampler_list_tracks.id", list, error), error);
}

//
// Packs
//

struct stamp {
	int64_t size;
	int64_t time;			// ns since 1970
};

static bool stamp_of(struct text path, struct stamp *stamp)
{
	struct buf name = { 0 };
	struct stat file;
	bool is;

	buf_add(&name, path.s, path.len);
	buf_add_u8(&name, 0);
	// Not what a link points to.
	is = !name.failed && lstat((const char *)name.data, &file) == 0 && S_ISREG(file.st_mode);
	if (is) {
		stamp->size = file.st_size;
		stamp->time = (int64_t)file.st_mtim.tv_sec * 1000000000 + file.st_mtim.tv_nsec;
	}
	buf_free(&name);
	return is;
}

bool db_set_pack_grid(sqlite3 *db, int64_t sample, struct text path, struct text json, struct buf *error)
{
	struct stamp stamp;
	sqlite3_stmt *s;

	if (!json.s || !stamp_of(path, &stamp))
		return sql_run_one(db, "DELETE FROM sampler_pack_grids WHERE sample_id = ?1", sample, error);
	s = sql_prepare(db, "INSERT OR REPLACE INTO sampler_pack_grids(sample_id, bytes, modified_ns, json) VALUES(?1, ?2, ?3, ?4)");
	return sql_run(db, s, s && sql_bind_number(s, 1, sample) && sql_bind_number(s, 2, stamp.size) && sql_bind_number(s, 3, stamp.time) && sql_bind_text(s, 4, json), error);
}

bool db_pack_grid(sqlite3 *db, struct text path, struct buf *json, struct buf *error)
{
	sqlite3_stmt *s = sql_start_with_text(db, "SELECT g.bytes, g.modified_ns, g.json FROM sampler_samples s JOIN sampler_pack_grids g ON g.sample_id = s.id WHERE s.path = ?1", path);
	const enum db_step step = sql_next(s);
	struct stamp stamp;
	const bool done = sql_ok(db, step != DB_ERROR, error);

	if (step == DB_ROW && stamp_of(path, &stamp) && stamp.size == sqlite3_column_int64(s, 0) && stamp.time == sqlite3_column_int64(s, 1)) {
		const struct text t = sql_get_text(s, 2);

		buf_add(json, t.s, t.len);
	}
	sqlite3_finalize(s);
	return done && !json->failed;
}

bool db_pack_list(sqlite3 *db, struct text folder, int64_t *list)
{
	return one(sql_start_with_text(db, "SELECT p.list_id FROM sampler_pack_roots p JOIN sampler_lists l ON l.id = p.list_id WHERE p.dir = ?1", folder), true, list);
}

bool db_set_pack_list(sqlite3 *db, struct text folder, int64_t list, struct buf *error)
{
	return sql_run_text(db, "INSERT OR REPLACE INTO sampler_pack_roots(list_id, dir) VALUES(?1, ?2)", list, folder, error);
}

bool db_list_of_pack(sqlite3 *db, struct text pack, struct text name, int64_t *list)
{
	sqlite3_stmt *s = sql_prepare(db, "SELECT l.id FROM sampler_lists l JOIN sampler_lists f ON f.id = l.parent_id JOIN sampler_pack_roots p ON p.list_id = f.id "
		"WHERE f.name = ?1 AND l.name = ?2 AND l.attribute = 2 AND EXISTS(SELECT 1 FROM sampler_list_tracks WHERE sampler_id = l.id) ORDER BY l.id DESC LIMIT 1");

	return one(s, s && sql_bind_text(s, 1, pack) && sql_bind_text(s, 2, name), list);
}
