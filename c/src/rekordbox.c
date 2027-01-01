#define _POSIX_C_SOURCE 200809L

#include "rekordbox.h"

#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#include <sqlite3.h>

#include "database_statement.h"

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))

//
// The copy
//

#define TRIES 5
#define WAIT 200				// ms after the first try; more after each next one
#define BLOCK 262144			// bytes that are copied at once

enum copied {
	COPIED,
	CHANGED,					// by rekordbox, meanwhile
	FAILED,
};

static void say(struct buf *error, const char *text)
{
	if (error)
		buf_add(error, text, strlen(text));
}

static void say_why(struct buf *error, const char *what, const char *name, int why)
{
	say(error, what);
	say(error, name);
	say(error, ": ");
	say(error, strerror(why));
}

// Size and time of a file; false when it can't be known. A file that is not there has size -1.
static bool stamp(int dir, const char *name, struct stat *s)
{
	if (fstatat(dir, name, s, 0) == 0)
		return true;
	*s = (struct stat){ .st_size = -1 };
	return errno == ENOENT;
}

static bool same(const struct stat *a, const struct stat *b)
{
	return a->st_size == b->st_size && a->st_ino == b->st_ino && a->st_dev == b->st_dev
		&& a->st_mtim.tv_sec == b->st_mtim.tv_sec && a->st_mtim.tv_nsec == b->st_mtim.tv_nsec;
}

static bool write_all(int file, const uint8_t *data, size_t len)
{
	while (len > 0) {
		const ssize_t n = write(file, data, len);

		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0)
			return false;
		data += n;
		len -= (size_t)n;
	}
	return true;
}

// `block` has room for BLOCK bytes.
static bool copy(int from, int to, uint8_t *block)
{
	for (;;) {
		const ssize_t n = read(from, block, BLOCK);

		if (n == 0)
			return true;
		if (n < 0 && errno == EINTR)
			continue;
		if (n < 0 || !write_all(to, block, (size_t)n))
			return false;
	}
}

// Only the user can read the copy.
static bool copy_file(int from, int to, const char *name, uint8_t *block)
{
	const int in = openat(from, name, O_RDONLY | O_CLOEXEC);
	const int out = in < 0 ? -1 : openat(to, name, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
	bool done = out >= 0 && copy(in, out, block);
	int why = errno;

	if (out >= 0 && close(out) != 0 && done) {
		done = false;
		why = errno;
	}
	if (in >= 0)
		close(in);
	errno = why;
	return done;
}

static enum copied copy_once(int from, int to, uint8_t *block, struct buf *error)
{
	// (SQLite makes the last one again. That of an earlier copy must not be used.)
	static const char *const names[] = { "master.db", "master.db-wal", "master.db-shm" };
	struct stat before[2];
	struct stat after;

	for (size_t i = 0; i < COUNT(names); i++) {
		if (unlinkat(to, names[i], 0) != 0 && errno != ENOENT) {
			say_why(error, "could not remove the earlier copy of ", names[i], errno);
			return FAILED;
		}
	}
	for (size_t i = 0; i < 2; i++) {
		if (!stamp(from, names[i], &before[i]) || (i == 0 && before[i].st_size < 0)) {
			say_why(error, "could not read ", names[i], errno);
			return FAILED;
		}
	}
	for (size_t i = 0; i < 2; i++) {
		if (before[i].st_size >= 0 && !copy_file(from, to, names[i], block)) {
			if (errno == ENOENT)
				return CHANGED;
			say_why(error, "could not copy ", names[i], errno);
			return FAILED;
		}
	}
	for (size_t i = 0; i < 2; i++) {
		if (!stamp(from, names[i], &after) || !same(&before[i], &after))
			return CHANGED;
	}
	return COPIED;
}

static int open_folder(struct text path, struct buf *error)
{
	struct buf name = { 0 };
	int dir = -1;

	buf_add(&name, path.s, path.len);
	buf_add_u8(&name, 0);
	if (name.failed) {
		say(error, "out of memory");
	} else {
		dir = open((const char *)name.data, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
		if (dir < 0)
			say_why(error, "could not open the folder ", (const char *)name.data, errno);
	}
	buf_free(&name);
	return dir;
}

static bool copy_between(int from, int to, struct buf *error)
{
	enum copied done = CHANGED;
	struct stat a;
	struct stat b;
	uint8_t *block;

	if (fstat(from, &a) != 0 || fstat(to, &b) != 0 || (a.st_dev == b.st_dev && a.st_ino == b.st_ino)) {
		say(error, "the library of rekordbox can not be copied to its own folder");
		return false;
	}
	block = malloc(BLOCK);
	if (!block) {
		say(error, "out of memory");
		return false;
	}
	for (int i = 1; i <= TRIES && done == CHANGED; i++) {
		done = copy_once(from, to, block, error);
		if (done == CHANGED && i < TRIES)
			nanosleep(&(struct timespec){ .tv_sec = i * WAIT / 1000, .tv_nsec = i * WAIT % 1000 * 1000000L }, NULL);
	}
	free(block);
	if (done == CHANGED)
		say(error, "rekordbox kept changing its library while it was being copied; try again in a moment");
	return done == COPIED;
}

bool rb_copy_library(struct text from, struct text to, struct buf *error)
{
	const int a = open_folder(from, error);
	const int b = a < 0 ? -1 : open_folder(to, error);
	const bool done = b >= 0 && copy_between(a, b, error);

	if (b >= 0)
		close(b);
	if (a >= 0)
		close(a);
	return done;
}

//
// Tracks
//

// The texts of a track: a column, or the name in another table of what the column has the id of.
static const struct {
	const char *column;
	const char *table;
	size_t at;
} texts[] = {
	{ "ID", NULL, offsetof(struct rb_track, id) },
	{ "FolderPath", NULL, offsetof(struct rb_track, path) },
	{ "Title", NULL, offsetof(struct rb_track, title) },
	{ "ArtistID", "Name FROM djmdArtist", offsetof(struct rb_track, artist) },
	{ "AlbumID", "Name FROM djmdAlbum", offsetof(struct rb_track, album) },
	{ "GenreID", "Name FROM djmdGenre", offsetof(struct rb_track, genre) },
	{ "LabelID", "Name FROM djmdLabel", offsetof(struct rb_track, label) },
	{ "RemixerID", "Name FROM djmdArtist", offsetof(struct rb_track, remixer) },
	{ "OrgArtistID", "Name FROM djmdArtist", offsetof(struct rb_track, original_artist) },
	{ "ComposerID", "Name FROM djmdArtist", offsetof(struct rb_track, composer) },
	{ "Lyricist", NULL, offsetof(struct rb_track, lyricist) },
	{ "Commnt", NULL, offsetof(struct rb_track, comment) },			// (as rekordbox spells it)
	{ "ReleaseDate", NULL, offsetof(struct rb_track, release_date) },
	{ "KeyID", "ScaleName FROM djmdKey", offsetof(struct rb_track, key) },
	{ "StockDate", NULL, offsetof(struct rb_track, date_added) },
	{ "DateCreated", NULL, offsetof(struct rb_track, date_created) },
	{ "ImagePath", NULL, offsetof(struct rb_track, image) },
	{ "AnalysisDataPath", NULL, offsetof(struct rb_track, analysis) },
	{ "updated_at", NULL, offsetof(struct rb_track, changed) },
	{ "AnalysisUpdated", NULL, offsetof(struct rb_track, analysis_changed) },
};

enum number {
	FILE_SIZE,
	LENGTH,
	BPM,
	YEAR,
	TRACK_NO,
	DISC_NO,
	SAMPLE_RATE,
	BIT_RATE,
	BIT_DEPTH,
	PLAY_COUNT,
	RATING,
	COLOR,
	AUTOLOAD,
	NUMBERS,
};

static const char *const numbers[NUMBERS] = {
	[FILE_SIZE] = "FileSize",
	[LENGTH] = "Length",
	[BPM] = "BPM",
	[YEAR] = "ReleaseYear",
	[TRACK_NO] = "TrackNo",
	[DISC_NO] = "DiscNo",
	[SAMPLE_RATE] = "SampleRate",
	[BIT_RATE] = "BitRate",
	[BIT_DEPTH] = "BitDepth",
	[PLAY_COUNT] = "DJPlayCount",
	[RATING] = "Rating",
	[COLOR] = "ColorID",
	[AUTOLOAD] = "HotCueAutoLoad",
};

static void add(struct buf *sql, const char *s)
{
	buf_add(sql, s, strlen(s));
}

// Adds "t.COLUMN", or NULL when this version of rekordbox does not have it. False on an error.
static bool add_column(struct buf *sql, sqlite3_stmt *has, const char *column)
{
	int step;

	if (sqlite3_bind_text(has, 1, column, -1, SQLITE_STATIC) != SQLITE_OK)
		return false;
	step = sqlite3_step(has);
	sqlite3_reset(has);
	add(sql, step == SQLITE_ROW ? "t." : "NULL");
	if (step == SQLITE_ROW)
		add(sql, column);
	return step == SQLITE_ROW || step == SQLITE_DONE;
}

sqlite3_stmt *rb_tracks(sqlite3 *db)
{
	sqlite3_stmt *has = sql_start(db, "SELECT 1 FROM pragma_table_info('djmdContent') WHERE name = ?1 COLLATE NOCASE");
	sqlite3_stmt *rows = NULL;
	struct buf sql = { 0 };
	bool done = has != NULL;

	add(&sql, "SELECT ");
	for (size_t i = 0; done && i < COUNT(texts); i++) {
		if (texts[i].table) {
			add(&sql, "(SELECT ");
			add(&sql, texts[i].table);
			add(&sql, " WHERE rb_local_deleted = 0 AND ID = ");
		}
		done = add_column(&sql, has, texts[i].column);
		add(&sql, texts[i].table ? "), " : ", ");
	}
	for (size_t i = 0; done && i < COUNT(numbers); i++) {
		done = add_column(&sql, has, numbers[i]);
		add(&sql, i + 1 < COUNT(numbers) ? ", " : " FROM djmdContent t WHERE t.rb_local_deleted = 0");
	}
	sqlite3_finalize(has);
	buf_add_u8(&sql, 0);
	if (done && !sql.failed)
		rows = sql_start(db, (const char *)sql.data);
	buf_free(&sql);
	return rows;
}

static uint8_t up_to(int64_t n, uint8_t most)
{
	return n < 0 ? 0 : n > most ? most : (uint8_t)n;
}

enum db_step rb_next_track(sqlite3_stmt *rows, struct rb_track *t)
{
	const enum db_step step = sql_next(rows);
	const int first = (int)COUNT(texts);

	if (step != DB_ROW)
		return step;
	*t = (struct rb_track){
		.file_size = sql_get_number(rows, first + FILE_SIZE, 0, INT64_MAX),
		.duration = (double)sqlite3_column_int64(rows, first + LENGTH),
		.bpm = (double)sqlite3_column_int64(rows, first + BPM) / 100,
		.year = sql_get_i32(rows, first + YEAR),
		.track_no = sql_get_i32(rows, first + TRACK_NO),
		.disc_no = sql_get_i32(rows, first + DISC_NO),
		.sample_rate = sql_get_u32(rows, first + SAMPLE_RATE),
		.bitrate = sql_get_u32(rows, first + BIT_RATE),
		.bit_depth = sql_get_u32(rows, first + BIT_DEPTH),
		.play_count = sql_get_u32(rows, first + PLAY_COUNT),
		.rating = up_to(sqlite3_column_int64(rows, first + RATING), 5),
		.color = up_to(sqlite3_column_int64(rows, first + COLOR), 8),
		.autoload = !text_equal(sql_get_text(rows, first + AUTOLOAD), TEXT("off")),
	};
	for (size_t i = 0; i < COUNT(texts); i++)
		*(struct text *)(void *)((char *)t + texts[i].at) = sql_get_text(rows, (int)i);
	return step;
}

//
// Cues
//

sqlite3_stmt *rb_cues(sqlite3 *db)
{
	return sql_start(db, "SELECT ContentID, InMsec, OutMsec, Kind, Color, ActiveLoop, Comment, updated_at FROM djmdCue WHERE rb_local_deleted = 0 ORDER BY InMsec");
}

// 1 to 3 are the hot cues A to C, 5 is D, and 6 to 17 are E to P. 0 and 4 are memory cues.
static int32_t slot_of(int64_t kind)
{
	if (kind >= 1 && kind <= 3)
		return (int32_t)kind - 1;
	return kind >= 5 && kind <= 17 ? (int32_t)kind - 2 : -1;
}

enum db_step rb_next_cue(sqlite3_stmt *rows, struct rb_cue *c)
{
	const enum db_step step = sql_next(rows);
	int64_t start;
	int64_t end;
	int64_t color;

	if (step != DB_ROW)
		return step;
	start = sql_get_number(rows, 1, 0, INT64_MAX);
	end = sqlite3_column_int64(rows, 2);
	color = sqlite3_column_int64(rows, 4);
	*c = (struct rb_cue){
		.track = sql_get_text(rows, 0),
		.comment = sql_get_text(rows, 6),
		.changed = sql_get_text(rows, 7),
		.start = (double)start / 1000,
		.end = end > start ? (double)end / 1000 : (double)NAN,
		.slot = slot_of(sqlite3_column_int64(rows, 3)),
		.active_loop = sql_get_bool(rows, 5),
	};
	if (color >= 1 && color <= (c->slot >= 0 ? 64 : 8))
		c->color = (uint8_t)color;
	return step;
}

//
// Keys, My Tags, playlists and histories
//

// Older versions of rekordbox have no tables of histories: then the list is empty.
static sqlite3_stmt *start_if_there(sqlite3 *db, const char *sql)
{
	sqlite3_stmt *rows = sql_start(db, sql);

	return rows || (sqlite3_errcode(db) & 0xff) != SQLITE_ERROR ? rows : sql_start(db, "SELECT 0 WHERE 0");
}

sqlite3_stmt *rb_keys(sqlite3 *db)
{
	return sql_start(db, "SELECT ID, NULL, ScaleName, NULL, 0 FROM djmdKey WHERE rb_local_deleted = 0");
}

sqlite3_stmt *rb_tags(sqlite3 *db)
{
	return sql_start(db, "SELECT ID, ParentID, Name, NULL, 0 FROM djmdMyTag WHERE rb_local_deleted = 0 ORDER BY Seq");
}

sqlite3_stmt *rb_playlists(sqlite3 *db)
{
	return sql_start(db, "SELECT ID, ParentID, Name, SmartList, Attribute FROM djmdPlaylist WHERE rb_local_deleted = 0 ORDER BY Seq");
}

sqlite3_stmt *rb_histories(sqlite3 *db)
{
	return start_if_there(db, "SELECT ID, ParentID, Name, NULL, Attribute FROM djmdHistory WHERE rb_local_deleted = 0 ORDER BY Seq");
}

enum db_step rb_next_node(sqlite3_stmt *rows, struct rb_node *n)
{
	const enum db_step step = sql_next(rows);

	if (step != DB_ROW)
		return step;
	*n = (struct rb_node){
		.id = sql_get_text(rows, 0),
		.parent = sql_get_text(rows, 1),
		.name = sql_get_text(rows, 2),
		.smart = sql_get_text(rows, 3),
		.folder = sqlite3_column_int64(rows, 4) == 1,
	};
	return step;
}

sqlite3_stmt *rb_tag_tracks(sqlite3 *db)
{
	return sql_start(db, "SELECT MyTagID, ContentID FROM djmdSongMyTag WHERE rb_local_deleted = 0");
}

sqlite3_stmt *rb_playlist_tracks(sqlite3 *db)
{
	return sql_start(db, "SELECT PlaylistID, ContentID FROM djmdSongPlaylist WHERE rb_local_deleted = 0 ORDER BY IFNULL(TrackNo, 0), rowid");
}

sqlite3_stmt *rb_history_tracks(sqlite3 *db)
{
	return start_if_there(db, "SELECT HistoryID, ContentID FROM djmdSongHistory WHERE rb_local_deleted = 0 ORDER BY IFNULL(TrackNo, 0), rowid");
}

enum db_step rb_next_member(sqlite3_stmt *rows, struct rb_member *m)
{
	const enum db_step step = sql_next(rows);

	if (step != DB_ROW)
		return step;
	m->list = sql_get_text(rows, 0);
	m->track = sql_get_text(rows, 1);
	return step;
}
