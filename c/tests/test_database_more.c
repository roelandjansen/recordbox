// The samples of the sampler and their lists, the keys of two ways of analysis, censored parts and gains: in a
// library that db_open() makes.

#define _GNU_SOURCE

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include <sqlite3.h>

#include "../src/database_analysis.h"
#include "../src/database_file.h"
#include "../src/database_sampler.h"

static int failures;
static struct buf error;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)
#define COUNT(a) (sizeof(a) / sizeof((a)[0]))

static int64_t query(sqlite3 *db, const char *sql)
{
	sqlite3_stmt *s = NULL;
	int64_t n = -999;

	if (sqlite3_prepare_v2(db, sql, -1, &s, NULL) == SQLITE_OK && sqlite3_step(s) == SQLITE_ROW)
		n = sqlite3_column_int64(s, 0);
	sqlite3_finalize(s);
	return n;
}

static bool run(sqlite3 *db, const char *sql)
{
	return sqlite3_exec(db, sql, NULL, NULL, NULL) == SQLITE_OK;
}

static bool says(const char *part)
{
	bool found;

	buf_add(&error, "", 1);
	found = error.data && strstr((const char *)error.data, part);
	if (!found)
		printf("it says: %s\n", error.data ? (const char *)error.data : "");
	error.len = 0;
	return found;
}

static struct text of(const struct buf *b)
{
	return (struct text){ (const char *)b->data, b->len };
}

// Whether these are the numbers of a list, in this order.
static bool numbers_are(sqlite3 *db, enum db_numbers list, int64_t id, size_t columns, const int64_t *want, size_t count)
{
	sqlite3_stmt *rows = db_numbers(db, list, id);
	int64_t n[3];
	size_t at = 0;
	bool same = rows != NULL;

	while (same && db_next_numbers(rows, n, columns) == DB_ROW) {
		for (size_t i = 0; same && i < columns; i++)
			same = at < count && n[i] == want[at++];
	}
	db_end(rows);
	return same && at == count;
}

static void test_samples(sqlite3 *db)
{
	const struct db_sample kick = { .mode = DB_ONE_SHOT, .duration = 0.4, .path = TEXT("/s/kick.wav"), .name = TEXT("kick") };
	const struct db_sample loop = { .mode = DB_LOOP, .bpm = 12800, .track = 77, .duration = 3.75, .path = TEXT("/s/ü.wav"), .name = TEXT("Ein Ü") };
	const struct db_sample again = { .mode = DB_LOOP, .track = 77, .path = TEXT("/s/third.wav") };
	struct db_sample s;
	sqlite3_stmt *rows;
	int64_t a = 0;
	int64_t b = 0;
	int64_t c = 0;

	CHECK(db_add_sample(db, &kick, &a, &error) && a == 1 && db_add_sample(db, &loop, &b, &error) && b == 2);
	// One for a file.
	s = loop;
	s.path = kick.path;
	CHECK(db_add_sample(db, &s, &c, &error) && c == a && query(db, "SELECT COUNT(*) FROM sampler_samples") == 2);
	rows = db_samples(db);
	CHECK(db_next_sample(rows, &s) == DB_ROW && s.id == b && s.mode == DB_LOOP && s.bpm == 12800 && s.track == 77 && s.duration == 3.75 && s.place == 0);
	CHECK(text_equal(s.path, loop.path) && text_equal(s.name, loop.name));
	CHECK(db_next_sample(rows, &s) == DB_ROW && s.id == a && db_next_sample(rows, &s) == DB_END);
	db_end(rows);

	// The first that was made from a track counts.
	CHECK(db_add_sample(db, &again, &c, &error) && c == 3 && db_set_sample_modes(db, &b, 1, DB_NORMAL, &error));
	CHECK(numbers_are(db, DB_SAMPLE_MODES, 0, 2, (const int64_t[]){ 77, DB_NORMAL }, 2) && numbers_are(db, DB_SAMPLE_MODE, 77, 1, (const int64_t[]){ DB_NORMAL }, 1));
	CHECK(numbers_are(db, DB_SAMPLE_MODE, 78, 1, NULL, 0) && db_set_track_modes(db, (const int64_t[]){ 77, 78 }, 2, DB_LOOP, &error));
	CHECK(query(db, "SELECT COUNT(*) FROM sampler_samples WHERE mode = 1") == 2);

	// Only a loop without a BPM gets one.
	CHECK(db_set_sample_length(db, a, 1.5, 12000, &error) && db_set_sample_length(db, b, 2.5, 12000, &error) && db_set_sample_length(db, c, 3.5, 12000, &error));
	CHECK(query(db, "SELECT COUNT(*) FROM sampler_samples WHERE (id, duration, bpm100) IN (VALUES(1, 1.5, 0), (2, 2.5, 12800), (3, 3.5, 12000))") == 3);
}

static bool has_samples(sqlite3 *db, int64_t list, const int64_t *want, size_t count, int64_t *places)
{
	sqlite3_stmt *rows = db_samples_of(db, list);
	struct db_sample s;
	size_t n = 0;
	bool same = true;

	while (db_next_sample(rows, &s) == DB_ROW) {
		same = same && n < count && s.id == want[n];
		if (n < count)
			places[n] = s.place;
		n++;
	}
	db_end(rows);
	return same && n == count;
}

static void test_lists(sqlite3 *db)
{
	struct db_sampler_list l;
	struct buf name = { 0 };
	sqlite3_stmt *rows;
	int64_t folder = 0;
	int64_t kicks = 0;
	int64_t other = 0;
	int64_t places[4] = { 0 };

	CHECK(db_add_sampler_list(db, 0, TEXT("Drums"), 3, &folder, &error) && db_add_sampler_list(db, folder, TEXT("Kicks"), 2, &kicks, &error));
	CHECK(db_add_sampler_list(db, 0, TEXT("New"), 2, &other, &error));
	buf_add(&name, "x", 1);
	CHECK(db_free_list_name(db, folder, TEXT("New"), &name) && text_equal(of(&name), TEXT("xNew")));
	name.len = 0;
	CHECK(db_free_list_name(db, 0, TEXT("New"), &name) && text_equal(of(&name), TEXT("New(1)")) && db_rename_sampler_list(db, other, TEXT("New(1)"), &error));
	name.len = 0;
	CHECK(db_free_list_name(db, 0, TEXT("New"), &name) && text_equal(of(&name), TEXT("New")) && db_rename_sampler_list(db, other, TEXT("New"), &error));
	buf_free(&name);

	rows = db_sampler_lists(db);
	CHECK(db_next_sampler_list(rows, &l) == DB_ROW && l.id == folder && l.parent == 0 && l.seq == 0 && l.kind == 3 && text_equal(l.name, TEXT("Drums")));
	CHECK(db_next_sampler_list(rows, &l) == DB_ROW && l.id == other && l.seq == 1 && db_next_sampler_list(rows, &l) == DB_ROW);
	CHECK(l.id == kicks && l.parent == folder && l.seq == 0 && l.kind == 2 && db_next_sampler_list(rows, &l) == DB_END);
	db_end(rows);

	CHECK(db_add_to_sampler_list(db, kicks, (const int64_t[]){ 1, 2 }, 2, &error) && db_add_to_sampler_list(db, kicks, (const int64_t[]){ 2, 3 }, 2, &error));
	CHECK(db_add_to_sampler_list(db, other, (const int64_t[]){ 3 }, 1, &error) && db_is_in_sampler_list(db, kicks, 2) && !db_is_in_sampler_list(db, other, 2));
	CHECK(numbers_are(db, DB_SAMPLER_COUNTS, 0, 2, (const int64_t[]){ kicks, 4, other, 1, -1, 3 }, 6));
	CHECK(has_samples(db, kicks, (const int64_t[]){ 1, 2, 2, 3 }, 4, places));
	// Not those of another list.
	CHECK(db_remove_from_sampler_list(db, other, places, 4, &error) && db_remove_from_sampler_list(db, kicks, places + 1, 1, &error));
	CHECK(has_samples(db, kicks, (const int64_t[]){ 1, 2, 3 }, 3, places) && query(db, "SELECT SUM(track_no) * 100 + MAX(track_no) * 10 + COUNT(*) FROM sampler_list_tracks WHERE sampler_id = 2") == 633);
	CHECK(query(db, "SELECT track_no FROM sampler_list_tracks WHERE sampler_id = 3") == 1);

	// All or none.
	CHECK(run(db, "CREATE TRIGGER no BEFORE INSERT ON sampler_list_tracks WHEN NEW.content_id = 3 BEGIN SELECT RAISE(ABORT, 'forced'); END"));
	CHECK(!db_add_to_sampler_list(db, kicks, (const int64_t[]){ 1, 3 }, 2, &error) && says("forced") && has_samples(db, kicks, (const int64_t[]){ 1, 2, 3 }, 3, places));
	CHECK(run(db, "DROP TRIGGER no") && sqlite3_get_autocommit(db));

	// A folder goes with its lists, also when they are in each other; the samples stay.
	CHECK(run(db, "UPDATE sampler_lists SET parent_id = 2 WHERE id = 1") && db_delete_sampler_list(db, folder, &error));
	CHECK(query(db, "SELECT COUNT(*) FROM sampler_lists") == 1 && query(db, "SELECT COUNT(*) FROM sampler_list_tracks") == 1 && query(db, "SELECT COUNT(*) FROM sampler_samples") == 3);
}

static void test_packs(sqlite3 *db)
{
	char folder[] = "/tmp/recordbox-more-XXXXXX";
	char file[60];
	char link[60];
	struct text path = { file, 0 };
	struct buf json = { 0 };
	int64_t sample = 0;
	int64_t pack = 0;
	int64_t kit = 0;
	int64_t list = 0;
	FILE *f;

	CHECK(mkdtemp(folder));
	snprintf(file, sizeof(file), "%s/a.wav", folder);
	snprintf(link, sizeof(link), "%s/link.wav", folder);
	path.len = strlen(file);
	CHECK((f = fopen(file, "w")) && fputs("abc", f) >= 0 && fclose(f) == 0 && symlink(file, link) == 0);
	CHECK(db_add_sample(db, &(struct db_sample){ .path = path }, &sample, &error));
	CHECK(db_pack_grid(db, path, &json, &error) && json.len == 0);
	CHECK(db_set_pack_grid(db, sample, path, TEXT("{1}"), &error) && db_pack_grid(db, path, &json, &error) && text_equal(of(&json), TEXT("{1}")));
	json.len = 0;
	// A file that changed.
	CHECK((f = fopen(file, "a")) && fputs("d", f) >= 0 && fclose(f) == 0 && db_pack_grid(db, path, &json, &error) && json.len == 0);
	CHECK(db_set_pack_grid(db, sample, path, TEXT("{2}"), &error) && db_set_pack_grid(db, sample, path, (struct text){ 0 }, &error));
	CHECK(query(db, "SELECT COUNT(*) FROM sampler_pack_grids") == 0);
	CHECK(db_set_pack_grid(db, sample, (struct text){ link, strlen(link) }, TEXT("{3}"), &error) && query(db, "SELECT COUNT(*) FROM sampler_pack_grids") == 0);
	CHECK(unlink(link) == 0 && unlink(file) == 0 && rmdir(folder) == 0);

	CHECK(db_add_sampler_list(db, 0, TEXT("PACK"), 3, &pack, &error) && db_add_sampler_list(db, pack, TEXT("Kit"), 2, &kit, &error));
	CHECK(!db_pack_list(db, TEXT("/p"), &list) && db_set_pack_list(db, TEXT("/p"), pack, &error) && db_pack_list(db, TEXT("/p"), &list) && list == pack);
	CHECK(!db_list_of_pack(db, TEXT("PACK"), TEXT("Kit"), &list) && db_add_to_sampler_list(db, kit, &sample, 1, &error));
	CHECK(db_list_of_pack(db, TEXT("PACK"), TEXT("Kit"), &list) && list == kit && !db_list_of_pack(db, TEXT("Kit"), TEXT("Kit"), &list));
	CHECK(db_delete_sampler_list(db, pack, &error) && !db_pack_list(db, TEXT("/p"), &list));
	buf_free(&json);
}

static void test_keys(sqlite3 *db)
{
	struct db_keys k = { .track = 1, .standard = 3, .enhanced = 7, .sure = 0.75, .pitch = 14, .pitch_sure = 0.5, .applied = true };
	struct db_key_change changes[] = { { 1, 3, 7, false }, { 2, 3, 7, false }, { 3, 3, 7, false }, { 4, 3, 7, false }, { 5, 3, 7, false }, { 99, 3, 7, false } };
	struct db_keys r;
	sqlite3_stmt *rows;

	CHECK(run(db, "INSERT INTO tracks(id, path, key, key_manual, grid_locked, key_text) VALUES(1, 'a', 3, 0, 0, ''), (2, 'b', 3, 1, 0, ''), "
		"(3, 'c', 3, 0, 1, ''), (4, 'd', 3, 0, 0, '8A'), (5, 'e', 4, 0, 0, '')"));
	rows = db_keys(db, TEXT("net"));
	CHECK(rows && db_next_keys(rows, &r) == DB_END);
	db_end(rows);
	CHECK(!db_delete_keys(db, 1, &error) && says("no such table"));
	r = k;
	r.pitch_sure = (double)NAN;
	r.track = 2;
	CHECK(db_set_keys(db, &r, TEXT("net"), &error));
	rows = db_keys(db, TEXT("net"));
	CHECK(db_next_keys(rows, &r) == DB_ROW && r.track == 2 && r.pitch == -1 && isnan(r.pitch_sure) && db_next_keys(rows, &r) == DB_END);
	db_end(rows);
	CHECK(db_set_keys(db, &k, TEXT("net"), &error) && !db_set_keys(db, &(struct db_keys){ .track = 99 }, TEXT("net"), &error) && says("FOREIGN KEY"));
	rows = db_keys(db, TEXT("net"));
	CHECK(db_next_keys(rows, &r) == DB_ROW && r.track == 1 && r.standard == 3 && r.enhanced == 7 && r.sure == 0.75 && r.pitch == 14 && r.pitch_sure == 0.5 && r.applied);
	CHECK(db_next_keys(rows, &r) == DB_ROW && r.track == 2 && r.pitch == -1 && isnan(r.pitch_sure) && db_next_keys(rows, &r) == DB_END);
	db_end(rows);
	rows = db_keys(db, TEXT("older"));
	CHECK(db_next_keys(rows, &r) == DB_END);
	db_end(rows);
	// Without the check at 12 pitches, what an older one found goes.
	k.pitch_sure = (double)NAN;
	CHECK(db_set_keys(db, &k, TEXT("net"), &error) && query(db, "SELECT COUNT(*) FROM key_nn_pitch") == 0);
	CHECK(db_delete_keys(db, 1, &error) && query(db, "SELECT COUNT(*) FROM key_nn") == 1);

	CHECK(db_change_keys(db, changes, COUNT(changes), TEXT("{}"), &error) && changes[0].done && query(db, "SELECT COUNT(*) FROM settings WHERE key = 'prefs' AND value = '{}'") == 1);
	for (size_t i = 1; i < COUNT(changes); i++)
		CHECK(!changes[i].done);
	CHECK(query(db, "SELECT SUM(key) FROM tracks") == 20);
	CHECK(run(db, "CREATE TRIGGER no BEFORE INSERT ON settings BEGIN SELECT RAISE(ABORT, 'forced'); END"));
	changes[0] = (struct db_key_change){ 1, 7, 3, false };
	CHECK(!db_change_keys(db, changes, 1, TEXT("x"), &error) && says("forced") && query(db, "SELECT SUM(key) FROM tracks") == 20);
	CHECK(db_change_keys(db, changes, 1, (struct text){ 0 }, &error) && query(db, "SELECT SUM(key) FROM tracks") == 16 && run(db, "DROP TRIGGER no"));
}

static void test_censor(sqlite3 *db)
{
	struct db_censor c = { .start = 5000.5, .end = 6000, .beats = TEXT("1/2,1") };
	sqlite3_stmt *rows;
	int64_t a = 0;
	int64_t b = 0;

	CHECK(db_add_censor(db, 1, &c, &a, &error));
	c.start = 100;
	c.end = 200;
	CHECK(db_add_censor(db, 1, &c, &b, &error) && a != b && db_add_censor(db, 2, &c, &(int64_t){ 0 }, &error));
	c = (struct db_censor){ .id = b, .start = 150, .end = 250, .beats = TEXT("1") };
	CHECK(db_change_censor(db, &c, &error));
	rows = db_censors(db, 1);
	CHECK(db_next_censor(rows, &c) == DB_ROW && c.id == b && c.start == 150 && c.end == 250 && text_equal(c.beats, TEXT("1")));
	CHECK(db_next_censor(rows, &c) == DB_ROW && c.id == a && c.start == 5000.5 && text_equal(c.beats, TEXT("1/2,1")) && db_next_censor(rows, &c) == DB_END);
	db_end(rows);
	CHECK(db_delete_censor(db, a, &error) && query(db, "SELECT COUNT(*) FROM active_censor") == 2);
	CHECK(numbers_are(db, DB_CENSOR_STATE, 1, 2, NULL, 0) && db_set_censor_state(db, 1, true, 2, &error) && numbers_are(db, DB_CENSOR_STATE, 1, 2, (const int64_t[]){ 1, 2 }, 2));
	CHECK(db_set_censor_state(db, 1, false, 3, &error) && numbers_are(db, DB_CENSOR_STATE, 1, 2, (const int64_t[]){ 0, 3 }, 2));
}

static void test_gains(sqlite3 *db)
{
	CHECK(run(db, "UPDATE tracks SET gain_db = id, analyzed = id < 4; UPDATE tracks SET gain_db = NULL WHERE id = 3"));
	CHECK(run(db, "INSERT INTO trash(track_id, path, title, artist, removed_at, json) VALUES"
		"(7, '', '', '', 0, '{\"track\":{\"gain_db\":1.5,\"analyzed\":1},\"x\":[1,2]}'), (8, '', '', '', 0, '{\"track\":{\"gain_db\":1.5,\"analyzed\":0}}'),"
		"(9, '', '', '', 0, '{\"track\":{\"gain_db\":null,\"analyzed\":1}}')"));
	CHECK(db_add_to_gains(db, -2, &error) && query(db, "SELECT COUNT(*) FROM tracks WHERE (id, gain_db) IN (VALUES(1, -1.0), (2, 0.0), (4, 4.0), (5, 5.0))") == 4);
	CHECK(query(db, "SELECT COUNT(*) FROM tracks WHERE gain_db IS NULL") == 1);
	CHECK(query(db, "SELECT COUNT(*) FROM trash WHERE json IN ('{\"track\":{\"gain_db\":-0.5,\"analyzed\":1},\"x\":[1,2]}', '{\"track\":{\"gain_db\":1.5,\"analyzed\":0}}',"
		"'{\"track\":{\"gain_db\":null,\"analyzed\":1}}')") == 3);
	// All or none.
	CHECK(run(db, "UPDATE trash SET json = 'broken' WHERE track_id = 9") && !db_add_to_gains(db, -2, &error) && says("JSON") && query(db, "SELECT gain_db FROM tracks WHERE id = 1") == -1);
}

static void test_numbers(sqlite3 *db)
{
	CHECK(run(db, "INSERT INTO settings VALUES('edit_of_12', '3'), ('stem_of_14', '3:vocal'), ('edit_of_x', ''), ('edit_of_', '')"));
	CHECK(run(db, "INSERT INTO waves VALUES(2, x'00', x''), (4, x'00', x''); INSERT INTO vocals VALUES(4, x'')"));
	CHECK(numbers_are(db, DB_RENDERED, 0, 1, (const int64_t[]){ 12, 14 }, 2) && numbers_are(db, DB_STEMS, 0, 1, (const int64_t[]){ 14 }, 1));
	CHECK(numbers_are(db, DB_WITH_WAVE, 0, 1, (const int64_t[]){ 2, 4 }, 2) && numbers_are(db, DB_WITH_VOCALS, 0, 1, (const int64_t[]){ 4 }, 1));
}

int main(void)
{
	sqlite3 *db;

	CHECK(db_open(TEXT(":memory:"), &db, &error));
	test_samples(db);
	test_lists(db);
	test_packs(db);
	test_keys(db);
	test_censor(db);
	test_gains(db);
	test_numbers(db);
	CHECK(sqlite3_get_autocommit(db) && error.len == 0);
	db_close(db);
	buf_free(&error);
	printf("%s (samples, keys and censored parts)\n", failures ? "failed" : "ok");
	return failures != 0;
}
