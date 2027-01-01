// Copying the library of rekordbox, also while it changes, and reading one.

#define _GNU_SOURCE

#include <math.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include <sqlite3.h>

#include "../src/rekordbox.h"

static int failures;
static struct buf error;
static char from[] = "/tmp/recordbox-rb-XXXXXX";
static char to[] = "/tmp/recordbox-rb-XXXXXX";

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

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

static struct text of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

static const char *in(const char *folder, const char *name)
{
	static char path[2][80];
	static int next;

	next = !next;
	snprintf(path[next], sizeof(path[next]), "%s/%s", folder, name);
	return path[next];
}

static bool put(const char *folder, const char *name, const char *what)
{
	FILE *f = fopen(in(folder, name), "w");

	return f && fputs(what, f) >= 0 && fclose(f) == 0;
}

static bool has(const char *folder, const char *name, const char *what)
{
	char found[20] = "";
	FILE *f = fopen(in(folder, name), "r");

	if (!f)
		return false;
	found[fread(found, 1, sizeof(found) - 1, f)] = 0;
	fclose(f);
	return strcmp(found, what) == 0;
}

static atomic_int changes;
static atomic_bool stop;

// So large that copying it takes longer than a change.
static void *keep_changing(void *arg)
{
	const char *path = arg;

	for (int i = 0; !stop; i++) {
		if (truncate(path, 30000000 + i % 1000) != 0)
			break;
		changes++;
	}
	return NULL;
}

static void test_copy(void)
{
	struct stat s;
	pthread_t other;
	char log[80];

	CHECK(!rb_copy_library(of(from), of(to), &error) && says("could not read master.db: No such file"));
	CHECK(put(from, "master.db", "one") && put(from, "master.db-wal", "log") && put(from, "master.db-shm", "index") && put(to, "master.db-shm", "old"));
	CHECK(rb_copy_library(of(from), of(to), &error) && has(to, "master.db", "one") && has(to, "master.db-wal", "log") && access(in(to, "master.db-shm"), F_OK) != 0);
	CHECK(stat(in(to, "master.db"), &s) == 0 && (s.st_mode & 0777) == 0600);

	// The earlier copy goes, also its log; and the files of rekordbox stay when it is a link to them.
	CHECK(unlink(in(from, "master.db-wal")) == 0 && put(from, "master.db", "two") && unlink(in(to, "master.db")) == 0 && symlink(in(from, "master.db"), in(to, "master.db")) == 0);
	CHECK(rb_copy_library(of(from), of(to), NULL) && has(to, "master.db", "two") && access(in(to, "master.db-wal"), F_OK) != 0 && has(from, "master.db", "two"));
	CHECK(lstat(in(to, "master.db"), &s) == 0 && S_ISREG(s.st_mode));
	CHECK(!rb_copy_library(of(from), of(from), &error) && says("its own folder") && has(from, "master.db", "two") && has(from, "master.db-shm", "index"));
	CHECK(!rb_copy_library(of(from), of("/tmp/recordbox-none/x"), &error) && says("/tmp/recordbox-none/x: No such file"));
	CHECK(unlink(in(to, "master.db")) == 0 && mkdir(in(to, "master.db"), 0700) == 0);
	CHECK(!rb_copy_library(of(from), of(to), &error) && says("could not remove the earlier copy of master.db") && rmdir(in(to, "master.db")) == 0);

	CHECK(put(from, "master.db-wal", "log") && snprintf(log, sizeof(log), "%s", in(from, "master.db-wal")) > 0);
	CHECK(pthread_create(&other, NULL, keep_changing, log) == 0);
	while (changes < 2)
		sched_yield();
	CHECK(!rb_copy_library(of(from), of(to), &error) && says("kept changing"));
	stop = true;
	CHECK(pthread_join(other, NULL) == 0 && rb_copy_library(of(from), of(to), &error) && error.len == 0);
	for (int i = 0; i < 3; i++) {
		static const char *const names[] = { "master.db", "master.db-wal", "master.db-shm" };

		unlink(in(from, names[i]));
		unlink(in(to, names[i]));
	}
}

static bool run(sqlite3 *db, const char *sql)
{
	return sqlite3_exec(db, sql, NULL, NULL, NULL) == SQLITE_OK;
}

static void test_tracks(sqlite3 *db)
{
	struct rb_track t;
	sqlite3_stmt *rows;

	CHECK(!rb_tracks(db));
	CHECK(run(db, "CREATE TABLE djmdArtist(ID VARCHAR PRIMARY KEY, Name, rb_local_deleted); CREATE TABLE djmdAlbum(ID VARCHAR PRIMARY KEY, Name, rb_local_deleted);"
		"CREATE TABLE djmdGenre(ID VARCHAR PRIMARY KEY, Name, rb_local_deleted); CREATE TABLE djmdLabel(ID VARCHAR PRIMARY KEY, Name, rb_local_deleted);"
		"CREATE TABLE djmdKey(ID VARCHAR PRIMARY KEY, ScaleName, rb_local_deleted);"
		"INSERT INTO djmdArtist VALUES('1', 'A', 0), ('2', 'B', 0), ('3', 'gone', 1); INSERT INTO djmdAlbum VALUES('1', 'Album', 0);"
		"INSERT INTO djmdGenre VALUES('1', 'House', 0); INSERT INTO djmdLabel VALUES('1', 'Label', 0); INSERT INTO djmdKey VALUES('1', '8A', 0)"));

	// A version with few columns.
	CHECK(run(db, "CREATE TABLE djmdContent(ID VARCHAR, FolderPath, ArtistID VARCHAR, rb_local_deleted); INSERT INTO djmdContent VALUES('7', '/a.mp3', '1', 0), ('8', '/b.mp3', '1', 1)"));
	rows = rb_tracks(db);
	CHECK(rb_next_track(rows, &t) == DB_ROW && text_equal(t.id, TEXT("7")) && text_equal(t.path, TEXT("/a.mp3")) && text_equal(t.artist, TEXT("A")));
	CHECK(t.title.len == 0 && t.album.len == 0 && t.bpm == 0 && t.rating == 0 && t.autoload && rb_next_track(rows, &t) == DB_END);
	db_end(rows);

	CHECK(run(db, "DROP TABLE djmdContent; CREATE TABLE djmdContent(ID VARCHAR, FolderPath, Title, ArtistID VARCHAR, AlbumID VARCHAR, GenreID VARCHAR, LabelID VARCHAR, RemixerID VARCHAR,"
		"OrgArtistID VARCHAR, ComposerID VARCHAR, Lyricist, commnt, ReleaseDate, KeyID VARCHAR, StockDate, DateCreated, ImagePath, AnalysisDataPath, updated_at, AnalysisUpdated, FileSize, Length,"
		"BPM, ReleaseYear, TrackNo, DiscNo, SampleRate, BitRate, BitDepth, DJPlayCount, Rating, ColorID, HotCueAutoLoad, rb_local_deleted)"));
	CHECK(run(db, "INSERT INTO djmdContent VALUES('7', '/a', 'T', '1', '1', '1', '1', '2', '3', '9', 'L', 'C', '2020-01-02', '1', 's', 'd', '/i.jpg', '/a.DAT', 'u', 'w', 5000000000, 300,"
		"12850, 2020, 3, 1, 44100, 320, 16, 4, 9, -1, 'off', 0), ('8', '/b', NULL, NULL, '', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL,"
		"NULL, 99999999999, NULL, NULL, -1, NULL, NULL, -5, 3, 8, 'on', 0)"));
	rows = rb_tracks(db);
	CHECK(rb_next_track(rows, &t) == DB_ROW && text_equal(t.title, TEXT("T")) && text_equal(t.artist, TEXT("A")) && text_equal(t.album, TEXT("Album")) && text_equal(t.genre, TEXT("House")));
	CHECK(text_equal(t.label, TEXT("Label")) && text_equal(t.remixer, TEXT("B")) && t.original_artist.len == 0 && t.composer.len == 0 && text_equal(t.lyricist, TEXT("L")));
	CHECK(text_equal(t.comment, TEXT("C")) && text_equal(t.release_date, TEXT("2020-01-02")) && text_equal(t.key, TEXT("8A")) && text_equal(t.date_added, TEXT("s")) && text_equal(t.date_created, TEXT("d")));
	CHECK(text_equal(t.image, TEXT("/i.jpg")) && text_equal(t.analysis, TEXT("/a.DAT")) && text_equal(t.changed, TEXT("u")) && text_equal(t.analysis_changed, TEXT("w")));
	CHECK(t.file_size == 5000000000 && t.duration == 300 && t.bpm == 128.5 && t.year == 2020 && t.track_no == 3 && t.disc_no == 1 && t.sample_rate == 44100 && t.bitrate == 320 && t.bit_depth == 16);
	CHECK(t.play_count == 4 && t.rating == 5 && t.color == 0 && !t.autoload);
	CHECK(rb_next_track(rows, &t) == DB_ROW && t.title.len == 0 && t.artist.len == 0 && t.key.len == 0 && t.year == 0 && t.sample_rate == 0 && t.play_count == 0 && t.rating == 3 && t.color == 8 && t.autoload);
	CHECK(rb_next_track(rows, &t) == DB_END);
	db_end(rows);
}

static void test_cues(sqlite3 *db)
{
	static const int slots[18] = { -1, 0, 1, 2, -1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15 };
	struct rb_cue c;
	sqlite3_stmt *rows;

	CHECK(!rb_cues(db) && run(db, "CREATE TABLE djmdCue(ContentID, InMsec, OutMsec, Kind, Color, ActiveLoop, Comment, updated_at, rb_local_deleted)"));
	CHECK(run(db, "WITH k(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM k WHERE n < 18) INSERT INTO djmdCue SELECT 'x', n * 1000 + 5, -1, n, 9, 0, 'c', 'u', 0 FROM k"));
	rows = rb_cues(db);
	for (int i = 0; i < 18; i++)
		CHECK(rb_next_cue(rows, &c) == DB_ROW && c.slot == slots[i] && c.start == i + 0.005 && isnan(c.end) && c.color == (c.slot < 0 ? 0 : 9) && !c.active_loop);
	CHECK(rb_next_cue(rows, &c) == DB_ROW && c.slot == -1 && rb_next_cue(rows, &c) == DB_END);
	db_end(rows);
	CHECK(run(db, "DELETE FROM djmdCue; INSERT INTO djmdCue VALUES('7', 2000, 4000, 1, 65, 1, 'Ü', 'v', 0), ('8', 1000, 1000, 0, 8, 0, NULL, NULL, 0), ('7', -5, NULL, 2, 64, NULL, '', 'u', 0), ('7', 1, 2, 3, 4, 5, '', '', 1)"));
	rows = rb_cues(db);
	CHECK(rb_next_cue(rows, &c) == DB_ROW && c.start == 0 && isnan(c.end) && c.slot == 1 && c.color == 64 && text_equal(c.changed, TEXT("u")));
	CHECK(rb_next_cue(rows, &c) == DB_ROW && text_equal(c.track, TEXT("8")) && c.start == 1 && isnan(c.end) && c.slot == -1 && c.color == 8 && c.comment.len == 0);
	CHECK(rb_next_cue(rows, &c) == DB_ROW && text_equal(c.track, TEXT("7")) && c.end == 4 && c.color == 0 && c.active_loop && text_equal(c.comment, TEXT("Ü")) && rb_next_cue(rows, &c) == DB_END);
	db_end(rows);
}

static bool nodes_are(sqlite3_stmt *rows, const char *want)
{
	char found[200] = "";
	struct rb_node n;
	enum db_step step;

	while ((step = rb_next_node(rows, &n)) == DB_ROW) {
		const size_t at = strlen(found);

		snprintf(found + at, sizeof(found) - at, "%.*s/%.*s/%.*s/%.*s/%d ", (int)n.parent.len, n.parent.s ? n.parent.s : "", (int)n.id.len, n.id.s ? n.id.s : "",
			(int)n.name.len, n.name.s ? n.name.s : "", (int)n.smart.len, n.smart.s ? n.smart.s : "", n.folder);
	}
	db_end(rows);
	if (strcmp(found, want) != 0)
		printf("found: %s\n", found);
	return step == DB_END && strcmp(found, want) == 0;
}

static bool members_are(sqlite3_stmt *rows, const char *want)
{
	char found[200] = "";
	struct rb_member m;
	enum db_step step;

	while ((step = rb_next_member(rows, &m)) == DB_ROW) {
		const size_t at = strlen(found);

		snprintf(found + at, sizeof(found) - at, "%.*s/%.*s ", (int)m.list.len, m.list.s ? m.list.s : "", (int)m.track.len, m.track.s ? m.track.s : "");
	}
	db_end(rows);
	if (strcmp(found, want) != 0)
		printf("found: %s\n", found);
	return step == DB_END && strcmp(found, want) == 0;
}

static void test_lists(sqlite3 *db)
{
	struct rb_node n;

	CHECK(nodes_are(rb_keys(db), "/1/8A//0 "));

	// Only histories can be missing.
	CHECK(!rb_tags(db) && !rb_tag_tracks(db) && !rb_playlists(db) && !rb_playlist_tracks(db));
	CHECK(rb_next_node(NULL, &n) == DB_ERROR);
	CHECK(nodes_are(rb_histories(db), "") && members_are(rb_history_tracks(db), ""));
	CHECK(run(db, "CREATE TABLE djmdMyTag(ID, Name, ParentID, Seq, Attribute, rb_local_deleted); INSERT INTO djmdMyTag VALUES('2', 'Dark', '1', 2, 0, 0), ('1', 'Mood', 'root', 1, 1, 0), ('3', 'x', '1', 1, 0, 1)"));
	CHECK(run(db, "CREATE TABLE djmdSongMyTag(ContentID, MyTagID, rb_local_deleted); INSERT INTO djmdSongMyTag VALUES('7', '2', 0), ('8', '2', 1)"));
	CHECK(nodes_are(rb_tags(db), "root/1/Mood//0 1/2/Dark//0 ") && members_are(rb_tag_tracks(db), "2/7 "));

	CHECK(run(db, "CREATE TABLE djmdPlaylist(ID, Seq, Name, Attribute, ParentID, SmartList, rb_local_deleted);"
		"INSERT INTO djmdPlaylist VALUES('5', 2, 'P', 0, '4', NULL, 0), ('4', 1, 'F', 1, 'root', '', 0), ('6', 3, 'S', 4, 'root', '<x>', 0), ('9', 0, 'D', 0, 'root', '', 1)"));
	CHECK(run(db, "CREATE TABLE djmdSongPlaylist(PlaylistID, ContentID, TrackNo, rb_local_deleted); INSERT INTO djmdSongPlaylist VALUES('5', 'c', 10, 0), ('5', 'b', 9, 0), ('5', 'a', NULL, 0), ('6', 'd', 9, 0), ('5', 'x', 1, 1)"));
	CHECK(nodes_are(rb_playlists(db), "root/4/F//1 4/5/P//0 root/6/S/<x>/0 ") && members_are(rb_playlist_tracks(db), "5/a 5/b 6/d 5/c "));

	CHECK(run(db, "CREATE TABLE djmdHistory(ID, Seq, Name, Attribute, ParentID, rb_local_deleted); INSERT INTO djmdHistory VALUES('1', 1, 'H', 0, 'root', 0)"));
	CHECK(run(db, "CREATE TABLE djmdSongHistory(HistoryID, ContentID, TrackNo, rb_local_deleted); INSERT INTO djmdSongHistory VALUES('1', 'b', 2, 0), ('1', 'a', 1, 0)"));
	CHECK(nodes_are(rb_histories(db), "root/1/H//0 ") && members_are(rb_history_tracks(db), "1/a 1/b "));
}

int main(void)
{
	sqlite3 *db;

	if (!mkdtemp(from) || !mkdtemp(to)) {
		perror("mkdtemp");
		return 1;
	}
	test_copy();
	CHECK(rmdir(from) == 0 && rmdir(to) == 0);
	CHECK(sqlite3_open(":memory:", &db) == SQLITE_OK);
	test_tracks(db);
	test_cues(db);
	test_lists(db);
	CHECK(sqlite3_close(db) == SQLITE_OK);
	buf_free(&error);
	printf("%s (the library of rekordbox)\n", failures ? "failed" : "ok");
	return failures != 0;
}
