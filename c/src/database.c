#include "database.h"

#include <math.h>

#include <sqlite3.h>

#include "database_statement.h"

#define ID "?1"

void db_end(sqlite3_stmt *rows)
{
	sqlite3_finalize(rows);
}

//
// Tracks
//

// The texts first, in the order of enum db_track_text.
#define TRACKS "SELECT id, path, title, artist, album, album_artist, genre, label, remixer, original_artist, composer, lyricist, " \
	"mix_name, comment, grouping, message, release_date, file_type, date_added, date_created, artwork, key_text, " \
	"file_size, raw_samples, duration, sample_rate, bitrate, bit_depth, year, track_no, disc_no, play_count, rating, color, " \
	"autoload_hotcue, analyzed, grid_locked, key_manual, key, bpm, gain_db FROM tracks "

sqlite3_stmt *db_tracks(sqlite3 *db)
{
	return sql_start(db, TRACKS "ORDER BY id");
}

sqlite3_stmt *db_track(sqlite3 *db, int64_t id)
{
	return sql_start_with(db, TRACKS "WHERE id = " ID, id);
}

enum db_step db_next_track(sqlite3_stmt *rows, struct db_track *t)
{
	const enum db_step step = sql_next(rows);
	int at = 0;

	if (step != DB_ROW)
		return step;
	t->id = sqlite3_column_int64(rows, at++);
	for (size_t i = 0; i < DB_TRACK_TEXTS; i++)
		t->texts[i] = sql_get_text(rows, at++);
	t->file_size = sqlite3_column_int64(rows, at++);
	t->raw_samples = sqlite3_column_int64(rows, at++);
	t->duration = sqlite3_column_double(rows, at++);
	t->sample_rate = sql_get_u32(rows, at++);
	t->bitrate = sql_get_u32(rows, at++);
	t->bit_depth = sql_get_u32(rows, at++);
	t->year = sql_get_i32(rows, at++);
	t->track_no = sql_get_i32(rows, at++);
	t->disc_no = sql_get_i32(rows, at++);
	t->play_count = sql_get_u32(rows, at++);
	t->rating = sql_get_u8(rows, at++);
	t->color = sql_get_u8(rows, at++);
	t->autoload = sql_get_bool(rows, at++);
	t->analyzed = sql_get_u8(rows, at++);
	t->grid_locked = sql_get_bool(rows, at++);
	t->key_manual = sql_get_bool(rows, at++);
	t->key = sql_is_null(rows, at) ? -1 : sql_get_i32(rows, at);
	at++;
	t->bpm = sqlite3_column_double(rows, at++);
	t->gain = sql_get_double(rows, at);
	return DB_ROW;
}

bool db_track_id(sqlite3 *db, struct text path, int64_t *id)
{
	sqlite3_stmt *rows = sql_start_with_text(db, "SELECT id FROM tracks WHERE path = ?1", path);
	const bool found = sql_next(rows) == DB_ROW;

	if (found)
		*id = sqlite3_column_int64(rows, 0);
	db_end(rows);
	return found;
}

//
// Cues
//

#define CUES "SELECT id, track_id, kind, slot, start, end_, comment, color, active_loop FROM cues "

sqlite3_stmt *db_cues(sqlite3 *db, int64_t track)
{
	return sql_start_with(db, CUES "WHERE track_id = " ID " ORDER BY kind, slot, start", track);
}

sqlite3_stmt *db_hot_cues(sqlite3 *db)
{
	return sql_start(db, CUES "WHERE kind = 1 ORDER BY track_id, slot");
}

enum db_step db_next_cue(sqlite3_stmt *rows, struct db_cue *c)
{
	const enum db_step step = sql_next(rows);

	if (step != DB_ROW)
		return step;
	c->id = sqlite3_column_int64(rows, 0);
	c->track = sqlite3_column_int64(rows, 1);
	c->hot = sqlite3_column_int64(rows, 2) == 1;
	c->slot = sql_get_i32(rows, 3);
	c->start = sqlite3_column_double(rows, 4);
	c->end = sql_get_double(rows, 5);
	c->comment = sql_get_text(rows, 6);
	c->color = sql_get_u8(rows, 7);
	c->active_loop = sql_get_bool(rows, 8);
	return DB_ROW;
}

//
// Playlists, tags, histories, and tracks that were removed
//

sqlite3_stmt *db_playlists(sqlite3 *db)
{
	return sql_start(db, "SELECT id, parent, seq, kind, name, smart FROM playlists ORDER BY parent, seq, id");
}

enum db_step db_next_playlist(sqlite3_stmt *rows, struct db_playlist *p)
{
	const enum db_step step = sql_next(rows);

	if (step != DB_ROW)
		return step;
	p->id = sqlite3_column_int64(rows, 0);
	p->parent = sqlite3_column_int64(rows, 1);
	p->seq = sqlite3_column_int64(rows, 2);
	p->kind = sqlite3_column_int64(rows, 3);
	p->name = sql_get_text(rows, 4);
	p->smart = sql_get_text(rows, 5);
	return DB_ROW;
}

sqlite3_stmt *db_tags(sqlite3 *db)
{
	return sql_start(db, "SELECT id, parent, seq, name FROM mytags ORDER BY parent, seq, id");
}

enum db_step db_next_tag(sqlite3_stmt *rows, struct db_tag *t)
{
	const enum db_step step = sql_next(rows);

	if (step != DB_ROW)
		return step;
	t->id = sqlite3_column_int64(rows, 0);
	t->parent = sqlite3_column_int64(rows, 1);
	t->seq = sqlite3_column_int64(rows, 2);
	t->name = sql_get_text(rows, 3);
	return DB_ROW;
}

sqlite3_stmt *db_histories(sqlite3 *db)
{
	return sql_start(db, "SELECT h.id, (SELECT COUNT(*) FROM history_entries e WHERE e.history_id = h.id), h.name, h.date "
		"FROM histories h ORDER BY h.date DESC, h.id DESC");
}

enum db_step db_next_history(sqlite3_stmt *rows, struct db_history *h)
{
	const enum db_step step = sql_next(rows);

	if (step != DB_ROW)
		return step;
	h->id = sqlite3_column_int64(rows, 0);
	h->count = sqlite3_column_int64(rows, 1);
	h->name = sql_get_text(rows, 2);
	h->date = sql_get_text(rows, 3);
	return DB_ROW;
}

sqlite3_stmt *db_removed(sqlite3 *db)
{
	return sql_start(db, "SELECT id, removed_at, title, artist, path FROM trash ORDER BY removed_at DESC, id DESC");
}

enum db_step db_next_removed(sqlite3_stmt *rows, struct db_removed *r)
{
	const enum db_step step = sql_next(rows);

	if (step != DB_ROW)
		return step;
	r->id = sqlite3_column_int64(rows, 0);
	r->time = sqlite3_column_int64(rows, 1);
	r->title = sql_get_text(rows, 2);
	r->artist = sql_get_text(rows, 3);
	r->path = sql_get_text(rows, 4);
	return DB_ROW;
}

//
// Rows of whole numbers
//

sqlite3_stmt *db_numbers(sqlite3 *db, enum db_numbers list, int64_t id)
{
	switch (list) {
	case DB_PLAYLIST_TRACKS:
		return sql_start_with(db, "SELECT track_id FROM playlist_tracks WHERE playlist_id = " ID " ORDER BY seq", id);
	case DB_PLAYLISTS_WITH:
		return sql_start_with(db, "SELECT DISTINCT playlist_id FROM playlist_tracks WHERE track_id = " ID, id);
	case DB_HISTORY_TRACKS:
		return sql_start_with(db, "SELECT track_id FROM history_entries WHERE history_id = " ID " ORDER BY id", id);
	case DB_PLAYLIST_COUNTS:
		return sql_start(db, "SELECT playlist_id, COUNT(*) FROM playlist_tracks GROUP BY playlist_id");
	case DB_CUE_COUNTS:
		return sql_start(db, "SELECT track_id, SUM(kind = 1), SUM(kind = 0) FROM cues GROUP BY track_id");
	case DB_TRACK_TAGS:
		return sql_start(db, "SELECT track_id, tag_id FROM track_tags");
	case DB_TAG_LIST:
		return sql_start(db, "SELECT track_id FROM tag_list ORDER BY seq, track_id");
	case DB_MATCHES:
		return sql_start(db, "SELECT a, b FROM track_matches ORDER BY rowid");
	case DB_FILE_STAMPS:
		return sql_start(db, "SELECT track_id, size, mtime FROM media_stamps");
	case DB_PLACES:
		return sql_start_with(db, "SELECT p.playlist_id, (SELECT COUNT(*) FROM playlist_tracks q WHERE q.playlist_id = p.playlist_id AND q.seq < p.seq) "
			"FROM playlist_tracks p WHERE p.track_id = " ID, id);
	case DB_TAGS_OF:
		return sql_start_with(db, "SELECT tag_id FROM track_tags WHERE track_id = " ID, id);
	case DB_WITH_WAVE:
		return sql_start(db, "SELECT track_id FROM waves");
	case DB_WITH_VOCALS:
		return sql_start(db, "SELECT track_id FROM vocals");
	case DB_RENDERED:
		return sql_start(db, "SELECT CAST(SUBSTR(key, 9) AS INTEGER) FROM settings WHERE key GLOB 'edit_of_[0-9]*' OR key GLOB 'stem_of_[0-9]*'");
	case DB_STEMS:
		return sql_start(db, "SELECT CAST(SUBSTR(key, 9) AS INTEGER) FROM settings WHERE key GLOB 'stem_of_[0-9]*'");
	case DB_CENSOR_STATE:
		return sql_start_with(db, "SELECT enabled != 0, effect FROM active_censor_content WHERE track_id = " ID, id);
	case DB_SAMPLER_COUNTS:
		return sql_start(db, "SELECT sampler_id, COUNT(*) FROM sampler_list_tracks GROUP BY sampler_id UNION ALL SELECT -1, COUNT(*) FROM sampler_samples");
	case DB_SAMPLE_MODES:
		// The oldest one counts. With MIN(), SQLite takes the other columns from the same row.
		return sql_start(db, "SELECT track_id, mode, MIN(id) FROM sampler_samples WHERE track_id > 0 GROUP BY track_id");
	case DB_SAMPLE_MODE:
		return sql_start_with(db, "SELECT mode FROM sampler_samples WHERE track_id = " ID " ORDER BY id LIMIT 1", id);
	default:
		return NULL;
	}
}

enum db_step db_next_numbers(sqlite3_stmt *rows, int64_t *numbers, size_t count)
{
	const enum db_step step = sql_next(rows);

	// SQLite gives 0 for a column that is not there.
	for (size_t i = 0; step == DB_ROW && i < count; i++)
		numbers[i] = sqlite3_column_int64(rows, (int)i);
	return step;
}

//
// One value
//

// Takes the first column of the first row, and frees the list.
static bool take_value(sqlite3_stmt *rows, struct buf *out)
{
	bool found = sql_next(rows) == DB_ROW && !sql_is_null(rows, 0);

	if (found) {
		const struct text bytes = sql_get_bytes(rows, 0);

		buf_add(out, bytes.s, bytes.len);
		found = !out->failed;
	}
	db_end(rows);
	return found;
}

bool db_value(sqlite3 *db, enum db_value kind, int64_t track, struct buf *out)
{
	static const char *const sql[DB_VALUES] = {
		[DB_GRID] = "SELECT json FROM grids WHERE track_id = " ID,
		[DB_WAVE] = "SELECT data FROM waves WHERE track_id = " ID,
		[DB_VOCAL] = "SELECT data FROM vocals WHERE track_id = " ID,
		[DB_XML_EXTRA] = "SELECT json FROM xml_extra WHERE track_id = " ID,
		[DB_REMOVED] = "SELECT json FROM trash WHERE id = " ID,
	};

	return take_value(sql_start_with(db, sql[kind], track), out);
}

bool db_has_wave(sqlite3 *db, int64_t track)
{
	sqlite3_stmt *rows = sql_start_with(db, "SELECT 1 FROM waves WHERE track_id = " ID, track);
	const bool found = sql_next(rows) == DB_ROW;

	db_end(rows);
	return found;
}

bool db_peak(sqlite3 *db, int64_t track, double *peak)
{
	sqlite3_stmt *rows = sql_start_with(db, "SELECT peak FROM peaks WHERE track_id = " ID, track);
	const bool found = sql_next(rows) == DB_ROW;

	if (found)
		*peak = sqlite3_column_double(rows, 0);
	db_end(rows);
	return found;
}

bool db_setting(sqlite3 *db, struct text key, struct buf *out)
{
	return take_value(sql_start_with_text(db, "SELECT value FROM settings WHERE key = ?1", key), out);
}

sqlite3_stmt *db_previews(sqlite3 *db)
{
	return sql_start(db, "SELECT track_id, preview FROM waves");
}

enum db_step db_next_preview(sqlite3_stmt *rows, int64_t *track, struct text *bytes)
{
	const enum db_step step = sql_next(rows);

	if (step != DB_ROW)
		return step;
	*track = sqlite3_column_int64(rows, 0);
	*bytes = sql_get_bytes(rows, 1);
	return DB_ROW;
}
