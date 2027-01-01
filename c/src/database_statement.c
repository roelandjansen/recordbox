#include "database_statement.h"

#include <math.h>
#include <string.h>

#include <sqlite3.h>

//
// Changes
//

bool sql_ok(sqlite3 *db, bool done, struct buf *error)
{
	if (!done && error) {
		const char *text = sqlite3_errmsg(db);

		buf_add(error, text, strlen(text));
	}
	return done;
}

sqlite3_stmt *sql_prepare(sqlite3 *db, const char *sql)
{
	sqlite3_stmt *s = NULL;

	return sqlite3_prepare_v2(db, sql, -1, &s, NULL) == SQLITE_OK ? s : NULL;
}

bool sql_bind_number(sqlite3_stmt *s, int at, int64_t v)
{
	return sqlite3_bind_int64(s, at, v) == SQLITE_OK;
}

// NaN becomes NULL.
bool sql_bind_double(sqlite3_stmt *s, int at, double v)
{
	return sqlite3_bind_double(s, at, v) == SQLITE_OK;
}

bool sql_bind_text(sqlite3_stmt *s, int at, struct text t)
{
	return sqlite3_bind_text64(s, at, t.s ? t.s : "", t.len, SQLITE_STATIC, SQLITE_UTF8) == SQLITE_OK;
}

bool sql_bind_text_or_null(sqlite3_stmt *s, int at, struct text t)
{
	return t.s ? sql_bind_text(s, at, t) : sqlite3_bind_null(s, at) == SQLITE_OK;
}

bool sql_bind_bytes(sqlite3_stmt *s, int at, struct text t)
{
	return sqlite3_bind_blob64(s, at, t.s ? t.s : "", t.len, SQLITE_STATIC) == SQLITE_OK;
}

// Runs a statement, and frees it.
bool sql_run(sqlite3 *db, sqlite3_stmt *s, bool bound, struct buf *error)
{
	const bool done = sql_ok(db, s && bound && sqlite3_step(s) == SQLITE_DONE, error);

	sqlite3_finalize(s);
	return done;
}

// Runs a statement with up to three numbers.
bool sql_run_numbers(sqlite3 *db, const char *sql, const int64_t *numbers, int count, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, sql);
	bool bound = s != NULL;

	for (int i = 0; bound && i < count; i++)
		bound = sql_bind_number(s, i + 1, numbers[i]);
	return sql_run(db, s, bound, error);
}

bool sql_run_one(sqlite3 *db, const char *sql, int64_t a, struct buf *error)
{
	return sql_run_numbers(db, sql, &a, 1, error);
}

bool sql_run_two(sqlite3 *db, const char *sql, int64_t a, int64_t b, struct buf *error)
{
	return sql_run_numbers(db, sql, (const int64_t[]){ a, b }, 2, error);
}

bool sql_run_three(sqlite3 *db, const char *sql, int64_t a, int64_t b, int64_t c, struct buf *error)
{
	return sql_run_numbers(db, sql, (const int64_t[]){ a, b, c }, 3, error);
}

// Runs a statement with a number and a text.
bool sql_run_text(sqlite3 *db, const char *sql, int64_t id, struct text t, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, sql);

	return sql_run(db, s, s && sql_bind_number(s, 1, id) && sql_bind_text(s, 2, t), error);
}

bool sql_added(sqlite3 *db, bool done, int64_t *id)
{
	if (done)
		*id = sqlite3_last_insert_rowid(db);
	return done;
}


// `own` tells whether this began one: not when the caller has.
bool sql_begin(sqlite3 *db, bool *own, struct buf *error)
{
	*own = sqlite3_get_autocommit(db) != 0;
	return !*own || sql_ok(db, sqlite3_exec(db, "BEGIN", NULL, NULL, NULL) == SQLITE_OK, error);
}

bool sql_finish(sqlite3 *db, bool own, bool done, struct buf *error)
{
	if (!own)
		return done;
	done = done && sql_ok(db, sqlite3_exec(db, "COMMIT", NULL, NULL, NULL) == SQLITE_OK, error);
	if (!done)
		sqlite3_exec(db, "ROLLBACK", NULL, NULL, NULL);
	return done;
}

// Runs a statement for each of a list of numbers: ?1 is `id`, ?2 the number, and ?3 its place when
// the statement has that. A statement need not have ?1.
bool sql_run_list(sqlite3 *db, const char *sql, int64_t id, const int64_t *list, size_t count, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, sql);
	bool done = s && sql_bind_number(s, 1, id);
	const bool placed = s && sqlite3_bind_parameter_count(s) >= 3;

	for (size_t i = 0; done && i < count; i++)
		done = sql_bind_number(s, 2, list[i]) && (!placed || sql_bind_number(s, 3, (int64_t)i)) && sqlite3_step(s) == SQLITE_DONE && sqlite3_reset(s) == SQLITE_OK;
	sql_ok(db, done, error);
	sqlite3_finalize(s);
	return done;
}

//
// Lists
//

sqlite3_stmt *sql_start(sqlite3 *db, const char *sql)
{
	sqlite3_stmt *rows = NULL;

	return sqlite3_prepare_v2(db, sql, -1, &rows, NULL) == SQLITE_OK ? rows : NULL;
}

sqlite3_stmt *sql_start_with(sqlite3 *db, const char *sql, int64_t id)
{
	sqlite3_stmt *rows = sql_start(db, sql);

	if (rows && sqlite3_bind_int64(rows, 1, id) != SQLITE_OK) {
		sqlite3_finalize(rows);
		return NULL;
	}
	return rows;
}

sqlite3_stmt *sql_start_with_text(sqlite3 *db, const char *sql, struct text t)
{
	sqlite3_stmt *rows = sql_start(db, sql);

	if (rows && sqlite3_bind_text64(rows, 1, t.s ? t.s : "", t.len, SQLITE_TRANSIENT, SQLITE_UTF8) != SQLITE_OK) {
		sqlite3_finalize(rows);
		return NULL;
	}
	return rows;
}

enum db_step sql_next(sqlite3_stmt *rows)
{
	switch (rows ? sqlite3_step(rows) : SQLITE_ERROR) {
	case SQLITE_ROW:
		return DB_ROW;
	case SQLITE_DONE:
		return DB_END;
	default:
		return DB_ERROR;
	}
}

//
// Columns
//

struct text sql_get_text(sqlite3_stmt *rows, int column)
{
	const char *s = (const char *)sqlite3_column_text(rows, column);
	const int len = sqlite3_column_bytes(rows, column);

	return s && len > 0 ? (struct text){ s, (size_t)len } : (struct text){ 0 };
}

struct text sql_get_bytes(sqlite3_stmt *rows, int column)
{
	const char *s = sqlite3_column_blob(rows, column);
	const int len = sqlite3_column_bytes(rows, column);

	return s && len > 0 ? (struct text){ s, (size_t)len } : (struct text){ 0 };
}

// 0 when it does not fit.
int64_t sql_get_number(sqlite3_stmt *rows, int column, int64_t min, int64_t max)
{
	const int64_t v = sqlite3_column_int64(rows, column);

	return v < min || v > max ? 0 : v;
}

int32_t sql_get_i32(sqlite3_stmt *rows, int column)
{
	return (int32_t)sql_get_number(rows, column, INT32_MIN, INT32_MAX);
}

uint32_t sql_get_u32(sqlite3_stmt *rows, int column)
{
	return (uint32_t)sql_get_number(rows, column, 0, UINT32_MAX);
}

uint8_t sql_get_u8(sqlite3_stmt *rows, int column)
{
	return (uint8_t)sql_get_number(rows, column, 0, UINT8_MAX);
}

bool sql_get_bool(sqlite3_stmt *rows, int column)
{
	return sqlite3_column_int64(rows, column) != 0;
}

bool sql_is_null(sqlite3_stmt *rows, int column)
{
	return sqlite3_column_type(rows, column) == SQLITE_NULL;
}

// NaN for NULL.
double sql_get_double(sqlite3_stmt *rows, int column)
{
	return sql_is_null(rows, column) ? (double)NAN : sqlite3_column_double(rows, column);
}

