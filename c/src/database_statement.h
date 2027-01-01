#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "database.h"
#include "text.h"

//
// Statements, for the other files of the database.
//

//
// Changes. Where there is an `error`, it gets the text of SQLite when something fails, unless it is NULL.
//

// Gives `done`, and the error when that is false.
bool sql_ok(struct sqlite3 *db, bool done, struct buf *error);

// NULL on an error; the functions below take that.
struct sqlite3_stmt *sql_prepare(struct sqlite3 *db, const char *sql);

// A value is not copied: it has to be there until the statement is finished. NaN becomes NULL.
bool sql_bind_number(struct sqlite3_stmt *s, int at, int64_t v);
bool sql_bind_double(struct sqlite3_stmt *s, int at, double v);
bool sql_bind_text(struct sqlite3_stmt *s, int at, struct text t);
bool sql_bind_text_or_null(struct sqlite3_stmt *s, int at, struct text t);
bool sql_bind_bytes(struct sqlite3_stmt *s, int at, struct text t);

// Runs a statement, and frees it. `bound` tells whether its values could be given.
bool sql_run(struct sqlite3 *db, struct sqlite3_stmt *s, bool bound, struct buf *error);

// Runs a statement with numbers, or with a number and a text.
bool sql_run_numbers(struct sqlite3 *db, const char *sql, const int64_t *numbers, int count, struct buf *error);
bool sql_run_one(struct sqlite3 *db, const char *sql, int64_t a, struct buf *error);
bool sql_run_two(struct sqlite3 *db, const char *sql, int64_t a, int64_t b, struct buf *error);
bool sql_run_three(struct sqlite3 *db, const char *sql, int64_t a, int64_t b, int64_t c, struct buf *error);
bool sql_run_text(struct sqlite3 *db, const char *sql, int64_t id, struct text t, struct buf *error);

// Runs a statement for each of a list of numbers: ?1 is `id`, ?2 the number, and ?3 its place when the
// statement has that. A statement need not have ?1.
bool sql_run_list(struct sqlite3 *db, const char *sql, int64_t id, const int64_t *list, size_t count, struct buf *error);

// After an INSERT that is `done`, `id` gets that of the new row.
bool sql_added(struct sqlite3 *db, bool done, int64_t *id);

// Several changes as one. `own` tells whether this began a transaction: not when the caller has.
bool sql_begin(struct sqlite3 *db, bool *own, struct buf *error);
bool sql_finish(struct sqlite3 *db, bool own, bool done, struct buf *error);

//
// Lists, as in database.h. NULL on an error.
//

struct sqlite3_stmt *sql_start(struct sqlite3 *db, const char *sql);
struct sqlite3_stmt *sql_start_with(struct sqlite3 *db, const char *sql, int64_t id);
struct sqlite3_stmt *sql_start_with_text(struct sqlite3 *db, const char *sql, struct text t);
enum db_step sql_next(struct sqlite3_stmt *rows);

// A number that does not fit is 0, and NULL as a double is NaN.
struct text sql_get_text(struct sqlite3_stmt *rows, int column);
struct text sql_get_bytes(struct sqlite3_stmt *rows, int column);
int64_t sql_get_number(struct sqlite3_stmt *rows, int column, int64_t min, int64_t max);
int32_t sql_get_i32(struct sqlite3_stmt *rows, int column);
uint32_t sql_get_u32(struct sqlite3_stmt *rows, int column);
uint8_t sql_get_u8(struct sqlite3_stmt *rows, int column);
bool sql_get_bool(struct sqlite3_stmt *rows, int column);
bool sql_is_null(struct sqlite3_stmt *rows, int column);
double sql_get_double(struct sqlite3_stmt *rows, int column);
