#include "database_trash.h"

#include <math.h>
#include <string.h>

#include <sqlite3.h>

#include "database_analysis.h"
#include "database_statement.h"
#include "database_write.h"
#include "json.h"
#include "stored.h"

// The names of the texts of a track, in the order of enum db_track_text.
static const char *const text_names[DB_TRACK_TEXTS] = {
	"path", "title", "artist", "album", "album_artist", "genre", "label", "remixer", "original_artist", "composer", "lyricist",
	"mix_name", "comment", "grouping", "message", "release_date", "file_type", "date_added", "date_created", "artwork", "key_text",
};

static void add(struct buf *out, const char *s)
{
	buf_add(out, s, strlen(s));
}

static bool say(struct buf *error, const char *text)
{
	if (error)
		add(error, text);
	return false;
}

//
// Writing
//

// Begins a field, with a comma when it is not the first.
static void name(struct buf *out, const char *s)
{
	if (out->len && out->data[out->len - 1] != '{')
		add(out, ",");
	add(out, "\"");
	add(out, s);
	add(out, "\":");
}

static void write_whole(struct buf *out, const char *s, int64_t n)
{
	name(out, s);
	json_write_whole(out, n);
}

static void write_number(struct buf *out, const char *s, double n)
{
	name(out, s);
	json_write_number(out, n);
}

static void write_bool(struct buf *out, const char *s, bool on)
{
	name(out, s);
	json_write_bool(out, on);
}

static void write_text(struct buf *out, const char *s, struct text t)
{
	name(out, s);
	json_write_text(out, t);
}

static void write_track(struct buf *out, const struct db_track *t)
{
	add(out, "{");
	write_whole(out, "id", t->id);
	for (size_t i = 0; i < DB_TRACK_TEXTS; i++)
		write_text(out, text_names[i], t->texts[i]);
	write_whole(out, "year", t->year);
	write_whole(out, "track_no", t->track_no);
	write_whole(out, "disc_no", t->disc_no);
	write_number(out, "duration", t->duration);
	write_whole(out, "sample_rate", t->sample_rate);
	write_whole(out, "bitrate", t->bitrate);
	write_whole(out, "bit_depth", t->bit_depth);
	write_whole(out, "file_size", t->file_size);
	write_number(out, "bpm", t->bpm);
	write_whole(out, "key", t->key);
	write_whole(out, "rating", t->rating);
	write_whole(out, "color", t->color);
	write_whole(out, "play_count", t->play_count);
	write_whole(out, "analyzed", t->analyzed);
	write_bool(out, "grid_locked", t->grid_locked);
	write_bool(out, "autoload_hotcue", t->autoload);
	name(out, "gain_db");
	json_write_float(out, (float)t->gain);
	// (Older versions of this app read these files too, and need it.)
	write_bool(out, "missing", false);
	write_whole(out, "raw_samples", t->raw_samples);
	write_bool(out, "key_manual", t->key_manual);
	add(out, "}");
}

static bool write_cues(struct buf *out, sqlite3 *db, int64_t track)
{
	sqlite3_stmt *rows = db_cues(db, track);
	struct db_cue c;
	enum db_step step;
	const char *before = "{";

	name(out, "cues");
	add(out, "[");
	while ((step = db_next_cue(rows, &c)) == DB_ROW) {
		add(out, before);
		before = ",{";
		write_whole(out, "id", c.id);
		write_whole(out, "track_id", c.track);
		write_text(out, "kind", c.hot ? TEXT("Hot") : TEXT("Memory"));
		write_whole(out, "slot", c.slot);
		write_number(out, "start", c.start);
		write_number(out, "end", c.end);
		write_whole(out, "color", c.color);
		write_text(out, "comment", c.comment);
		write_bool(out, "active_loop", c.active_loop);
		add(out, "}");
	}
	db_end(rows);
	add(out, "]");
	return step == DB_END;
}

// A list with a number for each row, or with a list for each row of more than one.
static bool write_rows(struct buf *out, const char *s, sqlite3_stmt *rows, size_t columns)
{
	int64_t n[3];
	enum db_step step;
	const char *before = "";

	name(out, s);
	add(out, "[");
	while ((step = db_next_numbers(rows, n, columns)) == DB_ROW) {
		add(out, before);
		before = ",";
		for (size_t i = 0; i < columns; i++) {
			add(out, i ? "," : columns > 1 ? "[" : "");
			json_write_whole(out, n[i]);
		}
		if (columns > 1)
			add(out, "]");
	}
	db_end(rows);
	add(out, "]");
	return step == DB_END;
}

// A value that is JSON itself, if there is one that can be read.
static void write_json(struct buf *out, const char *s, sqlite3 *db, enum db_value kind, int64_t track)
{
	struct buf json = { 0 };

	if (db_value(db, kind, track, &json) && json.len) {
		struct json in = { json.data, json.data + json.len };

		if (json_skip(&in) && json_end(&in)) {
			name(out, s);
			buf_add(out, json.data, json.len);
		}
	}
	out->failed = out->failed || json.failed;
	buf_free(&json);
}

// In the form that is not shorter: older versions of this app read only that here.
static void write_grid(struct buf *out, sqlite3 *db, int64_t track)
{
	struct buf json = { 0 };
	struct stored_grid grid = { 0 };

	if (db_value(db, DB_GRID, track, &json) && stored_read_grid((struct text){ (const char *)json.data, json.len }, &grid)) {
		name(out, "grid");
		stored_write_grid(out, &grid, true);
	}
	out->failed = out->failed || json.failed || grid.memory.failed;
	stored_free_grid(&grid);
	buf_free(&json);
}

static void write_vocal(struct buf *out, sqlite3 *db, int64_t track)
{
	struct buf levels = { 0 };

	if (db_value(db, DB_VOCAL, track, &levels)) {
		name(out, "vocal");
		add(out, "[");
		for (size_t i = 0; i < levels.len; i++) {
			if (i)
				add(out, ",");
			json_write_whole(out, levels.data[i]);
		}
		add(out, "]");
	}
	out->failed = out->failed || levels.failed;
	buf_free(&levels);
}

static bool write_keys(struct buf *out, sqlite3 *db, int64_t track)
{
	struct db_keys k;
	struct buf network = { 0 };
	const enum db_step step = db_keys_of(db, track, &k, &network);

	if (step == DB_ROW) {
		name(out, "keys");
		add(out, "{");
		write_text(out, "network", (struct text){ (const char *)network.data, network.len });
		write_whole(out, "standard", k.standard);
		write_whole(out, "enhanced", k.enhanced);
		write_number(out, "sure", k.sure);
		write_whole(out, "pitch", k.pitch);
		write_number(out, "pitch_sure", k.pitch_sure);
		write_bool(out, "applied", k.applied);
		add(out, "}");
	}
	out->failed = out->failed || network.failed;
	buf_free(&network);
	return step != DB_ERROR;
}

// All but the track itself.
static bool write_rest(struct buf *out, sqlite3 *db, int64_t track)
{
	sqlite3_stmt *stamp = sql_start_with(db, "SELECT size, mtime FROM media_stamps WHERE track_id = ?1", track);
	int64_t n[2];
	double peak;
	enum db_step step = db_next_numbers(stamp, n, 2);

	db_end(stamp);
	if (step == DB_ROW) {
		name(out, "stamp");
		add(out, "[");
		json_write_whole(out, n[0]);
		add(out, ",");
		json_write_whole(out, n[1]);
		add(out, "]");
	}
	if (db_peak(db, track, &peak)) {
		name(out, "peak");
		json_write_float(out, (float)peak);
	}
	write_grid(out, db, track);
	write_json(out, "xml_extra", db, DB_XML_EXTRA, track);
	write_vocal(out, db, track);
	return step != DB_ERROR && write_cues(out, db, track)
		&& write_rows(out, "playlists", db_numbers(db, DB_PLACES, track), 2)
		&& write_rows(out, "tags", db_numbers(db, DB_TAGS_OF, track), 1)
		&& write_rows(out, "matches", sql_start_with(db, "SELECT CASE a WHEN ?1 THEN b ELSE a END FROM track_matches WHERE a = ?1 OR b = ?1 ORDER BY 1", track), 1)
		&& write_rows(out, "histories", sql_start_with(db, "SELECT id, history_id, played_at FROM history_entries WHERE track_id = ?1 ORDER BY id", track), 3)
		&& write_keys(out, db, track);
}

//
// Removing
//

static struct text title_of(const struct db_track *t)
{
	const struct text file = text_file_name(t->texts[DB_PATH]);
	const struct text extension = text_extension(file);

	if (!text_blank(t->texts[DB_TITLE]))
		return t->texts[DB_TITLE];
	return (struct text){ file.s, extension.s ? file.len - extension.len - 1 : file.len };
}

static bool keep(sqlite3 *db, const struct db_track *t, int64_t time, struct text json, struct buf *error)
{
	sqlite3_stmt *s = sql_prepare(db, "INSERT INTO trash(track_id, path, title, artist, removed_at, json, wave, preview) VALUES(?1, ?2, ?3, ?4, ?5, ?6, "
		"(SELECT data FROM waves WHERE track_id = ?1), (SELECT preview FROM waves WHERE track_id = ?1))");

	return sql_run(db, s, s && sql_bind_number(s, 1, t->id) && sql_bind_text(s, 2, t->texts[DB_PATH])
		&& sql_bind_text(s, 3, title_of(t)) && sql_bind_text(s, 4, t->texts[DB_ARTIST]) && sql_bind_number(s, 5, time) && sql_bind_text(s, 6, json), error);
}

static bool remove_track(sqlite3 *db, int64_t track, int64_t time, struct buf *error)
{
	sqlite3_stmt *rows = db_track(db, track);
	struct buf json = { 0 };
	struct db_track t;
	const enum db_step step = db_next_track(rows, &t);
	bool done = sql_ok(db, step != DB_ERROR, error);

	if (step == DB_ROW) {
		add(&json, "{");
		name(&json, "track");
		write_track(&json, &t);
		done = sql_ok(db, write_rest(&json, db, track), error);
		add(&json, "}");
		if (done && json.failed)
			done = say(error, "out of memory");
		done = done && keep(db, &t, time, (struct text){ (const char *)json.data, json.len }, error);
	}
	db_end(rows);
	buf_free(&json);
	return done && (step != DB_ROW || db_delete_track(db, track, error));
}

bool db_remove_track(sqlite3 *db, int64_t track, int64_t time, struct buf *error)
{
	bool own;

	return sql_begin(db, &own, error) && sql_finish(db, own, remove_track(db, track, time, error), error);
}

//
// Reading
//

struct reader {
	struct db_track track;
	struct buf texts;				// of all that is read
	struct buf cues;				// struct db_cue
	struct buf vocal;
	struct text grid;				// JSON
	struct text xml_extra;			// JSON
	struct db_keys keys;
	struct text network;
	int64_t stamp[2];
	float peak;
	//
	// Whole numbers
	//
	struct buf playlists;			// playlist, place
	struct buf tags;
	struct buf matches;
	struct buf histories;			// entry, history, time
	//
	// What there was
	//
	bool has_track;
	bool has_vocal;
	bool has_peak;
	bool has_stamp;
	bool has_keys;
};

// Behind the other texts, for which there is room.
static bool read_text(struct json *in, struct buf *texts, struct text *out)
{
	const size_t from = texts->len;

	if (!json_text(in, texts) || texts->failed)
		return false;
	*out = (struct text){ (const char *)texts->data + from, texts->len - from };
	return true;
}

static bool is(struct text t, const char *s)
{
	return t.len == strlen(s) && memcmp(t.s, s, t.len) == 0;
}

static bool read_i32(struct json *in, int32_t *out)
{
	int64_t n;

	if (!json_whole(in, INT32_MIN, INT32_MAX, &n))
		return false;
	*out = (int32_t)n;
	return true;
}

static bool read_u32(struct json *in, uint32_t *out)
{
	int64_t n;

	if (!json_whole(in, 0, UINT32_MAX, &n))
		return false;
	*out = (uint32_t)n;
	return true;
}

static bool read_u8(struct json *in, uint8_t *out)
{
	int64_t n;

	if (!json_whole(in, 0, UINT8_MAX, &n))
		return false;
	*out = (uint8_t)n;
	return true;
}

// `none` stands for null.
static bool read_number(struct json *in, double none, double *out)
{
	*out = none;
	return json_null(in) || json_number(in, out);
}

static bool read_gain(struct json *in, double *out)
{
	float gain = NAN;

	if (!json_null(in) && !json_float(in, &gain))
		return false;
	*out = (double)gain;
	return true;
}

static bool track_field(void *context, struct text field, struct json *in)
{
	struct reader *r = context;
	struct db_track *t = &r->track;

	for (size_t i = 0; i < DB_TRACK_TEXTS; i++) {
		if (is(field, text_names[i]))
			return read_text(in, &r->texts, &t->texts[i]);
	}
	if (is(field, "id"))
		return json_whole(in, INT64_MIN, INT64_MAX, &t->id);
	if (is(field, "year"))
		return read_i32(in, &t->year);
	if (is(field, "track_no"))
		return read_i32(in, &t->track_no);
	if (is(field, "disc_no"))
		return read_i32(in, &t->disc_no);
	if (is(field, "duration"))
		return read_number(in, 0, &t->duration);
	if (is(field, "sample_rate"))
		return read_u32(in, &t->sample_rate);
	if (is(field, "bitrate"))
		return read_u32(in, &t->bitrate);
	if (is(field, "bit_depth"))
		return read_u32(in, &t->bit_depth);
	if (is(field, "file_size"))
		return json_whole(in, 0, INT64_MAX, &t->file_size);
	if (is(field, "bpm"))
		return read_number(in, 0, &t->bpm);
	if (is(field, "key"))
		return read_i32(in, &t->key);
	if (is(field, "rating"))
		return read_u8(in, &t->rating);
	if (is(field, "color"))
		return read_u8(in, &t->color);
	if (is(field, "play_count"))
		return read_u32(in, &t->play_count);
	if (is(field, "analyzed"))
		return read_u8(in, &t->analyzed);
	if (is(field, "grid_locked"))
		return json_bool(in, &t->grid_locked);
	if (is(field, "autoload_hotcue"))
		return json_bool(in, &t->autoload);
	if (is(field, "gain_db"))
		return read_gain(in, &t->gain);
	if (is(field, "raw_samples"))
		return json_whole(in, 0, INT64_MAX, &t->raw_samples);
	if (is(field, "key_manual"))
		return json_bool(in, &t->key_manual);
	return json_skip(in);
}

struct cue_reader {
	struct db_cue cue;
	struct buf *texts;
	bool start;
};

static bool cue_field(void *context, struct text field, struct json *in)
{
	struct cue_reader *r = context;
	struct db_cue *c = &r->cue;
	struct text kind;

	if (is(field, "kind")) {
		if (!read_text(in, r->texts, &kind))
			return false;
		c->hot = is(kind, "Hot");
		return c->hot || is(kind, "Memory");
	}
	if (is(field, "slot"))
		return read_i32(in, &c->slot);
	if (is(field, "start"))
		return r->start = json_number(in, &c->start);
	if (is(field, "end"))
		return read_number(in, (double)NAN, &c->end);
	if (is(field, "color"))
		return read_u8(in, &c->color);
	if (is(field, "comment"))
		return read_text(in, r->texts, &c->comment);
	if (is(field, "active_loop"))
		return json_bool(in, &c->active_loop);
	return json_skip(in);
}

static bool read_cue(void *context, struct json *in)
{
	struct reader *r = context;
	struct cue_reader c = { .cue = { .end = (double)NAN }, .texts = &r->texts };

	if (!json_object(in, cue_field, &c) || !c.start)
		return false;
	buf_add(&r->cues, &c.cue, sizeof(c.cue));
	return true;
}

static bool keys_field(void *context, struct text field, struct json *in)
{
	struct reader *r = context;

	if (is(field, "network"))
		return read_text(in, &r->texts, &r->network);
	if (is(field, "standard"))
		return read_i32(in, &r->keys.standard);
	if (is(field, "enhanced"))
		return read_i32(in, &r->keys.enhanced);
	if (is(field, "sure"))
		return read_number(in, 0, &r->keys.sure);
	if (is(field, "pitch"))
		return read_i32(in, &r->keys.pitch);
	if (is(field, "pitch_sure"))
		return read_number(in, (double)NAN, &r->keys.pitch_sure);
	if (is(field, "applied"))
		return json_bool(in, &r->keys.applied);
	return json_skip(in);
}

static bool read_level(void *context, struct json *in)
{
	uint8_t level;

	if (!read_u8(in, &level))
		return false;
	buf_add_u8(context, level);
	return true;
}

static bool read_one(void *context, struct json *in)
{
	int64_t n;

	if (!json_whole(in, INT64_MIN, INT64_MAX, &n))
		return false;
	buf_add(context, &n, sizeof(n));
	return true;
}

static bool read_list(struct json *in, int64_t *n, size_t count)
{
	for (size_t i = 0; i < count; i++) {
		if (!json_take(in, i ? ',' : '[') || !json_whole(in, INT64_MIN, INT64_MAX, &n[i]))
			return false;
	}
	return json_take(in, ']');
}

static bool read_two(void *context, struct json *in)
{
	int64_t n[2];

	if (!read_list(in, n, 2))
		return false;
	buf_add(context, n, sizeof(n));
	return true;
}

static bool read_three(void *context, struct json *in)
{
	int64_t n[3];

	if (!read_list(in, n, 3))
		return false;
	buf_add(context, n, sizeof(n));
	return true;
}

static bool read_json(struct json *in, struct text *out)
{
	const uint8_t *from = in->at;

	if (!json_skip(in))
		return false;
	*out = (struct text){ (const char *)from, (size_t)(in->at - from) };
	if (is(*out, "null"))
		*out = (struct text){ 0 };
	return true;
}

static bool field_of(void *context, struct text field, struct json *in)
{
	struct reader *r = context;

	if (is(field, "track"))
		return r->has_track = json_object(in, track_field, r);
	if (is(field, "cues"))
		return json_list(in, read_cue, r);
	if (is(field, "grid"))
		return read_json(in, &r->grid);
	if (is(field, "xml_extra"))
		return read_json(in, &r->xml_extra);
	if (is(field, "playlists"))
		return json_list(in, read_two, &r->playlists);
	if (is(field, "tags"))
		return json_list(in, read_one, &r->tags);
	if (is(field, "matches"))
		return json_list(in, read_one, &r->matches);
	if (is(field, "histories"))
		return json_list(in, read_three, &r->histories);
	if (is(field, "vocal"))
		return json_null(in) || (r->has_vocal = json_list(in, read_level, &r->vocal));
	if (is(field, "peak"))
		return json_null(in) || (r->has_peak = json_float(in, &r->peak));
	if (is(field, "stamp"))
		return json_null(in) || (r->has_stamp = read_list(in, r->stamp, 2));
	if (is(field, "keys"))
		return json_null(in) || (r->has_keys = json_object(in, keys_field, r));
	return json_skip(in);
}

static bool read_all(struct reader *r, struct text json)
{
	struct json in = { (const uint8_t *)json.s, (const uint8_t *)json.s + json.len };

	// (A track is never without a file.) The texts are never longer than the JSON: so they stay where they are.
	return json.len && buf_reserve(&r->texts, json.len) && json_object(&in, field_of, r) && json_end(&in) && r->has_track && r->track.texts[DB_PATH].len;
}

//
// Putting back
//

static const int64_t *list_of(const struct buf *b)
{
	return (const int64_t *)(const void *)b->data;
}

// Runs a statement with the track, and the numbers of each row in `list`.
static bool run_rows(sqlite3 *db, const char *sql, int64_t track, const struct buf *list, size_t columns, struct buf *error)
{
	const size_t count = list->len / sizeof(int64_t);
	bool done = true;

	for (size_t i = 0; done && i < count; i += columns) {
		int64_t n[4] = { track };

		memcpy(&n[1], &list_of(list)[i], columns * sizeof(n[0]));
		done = sql_run_numbers(db, sql, n, (int)columns + 1, error);
	}
	return done;
}

// Behind `place` tracks of a playlist, if that is still there.
static bool put_in_playlist(sqlite3 *db, int64_t track, int64_t playlist, int64_t place, struct buf *error)
{
	sqlite3_stmt *rows = sql_start_with(db, "SELECT 1 FROM playlists WHERE id = ?1", playlist);
	struct buf tracks = { 0 };
	int64_t n;
	enum db_step step = db_next_numbers(rows, &n, 1);
	bool put = false;
	bool done;

	db_end(rows);
	if (step != DB_ROW)
		return sql_ok(db, step == DB_END, error);
	rows = db_numbers(db, DB_PLAYLIST_TRACKS, playlist);
	for (int64_t i = 0; (step = db_next_numbers(rows, &n, 1)) == DB_ROW; i++) {
		if (i == place) {
			buf_add(&tracks, &track, sizeof(track));
			put = true;
		}
		buf_add(&tracks, &n, sizeof(n));
	}
	db_end(rows);
	if (!put)
		buf_add(&tracks, &track, sizeof(track));
	done = sql_ok(db, step == DB_END, error);
	if (done && tracks.failed)
		done = say(error, "out of memory");
	done = done && db_set_playlist_tracks(db, playlist, list_of(&tracks), tracks.len / sizeof(track), error);
	buf_free(&tracks);
	return done;
}

static bool put_in_playlists(sqlite3 *db, int64_t track, const struct buf *list, struct buf *error)
{
	for (size_t i = 0; i + 1 < list->len / sizeof(int64_t); i += 2) {
		if (!put_in_playlist(db, track, list_of(list)[i], list_of(list)[i + 1], error))
			return false;
	}
	return true;
}

static bool has_track(sqlite3 *db, int64_t id)
{
	sqlite3_stmt *rows = sql_start_with(db, "SELECT 1 FROM tracks WHERE id = ?1", id);
	const bool has = sql_next(rows) == DB_ROW;

	db_end(rows);
	return has;
}

// Whether nothing was kept of the XML: then the library has no row for it.
static bool something_field(void *context, struct text field, struct json *in)
{
	struct text t;

	if (!read_json(in, &t))
		return false;
	if (!is(field, "grid_fp") && !is(field, "cues_fp") && t.s && !is(t, "[]") && !is(t, "\"\""))
		*(bool *)context = true;
	return true;
}

static bool set_xml_extra(sqlite3 *db, int64_t track, struct text json, struct buf *error)
{
	struct json in = { (const uint8_t *)json.s, (const uint8_t *)json.s + json.len };
	bool something = false;

	if (!json.s || (json_object(&in, something_field, &something) && !something))
		return true;
	return db_set_value(db, DB_XML_EXTRA, track, json, error);
}

static bool set_grid(sqlite3 *db, int64_t track, struct text json, struct buf *error)
{
	struct stored_grid grid = { 0 };
	struct buf out = { 0 };
	bool done = true;

	if (json.s && !stored_read_grid(json, &grid)) {
		done = say(error, "the beat grid of the removed track can not be read");
	} else if (json.s) {
		stored_write_grid(&out, &grid, false);
		done = out.failed ? say(error, "out of memory") : db_set_value(db, DB_GRID, track, (struct text){ (const char *)out.data, out.len }, error);
	}
	stored_free_grid(&grid);
	buf_free(&out);
	return done;
}

static bool put_back(sqlite3 *db, const struct reader *r, int64_t removed, int64_t *track, struct buf *error)
{
	struct db_keys keys = r->keys;
	int64_t id;

	if (!db_add_track(db, &r->track, &id, error))
		return false;
	if (r->track.id > 0 && id != r->track.id && !has_track(db, r->track.id)) {
		if (!db_change_track_id(db, id, r->track.id, error))
			return false;
		id = r->track.id;
	}
	*track = id;
	keys.track = id;
	// Each only when what it belongs to is still there. A place in a history is its id, if nothing else got that.
	return db_replace_cues(db, id, (const struct db_cue *)(const void *)r->cues.data, r->cues.len / sizeof(struct db_cue), error)
		&& set_grid(db, id, r->grid, error)
		&& set_xml_extra(db, id, r->xml_extra, error)
		&& (!r->has_vocal || db_set_value(db, DB_VOCAL, id, (struct text){ r->vocal.data ? (const char *)r->vocal.data : "", r->vocal.len }, error))
		&& (!r->has_peak || db_set_peak(db, id, (double)r->peak, error))
		&& (!r->has_stamp || db_set_file_stamp(db, id, r->stamp[0], r->stamp[1], error))
		&& (!r->has_keys || db_set_keys(db, &keys, r->network, error))
		&& sql_run_two(db, "INSERT OR REPLACE INTO waves(track_id, data, preview) "
			"SELECT ?1, wave, preview FROM trash WHERE id = ?2 AND wave IS NOT NULL AND preview IS NOT NULL", id, removed, error)
		&& run_rows(db, "INSERT OR IGNORE INTO track_tags(track_id, tag_id) SELECT ?1, id FROM mytags WHERE id = ?2", id, &r->tags, 1, error)
		&& run_rows(db, "INSERT OR IGNORE INTO track_matches(a, b) SELECT MIN(?1, id), MAX(?1, id) FROM tracks WHERE id = ?2 AND id <> ?1", id, &r->matches, 1, error)
		&& run_rows(db, "INSERT INTO history_entries(id, history_id, track_id, played_at) "
			"SELECT CASE WHEN EXISTS(SELECT 1 FROM history_entries WHERE id = ?2) THEN NULL ELSE ?2 END, h.id, ?1, ?4 FROM histories h WHERE h.id = ?3", id, &r->histories, 3, error)
		&& put_in_playlists(db, id, &r->playlists, error)
		&& db_delete_removed(db, removed, error);
}

static bool restore(sqlite3 *db, int64_t removed, int64_t *track, struct buf *error)
{
	struct reader r = { .track = { .key = -1, .autoload = true }, .keys = { .pitch = -1, .pitch_sure = (double)NAN } };
	struct buf json = { 0 };
	int64_t other;
	bool done;

	*track = 0;
	if (!db_value(db, DB_REMOVED, removed, &json))
		done = say(error, "the removed track is not there");
	else if (!read_all(&r, (struct text){ (const char *)json.data, json.len }))
		done = say(error, "what was kept of the removed track can not be read");
	else if (r.cues.failed || r.vocal.failed || r.playlists.failed || r.tags.failed || r.matches.failed || r.histories.failed)
		done = say(error, "out of memory");
	else
		done = db_track_id(db, r.track.texts[DB_PATH], &other) || put_back(db, &r, removed, track, error);
	buf_free(&json);
	buf_free(&r.texts);
	buf_free(&r.cues);
	buf_free(&r.vocal);
	buf_free(&r.playlists);
	buf_free(&r.tags);
	buf_free(&r.matches);
	buf_free(&r.histories);
	return done;
}

bool db_restore_track(sqlite3 *db, int64_t removed, int64_t *track, struct buf *error)
{
	bool own;

	*track = 0;
	if (sql_begin(db, &own, error) && sql_finish(db, own, restore(db, removed, track, error), error))
		return true;
	*track = 0;
	return false;
}

//
// Forgetting
//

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
