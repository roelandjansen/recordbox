#include "database_file.h"

#include <limits.h>
#include <string.h>
#include <time.h>

#include <sqlite3.h>

#include "database_open.h"

// How long to wait while another program writes.
#define WAIT 5000				// ms
#define WAIT_FOR_COPY 10000		// ms

// rekordbox encrypts its library with the same key everywhere. It has been public for years; pyrekordbox and other
// programs use it.
#define REKORDBOX_KEY "402fd482c38817c35ffa8ffb8c7d93143b749e7d315df7a81732a1ff43608497"

#define MOST_COLUMNS 10

// What an import reads by name. Tables of histories can be missing.
static const struct {
	const char *table;
	const char *columns[MOST_COLUMNS];
} needed[] = {
	{ "djmdContent", { "ID", "FolderPath", "AnalysisDataPath", "FileType", "Rating", "ColorID", "DJPlayCount", "BPM", "rb_local_deleted" } },
	{ "djmdCue", { "ContentID", "InMsec", "OutMsec", "Kind", "Color", "ActiveLoop", "Comment", "updated_at", "rb_local_deleted" } },
	{ "djmdKey", { "ID", "ScaleName", "rb_local_deleted" } },
	{ "djmdMyTag", { "ID", "Name", "ParentID", "Seq", "Attribute", "rb_local_deleted" } },
	{ "djmdSongMyTag", { "ContentID", "MyTagID", "rb_local_deleted" } },
	{ "djmdPlaylist", { "ID", "Seq", "Name", "Attribute", "ParentID", "SmartList", "rb_local_deleted" } },
	{ "djmdSongPlaylist", { "PlaylistID", "ContentID", "TrackNo", "rb_local_deleted" } },
};

static void say(struct buf *error, const char *text)
{
	if (error)
		buf_add(error, text, strlen(text));
}

static bool ok(sqlite3 *db, bool done, struct buf *error)
{
	if (!done)
		say(error, sqlite3_errmsg(db));
	return done;
}

static bool run(sqlite3 *db, const char *sql, struct buf *error)
{
	return ok(db, sqlite3_exec(db, sql, NULL, NULL, NULL) == SQLITE_OK, error);
}

static bool bind(sqlite3_stmt *s, int at, struct text t)
{
	return sqlite3_bind_text64(s, at, t.len ? t.s : "", t.len, SQLITE_STATIC, SQLITE_UTF8) == SQLITE_OK;
}

//
// Opening
//

static bool open_file(struct text path, int flags, int wait, sqlite3 **db, struct buf *error)
{
	struct buf name = { 0 };
	bool done = false;

	*db = NULL;
	buf_add(&name, path.s, path.len);
	buf_add_u8(&name, 0);
	if (name.failed) {
		say(error, "out of memory");
	} else if (memchr(name.data, 0, name.len) != name.data + path.len) {
		say(error, "this is not the name of a file");
	} else {
		done = sqlite3_open_v2((const char *)name.data, db, flags | SQLITE_OPEN_NOMUTEX | SQLITE_OPEN_EXRESCODE, NULL) == SQLITE_OK
			&& sqlite3_busy_timeout(*db, wait) == SQLITE_OK;
		if (!done) {
			say(error, sqlite3_errmsg(*db));
			say(error, ": ");
			say(error, (const char *)name.data);
			db_close(*db);
			*db = NULL;
		}
	}
	buf_free(&name);
	return done;
}

bool db_open(struct text path, sqlite3 **db, struct buf *error)
{
	if (!open_file(path, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE, WAIT, db, error))
		return false;
	if (db_make_ready(*db, path, error))
		return true;
	db_close(*db);
	*db = NULL;
	return false;
}

bool db_open_copy(struct text path, sqlite3 **db, struct buf *error)
{
	return open_file(path, SQLITE_OPEN_READWRITE, WAIT_FOR_COPY, db, error);
}

void db_close(sqlite3 *db)
{
	// (Also right when somebody still has to end a list: it then goes with the last one.)
	sqlite3_close_v2(db);
}

// Whether the check of SQLite itself, also of the indexes, finds nothing. `why` gets what it finds.
static bool sound(sqlite3 *db, struct buf *why)
{
	sqlite3_stmt *s = NULL;
	bool is = false;

	if (sqlite3_prepare_v2(db, "PRAGMA integrity_check", -1, &s, NULL) == SQLITE_OK && sqlite3_step(s) == SQLITE_ROW) {
		const char *found = (const char *)sqlite3_column_text(s, 0);

		is = found && strcmp(found, "ok") == 0;
		if (!is)
			say(why, found ? found : "");
	} else {
		say(why, sqlite3_errmsg(db));
	}
	sqlite3_finalize(s);
	return is;
}

static bool number(sqlite3 *db, const char *sql, int64_t *n)
{
	sqlite3_stmt *s = NULL;
	const bool found = sqlite3_prepare_v2(db, sql, -1, &s, NULL) == SQLITE_OK && sqlite3_step(s) == SQLITE_ROW;

	if (found)
		*n = sqlite3_column_int64(s, 0);
	sqlite3_finalize(s);
	return found;
}

// A newer rekordbox can have other tables. Then one message names what is missing, and nothing is imported.
static bool has_what_is_needed(sqlite3 *db, struct buf *error)
{
	sqlite3_stmt *s = NULL;
	struct buf missing = { 0 };
	bool done = sqlite3_prepare_v2(db, "SELECT COUNT(*), SUM(name = ?2 COLLATE NOCASE) FROM pragma_table_info(?1)", -1, &s, NULL) == SQLITE_OK;

	for (size_t i = 0; done && i < sizeof(needed) / sizeof(needed[0]); i++) {
		for (size_t j = 0; j < MOST_COLUMNS && needed[i].columns[j]; j++) {
			bool table;
			bool column;

			done = sqlite3_bind_text(s, 1, needed[i].table, -1, SQLITE_STATIC) == SQLITE_OK
				&& sqlite3_bind_text(s, 2, needed[i].columns[j], -1, SQLITE_STATIC) == SQLITE_OK && sqlite3_step(s) == SQLITE_ROW;
			if (!done)
				break;
			table = sqlite3_column_int64(s, 0) > 0;
			column = sqlite3_column_int64(s, 1) > 0;
			sqlite3_reset(s);
			if (column)
				continue;
			if (missing.len)
				say(&missing, ", ");
			say(&missing, needed[i].table);
			if (!table)
				break;
			say(&missing, ".");
			say(&missing, needed[i].columns[j]);
		}
	}
	ok(db, done, error);
	sqlite3_finalize(s);
	if (missing.len && error) {
		say(error, "this rekordbox library has a layout recordbox does not know (missing: ");
		buf_add(error, missing.data, missing.len);
		say(error, "); nothing was imported");
	}
	done = done && missing.len == 0 && !missing.failed;
	buf_free(&missing);
	return done;
}

static bool is_from_rekordbox(sqlite3 *db, struct buf *error)
{
	struct buf why = { 0 };
	int64_t tables = 0;
	bool done;

	// (With another key or format this is the first that fails.)
	if (!run(db, "PRAGMA key = '" REKORDBOX_KEY "'", error))
		return false;
	if (!number(db, "SELECT COUNT(*) FROM sqlite_master", &tables)) {
		say(error, "the rekordbox library could not be read (unsupported version?): ");
		return ok(db, false, error);
	}
	if (tables == 0) {
		say(error, "the rekordbox library is empty or unreadable");
		return false;
	}
	// (It can have been copied while rekordbox was writing.)
	done = sound(db, &why);
	if (!done && error) {
		say(error, "the copy of the rekordbox library failed its integrity check (");
		buf_add(error, why.data, why.len);
		say(error, "); try again with rekordbox closed");
	}
	buf_free(&why);
	return done && has_what_is_needed(db, error);
}

bool db_open_rekordbox(struct text path, sqlite3 **db, struct buf *error)
{
	if (!open_file(path, SQLITE_OPEN_READONLY, WAIT, db, error))
		return false;
	if (is_from_rekordbox(*db, error))
		return true;
	db_close(*db);
	*db = NULL;
	return false;
}

//
// Transactions
//

bool db_begin(sqlite3 *db, struct buf *error)
{
	return run(db, "BEGIN", error);
}

bool db_commit(sqlite3 *db, struct buf *error)
{
	if (run(db, "COMMIT", error))
		return true;
	db_rollback(db);
	return false;
}

void db_rollback(sqlite3 *db)
{
	// (After some errors SQLite has done it already.)
	if (!sqlite3_get_autocommit(db))
		sqlite3_exec(db, "ROLLBACK", NULL, NULL, NULL);
}

bool db_flush(sqlite3 *db, bool all, struct buf *error)
{
	const int done = sqlite3_wal_checkpoint_v2(db, NULL, all ? SQLITE_CHECKPOINT_TRUNCATE : SQLITE_CHECKPOINT_PASSIVE, NULL, NULL);

	return ok(db, done == SQLITE_OK, error);
}

bool db_make_single(sqlite3 *db, struct buf *error)
{
	return db_flush(db, true, error) && run(db, "PRAGMA journal_mode=DELETE", error);
}

//
// Backups
//

bool db_copy(sqlite3 *db, struct text path, struct buf *error)
{
	sqlite3_stmt *s = NULL;
	const bool done = ok(db, sqlite3_prepare_v2(db, "VACUUM INTO ?1", -1, &s, NULL) == SQLITE_OK && bind(s, 1, path) && sqlite3_step(s) == SQLITE_DONE, error);

	sqlite3_finalize(s);
	return done;
}

bool db_replace(sqlite3 *db, struct text path, struct buf *error)
{
	const time_t start = time(NULL);
	sqlite3 *from;
	sqlite3_backup *copy;
	int step;
	bool done;

	if (!db_open_copy(path, &from, error))
		return false;
	copy = sqlite3_backup_init(db, "main", from, "main");
	if (copy) {
		do {
			step = sqlite3_backup_step(copy, -1);
			if ((step & 0xff) == SQLITE_BUSY || (step & 0xff) == SQLITE_LOCKED)
				sqlite3_sleep(50);
			else
				break;
		} while (time(NULL) - start < WAIT_FOR_COPY / 1000);
		// (Gives the error of the last step.)
		done = sqlite3_backup_finish(copy) == SQLITE_OK && step == SQLITE_DONE;
	} else {
		done = false;
	}
	ok(db, done, error);
	db_close(from);
	if (done)
		db_flush(db, true, NULL);
	return done;
}

enum db_state db_check(struct text path)
{
	sqlite3 *db;
	int64_t tracks = 0;
	enum db_state state = DB_DAMAGED;

	if (!db_open_copy(path, &db, NULL))
		return DB_DAMAGED;
	if (sound(db, NULL) && number(db, "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'tracks'", &tracks))
		state = tracks > 0 ? DB_SOUND : DB_OTHER;
	db_close(db);
	return state;
}

int64_t db_version(sqlite3 *db)
{
	int64_t version = -1;

	number(db, "PRAGMA user_version", &version);
	return version;
}

static bool change_artwork(struct text folder, sqlite3_stmt *next, sqlite3_stmt *change)
{
	int64_t id = INT64_MIN;
	int step;

	for (;;) {
		struct buf path = { 0 };
		struct text old;
		struct text name;
		struct text above;
		bool done = true;

		sqlite3_reset(next);
		if (sqlite3_bind_int64(next, 1, id) != SQLITE_OK)
			return false;
		step = sqlite3_step(next);
		if (step != SQLITE_ROW)
			return step == SQLITE_DONE;
		id = sqlite3_column_int64(next, 0);
		old.s = (const char *)sqlite3_column_text(next, 1);
		old.len = (size_t)sqlite3_column_bytes(next, 1);
		if (!old.s)
			return false;
		name = text_file_name(old);
		if (!name.len)
			continue;
		above = text_file_name((struct text){ old.s, (size_t)(name.s - old.s) });
		if (!text_equal(above, TEXT("artwork")))
			continue;
		buf_add(&path, folder.s, folder.len);
		if (!text_ends_with(folder, TEXT("/")))
			buf_add_u8(&path, '/');
		buf_add(&path, name.s, name.len);
		if (path.failed) {
			sqlite3_reset(next);
			buf_free(&path);
			return false;
		}
		if (!text_equal((struct text){ (const char *)path.data, path.len }, old)) {
			sqlite3_reset(change);
			done = bind(change, 1, (struct text){ (const char *)path.data, path.len }) && sqlite3_bind_int64(change, 2, id) == SQLITE_OK
				&& sqlite3_step(change) == SQLITE_DONE;
		}
		// (Before the path that it has is gone.)
		sqlite3_clear_bindings(change);
		buf_free(&path);
		if (!done)
			return false;
	}
}

bool db_move_artwork(sqlite3 *db, struct text folder, struct buf *error)
{
	sqlite3_stmt *next = NULL;
	sqlite3_stmt *change = NULL;
	bool done;

	if (!db_begin(db, error))
		return false;
	done = ok(db, sqlite3_prepare_v2(db, "SELECT id, artwork FROM tracks WHERE id > ?1 AND artwork != '' ORDER BY id LIMIT 1", -1, &next, NULL) == SQLITE_OK
		&& sqlite3_prepare_v2(db, "UPDATE tracks SET artwork = ?1 WHERE id = ?2", -1, &change, NULL) == SQLITE_OK && change_artwork(folder, next, change), error);
	sqlite3_finalize(next);
	sqlite3_finalize(change);
	if (done)
		return db_commit(db, error);
	db_rollback(db);
	return false;
}

//
// Waveforms
//

sqlite3_blob *db_open_wave(sqlite3 *db, int64_t track, size_t *size)
{
	sqlite3_blob *wave = NULL;

	if (sqlite3_blob_open(db, "main", "waves", "data", track, 0, &wave) != SQLITE_OK) {
		sqlite3_blob_close(wave);
		return NULL;
	}
	*size = (size_t)sqlite3_blob_bytes(wave);
	return wave;
}

bool db_read_wave(sqlite3_blob *wave, size_t at, void *out, size_t len)
{
	return at <= INT_MAX && len <= INT_MAX && sqlite3_blob_read(wave, out, (int)len, (int)at) == SQLITE_OK;
}

void db_close_wave(sqlite3_blob *wave)
{
	sqlite3_blob_close(wave);
}
