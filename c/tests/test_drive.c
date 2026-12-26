//
// Changes a made-up drive and stops at every step on the way, as a crash and as a failure: the
// drive must be as before, or complete.
//
// For tests/parity.sh, which lets the app recover what this program left, and the reverse:
//   test_drive make DRIVE           a drive to start from
//   test_drive change DRIVE STEP    change it, and stop at a step; 0: complete. Exits with 3 when
//                                   there was such a step.
//

#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#include "../src/change.h"
#include "../src/contents.h"
#include "../src/drive.h"
#include "../src/edits.h"
#include "../src/export.h"
#include "../src/file.h"
#include "../src/import.h"
#include "../src/notes.h"
#include "../src/records.h"
#include "../src/settings.h"
#include "../src/unused.h"

#define EXIT_STOPPED 3

static int failures;

#define CHECK(cond) \
	do { \
		if (!(cond)) { \
			fprintf(stderr, "%s:%d: failed: %s\n", __FILE__, __LINE__, #cond); \
			failures++; \
		} \
	} while (0)

//
// Stopping. drive.c calls drive_fault() at every step.
//

static unsigned step;
static unsigned stop_at;		// 0: never
static bool crash;

bool drive_fault(void);

bool drive_fault(void)
{
	if (++step != stop_at)
		return false;
	if (crash)
		_exit(EXIT_STOPPED);
	return true;
}

//
// The drive
//

static void put(const char *root, const char *path, const char *text)
{
	char full[DRIVE_PATH];
	FILE *f;

	snprintf(full, sizeof(full), "%s/%s", root, path);
	for (char *s = full + strlen(root) + 1; (s = strchr(s, '/')); s++) {
		*s = '\0';
		mkdir(full, 0777);
		*s = '/';
	}
	f = fopen(full, "wb");
	if (!f || fputs(text, f) < 0 || fclose(f) != 0) {
		perror(full);
		exit(2);
	}
}

static bool has(const char *root, const char *path, const char *text)
{
	char full[DRIVE_PATH];
	struct buf b = { 0 };
	struct stat st;

	snprintf(full, sizeof(full), "%s/%s", root, path);
	if (stat(full, &st) != 0)
		return text == NULL;

	bool same = text && file_read(full, &b) && b.len == strlen(text) && memcmp(b.data, text, b.len) == 0;
	buf_free(&b);
	return same;
}

static bool add_track(struct drive *d, struct library *lib, const char *source, struct text title)
{
	struct lib_track *t = library_add_track(lib);
	struct buf path = { 0 };
	struct buf analysis = { 0 };
	struct buf data = { 0 };

	bool ok = t && drive_new_media_path(d, &path, TEXT("AC/DC"), TEXT("Live."), TEXT("song.mp3"));
	if (ok) {
		t->file_path = library_text(lib, path.data, path.len);
		buf_add_u8(&path, '\0');
		ok = drive_copy(d, source, (const char *)path.data) && drive_new_analysis_path(d, &analysis, t->file_path);
	}
	if (ok) {
		buf_add(&analysis, ".DAT", 4);
		t->analyze_path = library_text(lib, analysis.data, analysis.len);
		buf_add_u8(&analysis, '\0');
		buf_add(&data, title.s, title.len);
		ok = drive_write(d, (const char *)analysis.data, &data);
		t->id = (uint32_t)lib->track_count;
		t->title = title;
	}
	buf_free(&path);
	buf_free(&analysis);
	buf_free(&data);
	return ok;
}

static bool write_text(struct drive *d, const char *path, const char *text)
{
	struct buf b = { 0 };

	buf_add(&b, text, strlen(text));
	bool ok = drive_write(d, path, &b);
	buf_free(&b);
	return ok;
}

// A drive with two tracks, and the files the next change works on.
static bool make_drive(const char *root)
{
	struct drive d;
	struct library lib = { 0 };
	char source[DRIVE_PATH];

	put(root, "Contents/old/album/gone.mp3", "a track that goes");
	put(root, "PIONEER/MYSETTING.DAT", "old settings");
	put(root, "source", "music of the first track");
	snprintf(source, sizeof(source), "%s/source", root);

	bool ok = drive_begin(&d, root);
	ok = ok && add_track(&d, &lib, source, TEXT("One")) && add_track(&d, &lib, source, TEXT("Two"));
	ok = ok && drive_commit(&d, &lib, TEXT("2024-12-30"));
	drive_end(&d);
	if (d.failed)
		fprintf(stderr, "%s\n", d.error);
	library_free(&lib);
	return ok;
}

// Everything a change can do: new files, replaced ones, one of them twice, and a deleted one.
static bool change_drive(const char *root, struct drive *d)
{
	struct library lib = { 0 };
	char source[DRIVE_PATH];

	snprintf(source, sizeof(source), "%s/source", root);
	bool ok = drive_begin(d, root) && drive_read(d, &lib);
	ok = ok && add_track(d, &lib, source, TEXT("Three"));
	ok = ok && drive_copy(d, source, "/PIONEER/MYSETTING.DAT");
	ok = ok && write_text(d, "/PIONEER/MYSETTING.DAT", "new settings");
	ok = ok && write_text(d, "/PIONEER/new/deep/file", "new");
	ok = ok && write_text(d, "/top", "new");
	ok = ok && drive_delete(d, "/Contents/old/album/gone.mp3");
	ok = ok && drive_commit(d, &lib, TEXT("2024-12-31"));
	drive_end(d);
	library_free(&lib);
	return ok;
}

//
// Copies and comparisons of whole drives, without the journal and the backups
//

static bool left_out(const char *name)
{
	return strcmp(name, ".") == 0 || strcmp(name, "..") == 0 || strcmp(name, "backup") == 0 || strcmp(name, "journal") == 0;
}

static void copy_tree(const char *from, const char *to)
{
	DIR *dir = opendir(from);
	struct dirent *e;

	mkdir(to, 0777);
	while (dir && (e = readdir(dir))) {
		char a[DRIVE_PATH];
		char b[DRIVE_PATH];
		struct stat st;
		struct buf data = { 0 };

		if (left_out(e->d_name))
			continue;
		snprintf(a, sizeof(a), "%s/%s", from, e->d_name);
		snprintf(b, sizeof(b), "%s/%s", to, e->d_name);
		if (stat(a, &st) == 0 && S_ISDIR(st.st_mode))
			copy_tree(a, b);
		else
			CHECK(file_read(a, &data) && file_write_new(b, &data));
		buf_free(&data);
	}
	if (dir)
		closedir(dir);
}

static size_t count_entries(const char *path)
{
	DIR *dir = opendir(path);
	struct dirent *e;
	size_t n = 0;

	while (dir && (e = readdir(dir)))
		n += !left_out(e->d_name);
	if (dir)
		closedir(dir);
	return n;
}

static bool same_tree(const char *x, const char *y)
{
	DIR *dir = opendir(x);
	struct dirent *e;
	bool same = dir && count_entries(x) == count_entries(y);

	while (same && (e = readdir(dir))) {
		char a[DRIVE_PATH];
		char b[DRIVE_PATH];
		struct stat s;
		struct stat t;
		struct buf p = { 0 };
		struct buf q = { 0 };

		if (left_out(e->d_name))
			continue;
		snprintf(a, sizeof(a), "%s/%s", x, e->d_name);
		snprintf(b, sizeof(b), "%s/%s", y, e->d_name);
		if (stat(a, &s) != 0 || stat(b, &t) != 0 || S_ISDIR(s.st_mode) != S_ISDIR(t.st_mode))
			same = false;
		else if (S_ISDIR(s.st_mode))
			same = same_tree(a, b);
		else
			same = file_read(a, &p) && file_read(b, &q) && p.len == q.len && (p.len == 0 || memcmp(p.data, q.data, p.len) == 0);
		buf_free(&p);
		buf_free(&q);
	}
	if (dir)
		closedir(dir);
	return same;
}

static void remove_tree(const char *path)
{
	DIR *dir = opendir(path);
	struct dirent *e;

	while (dir && (e = readdir(dir))) {
		char p[DRIVE_PATH];
		struct stat st;

		if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0)
			continue;
		snprintf(p, sizeof(p), "%s/%s", path, e->d_name);
		if (lstat(p, &st) == 0 && S_ISDIR(st.st_mode))
			remove_tree(p);
		else
			unlink(p);
	}
	if (dir)
		closedir(dir);
	rmdir(path);
}

//
// Tests
//

static char base[256];
static char before[300];
static char after[300];
static char work[300];

// Runs a change or a recovery in a process of its own that dies at a step; true when it got there.
static bool dies(bool recover, unsigned at)
{
	fflush(NULL);

	pid_t pid = fork();
	if (pid == 0) {
		struct drive d;

		crash = true;
		stop_at = at;
		step = 0;
		if (recover)
			_exit(drive_recover(work) == DRIVE_FAILED);
		_exit(!change_drive(work, &d));
	}

	int status = -1;
	CHECK(pid > 0 && waitpid(pid, &status, 0) == pid && WIFEXITED(status));
	CHECK(WEXITSTATUS(status) == 0 || WEXITSTATUS(status) == EXIT_STOPPED);
	return WIFEXITED(status) && WEXITSTATUS(status) == EXIT_STOPPED;
}

static void check_recovered(unsigned at, enum drive_recovery r, unsigned *undone, unsigned *finished)
{
	const bool old = same_tree(work, before);
	const bool new = same_tree(work, after);

	if (!(r == DRIVE_UNDONE && old) && !(r == DRIVE_FINISHED && new)) {
		fprintf(stderr, "step %u: recovery %d; as before %d, complete %d\n", at, (int)r, old, new);
		failures++;
	}
	*undone += old;
	*finished += new;
	CHECK(drive_recover(work) == DRIVE_NOTHING);
}

static void test_crashes(void)
{
	unsigned undone = 0;
	unsigned finished = 0;
	unsigned again = 0;

	for (unsigned at = 1; ; at++) {
		copy_tree(before, work);
		bool stopped = dies(false, at);
		if (stopped)
			check_recovered(at, drive_recover(work), &undone, &finished);
		else
			CHECK(same_tree(work, after));
		remove_tree(work);
		if (!stopped)
			break;

		// The recovery is cut short as well, at each of its own steps.
		for (unsigned in = 1; in < 100; in++) {
			copy_tree(before, work);
			CHECK(dies(false, at));
			stopped = dies(true, in);
			if (stopped)
				check_recovered(at, drive_recover(work), &undone, &finished);
			remove_tree(work);
			if (!stopped)
				break;
			again++;
		}
	}
	CHECK(undone > 20 && finished > 2 && again > 50);
}

static void test_failures(void)
{
	unsigned undone = 0;

	for (unsigned at = 1; ; at++) {
		struct drive d;

		copy_tree(before, work);
		stop_at = at;
		step = 0;
		bool ok = change_drive(work, &d);
		stop_at = 0;
		CHECK(ok != d.failed && ok == (d.error[0] == '\0'));
		if (ok) {
			CHECK(same_tree(work, after));
		} else if (same_tree(work, before)) {
			undone++;
		} else {
			// The databases were complete: the rest follows later.
			CHECK(drive_recover(work) == DRIVE_FINISHED && same_tree(work, after));
		}
		remove_tree(work);
		if (ok)
			break;
	}
	CHECK(undone > 20);
}

static void test_misuse(void)
{
	static const char *const bad[] = { "", "/", "..", "/../x", "/PIONEER/../../x", "/a//b", "/a/", "/a\tb", "/a\nb", "/link/x" };
	struct drive d;
	struct library lib = { 0 };
	char link[400];

	copy_tree(before, work);
	snprintf(link, sizeof(link), "%s/link", work);
	CHECK(symlink(base, link) == 0);
	for (size_t i = 0; i < sizeof(bad) / sizeof(*bad); i++) {
		CHECK(drive_begin(&d, work));
		CHECK(!write_text(&d, bad[i], "x") && d.failed);
		CHECK(!write_text(&d, "/good", "x") && !drive_commit(&d, &lib, TEXT("2024-12-31")));
		drive_end(&d);
	}
	CHECK(drive_begin(&d, work));
	CHECK(!drive_copy(&d, "/nonexistent", "/Contents/new/x.mp3"));
	CHECK(strstr(d.error, "/nonexistent"));
	drive_end(&d);
	unlink(link);
	CHECK(same_tree(work, before));

	CHECK(!drive_begin(&d, "/nonexistent") && d.failed);
	CHECK(!write_text(&d, "/x", "x"));
	drive_end(&d);
	remove_tree(work);
}

// A journal somebody else wrote.
static void test_foreign_journal(void)
{
	char own[400];
	char link[400];
	char log[4096];

	snprintf(own, sizeof(own), "%s/own", base);
	put(base, "own", "mine");
	for (int publishing = 0; publishing < 2; publishing++) {
		mkdir(work, 0777);
		put(work, "PIONEER/a", "new");
		put(work, "Contents/a.mp3", "music");
		put(work, ".Recordbox/journal/r0", "old");
		snprintf(link, sizeof(link), "%s/link", work);
		CHECK(symlink(base, link) == 0);
		snprintf(link, sizeof(link), "%s/.Recordbox/journal/r1", work);
		CHECK(symlink(own, link) == 0);
		snprintf(log, sizeof(log),
			 "B\nR\tPIONEER/a\tr0\nR\tPIONEER/b\tr1\nR\tPIONEER/c\t../../PIONEER/a\nC\nR\nD\n\t\n\nnonsense\n"
			 "C\t%s\nR\t%s\tr0\nD\t%s\nC\t../own\nR\t../own\tr0\nD\t../own\nC\tlink/own\nR\tlink/own\tr0\nD\tlink/own\n%s"
			 "C\tContents/a.mp3",
			 own, own, own, publishing ? "P\n" : "");
		put(work, ".Recordbox/journal/journal.log", log);
		CHECK(drive_recover(work) == (publishing ? DRIVE_FINISHED : DRIVE_UNDONE));
		CHECK(has(base, "own", "mine"));
		CHECK(has(work, "PIONEER/a", publishing ? "new" : "old"));
		CHECK(has(work, "PIONEER/b", NULL) && has(work, "PIONEER/c", NULL));
		CHECK(has(work, "Contents/a.mp3", "music"));
		CHECK(has(work, ".Recordbox/journal/journal.log", NULL));
		remove_tree(work);
	}
	unlink(own);
}

static void test_backups(void)
{
	char dir[400];

	copy_tree(before, work);
	for (int i = 1; i <= 7; i++) {
		char name[100];

		snprintf(name, sizeof(name), ".Recordbox/backup/2020010%d-120000-export.pdb", i);
		put(work, name, "x");
		snprintf(name, sizeof(name), ".Recordbox/backup/2020010%d-120000-exportExt.pdb", i);
		put(work, name, "x");
	}
	put(work, ".Recordbox/backup/note.txt", "mine");

	struct drive d;
	CHECK(change_drive(work, &d));
	snprintf(dir, sizeof(dir), "%s/.Recordbox/backup", work);
	// Four of the old ones, the new one, and the file that is not a backup.
	CHECK(count_entries(dir) == 11);
	CHECK(has(work, ".Recordbox/backup/20200103-120000-export.pdb", NULL));
	CHECK(has(work, ".Recordbox/backup/20200104-120000-export.pdb", "x"));
	CHECK(has(work, ".Recordbox/backup/note.txt", "mine"));
	remove_tree(work);
}

static void test_settings(void)
{
	struct settings s;
	struct settings other;

	settings_init(&s);
	for (enum settings_file f = 0; f < SETTINGS_FILES; f++) {
		struct buf b = { 0 };

		settings_write(&b, &s, f);
		other = s;
		memset(other.values[f], 0, SETTINGS_MAX);
		for (size_t len = 0; len < b.len; len++) {
			struct buf cut = { 0 };

			buf_add(&cut, b.data, len);
			CHECK(!settings_read(&other, f, cut.data, cut.len));
			buf_free(&cut);
		}
		b.data[110] ^= 1;
		CHECK(!settings_read(&other, f, b.data, b.len) && !settings_keep_unknown(&other, f, b.data, b.len));
		CHECK(other.values[f][0] == 0);
		b.data[110] ^= 1;
		CHECK(settings_read(&other, f, b.data, b.len) && memcmp(&other, &s, sizeof(s)) == 0);
		buf_free(&b);
	}
}

//
// Exports
//

static uint8_t pattern[8192];
static char host[400];			// a folder of the computer
static char song[2][500];

struct example {
	struct export_request request;
	struct export_track tracks[2];
	struct export_node nodes[2];
	struct analysis_wave wave;
	struct analysis_cue cue;
	int64_t entries[3];
	size_t stop_before;		// 0: does not stop
};

static bool count_down(void *context, size_t done, size_t total)
{
	struct example *e = context;

	(void)total;
	return !e->stop_before || done + 1 < e->stop_before;
}

// Two new tracks in a playlist in a folder, with all a track can have.
static void make_example(struct example *e)
{
	*e = (struct example){ 0 };
	for (size_t i = 0; i < sizeof(pattern); i++)
		pattern[i] = (uint8_t)(i * 7);
	e->wave = (struct analysis_wave){
		.blue = pattern, .small = pattern, .rgb = pattern, .bands = pattern,
		.blue_detail = pattern, .blue_count = 1000, .rgb_detail = pattern, .bands_detail = pattern, .detail_count = 1000,
	};
	e->cue = (struct analysis_cue){ .slot = 0, .start_us = 1000000, .comment = TEXT("Go") };
	for (int i = 0; i < 2; i++) {
		struct export_track *t = &e->tracks[i];

		t->id = 7 - i;
		t->file = song[i];
		t->info.artist = TEXT("New");
		t->analysis.wave = &e->wave;
		t->analysis.cues = &e->cue;
		t->analysis.cue_count = 1;
		t->picture = (struct export_picture){ TEXT("key"), { pattern, 100 }, { pattern, 200 } };
		t->embedding = (struct analysis_bytes){ (const uint8_t *)"\x81\xa9" "embedding\xc0", 12 };
		e->entries[i] = t->id;
	}
	e->entries[2] = 99;
	e->nodes[0] = (struct export_node){ .id = 1, .folder = true, .name = TEXT("Folder") };
	e->nodes[1] = (struct export_node){ .id = 2, .parent = 1, .name = TEXT("List"), .tracks = e->entries, .track_count = 3 };
	e->request = (struct export_request){
		.root = work, .tracks = e->tracks, .track_count = 2, .nodes = e->nodes, .node_count = 2, .progress = count_down, .context = e,
	};
	settings_init(&e->request.settings);
}

static bool export_example(struct example *e, struct export_report *r)
{
	bool ok = export_run(r, &e->request);

	CHECK(ok == (r->error[0] == '\0'));
	return ok;
}

static void test_export_failures(void)
{
	struct example e;
	struct export_report r;
	char done[400];
	unsigned undone = 0;

	snprintf(done, sizeof(done), "%s/exported", base);
	make_example(&e);
	copy_tree(before, work);
	CHECK(export_example(&e, &r));
	CHECK(r.copied == 2 && r.updated == 0 && r.tracks == 4 && r.playlists == 1 && r.skipped_count == 0);
	export_free(&r);
	copy_tree(work, done);
	remove_tree(work);

	for (unsigned at = 1; ; at++) {
		copy_tree(before, work);
		stop_at = at;
		step = 0;
		const bool ok = export_example(&e, &r);
		stop_at = 0;
		export_free(&r);
		if (ok) {
			CHECK(same_tree(work, done));
		} else if (same_tree(work, before)) {
			undone++;
		} else {
			CHECK(drive_recover(work) == DRIVE_FINISHED && same_tree(work, done));
		}
		remove_tree(work);
		if (ok && at > step)
			break;
	}
	CHECK(undone > 50);

	for (e.stop_before = 1; e.stop_before <= 3; e.stop_before++) {
		copy_tree(before, work);
		CHECK(!export_example(&e, &r) && strstr(r.error, "stopped"));
		export_free(&r);
		CHECK(same_tree(work, before));
		remove_tree(work);
	}
	remove_tree(done);
}

static void test_export_refusals(void)
{
	struct example e;
	struct export_report r;

	copy_tree(before, work);
	make_example(&e);
	e.tracks[1].id = e.tracks[0].id;
	CHECK(!export_example(&e, &r) && strstr(r.error, "same id"));
	export_free(&r);
	make_example(&e);
	e.nodes[1].parent = 2;
	CHECK(!export_example(&e, &r) && strstr(r.error, "folder"));
	export_free(&r);
	make_example(&e);
	e.request.root = "/nonexistent";
	CHECK(!export_example(&e, &r) && strstr(r.error, "/nonexistent"));
	export_free(&r);
	CHECK(same_tree(work, before));

	// A track without waveforms leaves nothing behind, and does not stop the other one.
	make_example(&e);
	e.tracks[0].analysis.wave = NULL;
	CHECK(export_example(&e, &r));
	CHECK(r.copied == 1 && r.skipped_count == 1 && r.skipped[0].id == 7 && r.skipped[0].reason == EXPORT_NO_WAVEFORM);
	CHECK(has(work, "Contents/New/UnknownAlbum/a.mp3", NULL) && has(work, "Contents/New/UnknownAlbum/b.mp3", "music b"));
	export_free(&r);
	remove_tree(work);
}

// A drive whose database and notes name files outside it.
static void test_foreign_database(void)
{
	static const char *const paths[] = { "/Contents/../../own", "/../own", "", "/link/own" };
	struct drive d;
	struct library lib = { 0 };
	struct example e;
	struct export_report r;
	char link[400];
	uint32_t node = 1;

	put(base, "own", "mine");
	mkdir(work, 0777);
	snprintf(link, sizeof(link), "%s/link", work);
	CHECK(symlink(base, link) == 0);
	CHECK(drive_begin(&d, work));
	struct lib_node *n = library_add_node(&lib);
	n->id = 1;
	n->name = TEXT("All");
	n->entries = library_ids(&lib, 4);
	n->entry_count = 4;
	for (uint32_t i = 0; i < 4; i++) {
		struct lib_track *t = library_add_track(&lib);

		t->id = i + 1;
		t->file_path = (struct text){ paths[i], strlen(paths[i]) };
		t->analyze_path = TEXT("/PIONEER/USBANLZ/../../../own.DAT");
		t->artwork_path = TEXT("/PIONEER/Artwork/../../../own");
		lib.nodes[0].entries[i] = i + 1;
	}
	CHECK(drive_commit(&d, &lib, TEXT("2024-12-31")));
	drive_end(&d);
	library_free(&lib);

	// One is said to be the copy of a file that is exported now.
	char notes[700];
	snprintf(notes, sizeof(notes), "{\"/Contents/../../own\": \"%s\"}", song[0]);
	put(work, ".Recordbox/device.json", notes);
	make_example(&e);
	CHECK(export_example(&e, &r) && r.copied == 2 && r.tracks == 5);
	export_free(&r);
	CHECK(has(base, "own", "mine") && has(base, "own.DAT", NULL) && has(work, "Contents/New/UnknownAlbum/a.mp3", "music a"));

	e.request.node_count = 0;
	e.request.remove_nodes = &node;
	e.request.remove_node_count = 1;
	e.request.remove_unused = true;
	CHECK(export_example(&e, &r) && r.removed_lists == 1 && r.removed_tracks >= 3);
	export_free(&r);
	CHECK(has(base, "own", "mine"));
	unlink(link);
	remove_tree(work);
	snprintf(link, sizeof(link), "%s/own", base);
	unlink(link);
}

static void check_notes(const char *json, enum record_kind kind, size_t count, const char *key, const char *value)
{
	struct library lib = { 0 };
	struct records r = { 0 };

	records_read(&r, &lib, kind, (const uint8_t *)json, strlen(json));
	CHECK(r.count == count);
	if (key) {
		const struct text *v = records_find(&r, (struct text){ key, strlen(key) });

		CHECK(v && text_equal(*v, (struct text){ value, strlen(value) }));
	}
	records_free(&r);
	library_free(&lib);
}

static void test_notes(void)
{
	static const char *const bad[] = {
		"", "[]", "{", "{\"a\"}", "{\"a\":}", "{\"a\":\"b\"", "{\"a\":\"b\",}", "{\"a\":\"b\"} x", "{\"a\":1}", "{\"a\":\"\\x\"}",
		"{\"a\":\"\\ud800\"}", "{\"a\":\"\\udc00\"}", "{\"a\":\"\\u12\"}", "{\"a\":\"b", "{\"a\":\"\n\"}", "{\"a\":\"\xff\"}", "{\"a\":null}", "{,}",
	};

	for (size_t i = 0; i < sizeof(bad) / sizeof(*bad); i++)
		check_notes(bad[i], RECORD_TEXTS, 0, NULL, NULL);
	check_notes(" {\n} ", RECORD_TEXTS, 0, NULL, NULL);
	check_notes("{ \"b\" : \" x \" , \"a\":\"\\\"\\\\\\/\\n\\u00e9\\ud834\\udd1e\", \"b\":\"last\"}", RECORD_TEXTS, 2, "a", "\"\\/\né𝄞");
	check_notes("{\"b\":\"first\",\"b\":\" last\"}", RECORD_TEXTS, 1, "b", " last");
	check_notes("{\"-5\": 4294967295 }", RECORD_NUMBERS, 1, "-5", "4294967295");
	check_notes("{\"1\": 4294967296}", RECORD_NUMBERS, 0, NULL, NULL);
	check_notes("{\"1\": 01}", RECORD_NUMBERS, 0, NULL, NULL);
	check_notes("{\"1\": -1}", RECORD_NUMBERS, 0, NULL, NULL);
}

static void check_sync(const char *json, bool good, size_t count, int64_t last, const char *library)
{
	struct sync_note n;

	CHECK(notes_sync_read(&n, (const uint8_t *)json, strlen(json)) == good);
	if (good) {
		CHECK(n.playlist_count == count && (!count || n.playlists[count - 1] == last));
		CHECK(text_equal(n.library, (struct text){ library, strlen(library) }));
	}
	notes_free_sync(&n);
}

// What the app keeps about the drive itself.
static void test_drive_notes(void)
{
	static const char *const bad[] = {
		"", "[]", "{\"all\":1}", "{\"all\":null}", "{\"all\":true,\"all\":true}", "{\"playlists\":[1,]}", "{\"playlists\":[1.0]}", "{\"playlists\":[01]}",
		"{\"playlists\":[9223372036854775808]}", "{\"playlists\":[-9223372036854775809]}", "{\"playlists\":[-0]}", "{\"library\":\"\\ud800\"}", "{\"x\":[1,{]}",
		"{\"x\":1e}", "{\"x\":.5}", "{\"x\":tru}", "{\"x\":{\"a\"}}", "{} {}", "{\"playlists\":[1}", "{\"cues\":truefalse}",
	};
	const int64_t lists[] = { 7, -1, INT64_MIN, INT64_MAX };
	const struct sync_note note = { .playlists = lists, .playlist_count = 4, .automatic = true, .library = TEXT("a \"b\"\né𝄞\x01") };
	struct sync_note back;
	struct buf b = { 0 };
	uint8_t color;
	size_t count;

	for (size_t i = 0; i < sizeof(bad) / sizeof(*bad); i++)
		check_sync(bad[i], false, 0, 0, "");
	check_sync(" { } ", true, 0, 0, "");
	check_sync("{\"x\":\"\\ud834\",\"library\":\"b\"}", true, 0, 0, "b");
	check_sync("{\"playlists\":[ 1 , -9223372036854775808 ],\"x\":[-1.5e+3,{\"a\":[null,true,\"\\u00e9\"]},[],{}],\"x\":0,\"library\":\"\\u00e9\"}", true, 2, INT64_MIN, "é");
	for (int i = 0; i < 100000; i++)
		buf_add(&b, i ? "[" : "{\"x\":", i ? 1 : 5);
	CHECK(!notes_sync_read(&back, b.data, b.len));
	notes_free_sync(&back);
	buf_free(&b);

	CHECK(notes_background_read(&color, (const uint8_t *)"{\"bg_color\":255,\"y\":{}}", 23) && color == 255);
	CHECK(!notes_background_read(&color, (const uint8_t *)"{\"bg_color\":256}", 16) && color == 0);

	// On a drive without any notes, and with older ones.
	copy_tree(before, work);
	CHECK(notes_background(work) == 0 && !notes_sync(&back, work));
	notes_free_sync(&back);
	for (int i = 0; i < 2; i++) {
		CHECK(notes_set_background(work, 5) && notes_background(work) == 5);
		CHECK(notes_set_sync(work, &note) && notes_sync(&back, work));
		CHECK(!back.all && back.automatic && !back.cues && back.playlist_count == 4 && memcmp(back.playlists, lists, sizeof(lists)) == 0 && text_equal(back.library, note.library));
		notes_free_sync(&back);
		CHECK(has(work, ".Recordbox/props.json", "{\n  \"bg_color\": 5\n}"));
		put(work, ".Recordbox/props.json", "{\"bg_color\": 3, \"x\": 1}");
		CHECK(notes_background(work) == 3);
	}
	CHECK(!notes_set_background("/nowhere/at/all", 1) && notes_background("/nowhere/at/all") == 0);

	put(work, ".Recordbox/nodes.json", "{\"12\": 4294967295, \"-3\": 1, \"x\": 5, \"9223372036854775807\": 2}");
	struct node_link *links = notes_links(work, &count);
	CHECK(links && count == 3);
	for (size_t i = 0; links && i < count; i++)
		CHECK((links[i].id == 12 && links[i].node == UINT32_MAX) || (links[i].id == -3 && links[i].node == 1) || (links[i].id == INT64_MAX && links[i].node == 2));
	free(links);
	remove_tree(work);
}

//
// Other changes
//

static bool change(struct change_report *r, const struct change_request *request)
{
	bool ok = change_run(r, request);

	CHECK(ok == (r->error[0] == '\0') && ok == (r->problem == CHANGE_NONE));
	return ok;
}

// A drive with two exported tracks in a playlist in a folder, two other tracks and a history.
static void make_full_drive(const char *path)
{
	static const uint16_t categories[] = { 4, 2, 11 };
	static const uint16_t sorts[] = { 5 };
	const struct lib_browse browse = { categories, 3, sorts, 1 };
	const struct text name = TEXT("Stick");
	struct example e;
	struct export_report r;
	struct drive d;
	struct library lib = { 0 };

	copy_tree(before, path);
	make_example(&e);
	e.request.root = path;
	e.request.browse = &browse;
	e.request.device_name = &name;
	CHECK(export_example(&e, &r));
	export_free(&r);

	CHECK(drive_begin(&d, path) && drive_read(&d, &lib));
	for (uint32_t id = 1; id <= 2; id++) {
		struct lib_history *h = library_add_history(&lib);

		h->id = id;
		h->name = TEXT("HISTORY");
		h->entries = library_ids(&lib, lib.track_count);
		h->entry_count = lib.track_count;
		for (size_t i = 0; i < lib.track_count; i++)
			h->entries[i] = lib.tracks[i].id;
	}
	CHECK(drive_commit(&d, &lib, TEXT("2024-12-31")));
	drive_end(&d);
	library_free(&lib);
}

// The folder of the app had another name before: a journal in it counts.
static void test_old_folder(void)
{
	char old[400];
	char new[400];

	copy_tree(before, work);
	put(work, ".Recordbox/journal/journal.log", "B\nC\tnew.txt\n");
	put(work, "new.txt", "half");
	snprintf(old, sizeof(old), "%s/.PrepDeck", work);
	snprintf(new, sizeof(new), "%s/.Recordbox", work);
	CHECK(rename(new, old) == 0);
	CHECK(drive_recover(work) == DRIVE_UNDONE);
	CHECK(has(work, "new.txt", NULL) && has(work, ".PrepDeck", NULL) && same_tree(work, before));
	remove_tree(work);
}

static void test_changes(void)
{
	static const uint32_t histories[] = { 2, 9 };
	struct settings settings;
	struct drive_contents c;
	struct change_report r;
	char full[400];
	char done[400];
	uint32_t folder = 0;
	uint32_t track = 0;
	unsigned undone = 0;

	snprintf(full, sizeof(full), "%s/full", base);
	snprintf(done, sizeof(done), "%s/changed", base);
	make_full_drive(full);
	CHECK(contents_read(&c, full));
	CHECK(c.lib.track_count == 4 && c.lib.node_count == 2 && c.lib.history_count == 2);
	for (size_t i = 0; i < c.lib.node_count; i++)
		folder = c.lib.nodes[i].folder ? c.lib.nodes[i].id : folder;
	for (size_t i = 0; i < c.lib.track_count; i++) {
		if (!c.sources[i].len)
			track = c.lib.tracks[i].id;
		else
			CHECK(text_equal(c.sources[i], (struct text){ song[0], strlen(song[0]) }) || text_equal(c.sources[i], (struct text){ song[1], strlen(song[1]) }));
	}
	contents_free(&c);

	// The folder with its playlist and their tracks, a track, a history and the settings.
	settings_init(&settings);
	settings.values[SETTINGS_DEVICE][20] ^= 1;
	const struct change_request request = {
		.root = work, .nodes = &folder, .node_count = 1, .remove_unused = true, .tracks = &track, .track_count = 1,
		.histories = histories, .history_count = 1, .settings = &settings,
	};
	copy_tree(full, work);
	CHECK(change(&r, &request) && r.removed_lists == 2 && r.removed_tracks == 3);
	CHECK(contents_read(&c, work));
	CHECK(c.lib.track_count == 1 && c.lib.node_count == 0 && c.lib.history_count == 1 && c.lib.histories[0].id == 1 && c.lib.histories[0].entry_count == 1);
	CHECK(text_equal(c.lib.device_name, TEXT("Stick")));
	CHECK(c.lib.has_browse && c.lib.browse.categories[0] == 4 && c.lib.browse.categories[1] == 2 && c.lib.browse.sort_count == 3);
	contents_free(&c);
	CHECK(!has(work, "Contents/New/UnknownAlbum/a.mp3", "music a") && has(work, "PIONEER/Artwork/00001/a1.jpg", NULL));
	copy_tree(work, done);
	remove_tree(work);

	for (unsigned at = 1; ; at++) {
		copy_tree(full, work);
		stop_at = at;
		step = 0;
		const bool ok = change(&r, &request);
		stop_at = 0;
		if (ok)
			CHECK(same_tree(work, done));
		else if (same_tree(work, full))
			undone++;
		else
			CHECK(drive_recover(work) == DRIVE_FINISHED && same_tree(work, done));
		remove_tree(work);
		if (ok && at > step)
			break;
	}
	CHECK(undone > 20);
	remove_tree(done);

	// A history that is not there, and what is not there but does no harm.
	const uint32_t none = 99;
	copy_tree(full, work);
	CHECK(!change(&r, &(struct change_request){ .root = work, .tracks = &track, .track_count = 1, .histories = histories, .history_count = 2 }));
	CHECK(r.problem == CHANGE_NO_HISTORY && r.removed_tracks == 0 && same_tree(work, full));
	CHECK(change(&r, &(struct change_request){ .root = work, .tracks = &none, .track_count = 1, .nodes = &none, .node_count = 1 }) && r.removed_tracks == 0 && r.removed_lists == 0);

	// The newer database can still use the files.
	put(work, "PIONEER/rekordbox/exportLibrary.db", "other");
	CHECK(change(&r, &(struct change_request){ .root = work, .nodes = &folder, .node_count = 1, .remove_unused = true }) && r.removed_tracks == 2);
	CHECK(has(work, "Contents/New/UnknownAlbum/a.mp3", "music a"));

	// A damaged database.
	put(work, "PIONEER/rekordbox/export.pdb", "damaged");
	CHECK(!change(&r, &(struct change_request){ .root = work }) && r.problem == CHANGE_UNREADABLE);
	CHECK(has(work, "PIONEER/rekordbox/export.pdb", "damaged") && has(work, ".Recordbox/journal/journal.log", NULL));
	CHECK(!contents_read(&c, work) && strstr(c.error, "export.pdb"));
	contents_free(&c);
	CHECK(!change(&r, &(struct change_request){ .root = "/nonexistent" }) && r.problem == CHANGE_FAILED && strstr(r.error, "/nonexistent"));
	CHECK(!contents_read(&c, "/nonexistent") && strstr(c.error, "/nonexistent"));
	contents_free(&c);
	remove_tree(work);
	remove_tree(full);
}

static bool find_names(struct unused_files *u, const char *const *names, size_t count)
{
	bool same = u->count == count;

	for (size_t i = 0; same && i < count; i++)
		same = text_equal(u->list[i].path, (struct text){ names[i], strlen(names[i]) });
	return same;
}

static void test_unused(void)
{
	static const char *const names[] = { "/Contents/A/z.mp3", "/Contents/A-b/old.mp3", "/Contents/new/A.MP3", "/PIONEER/Artwork/x.jpg", "/PIONEER/USBANLZ/P0/ANLZ0000.EXT" };
	const size_t count = sizeof(names) / sizeof(*names);
	struct unused_files u;
	char full[400];
	char link[500];

	snprintf(full, sizeof(full), "%s/full", base);
	make_full_drive(full);
	copy_tree(full, work);

	// What tracks use is not listed, also when it is spelled in capitals.
	CHECK(unused_find(&u, work, NULL));
	const size_t before_count = u.count;
	unused_free(&u);
	snprintf(link, sizeof(link), "%s/Contents/New", work);
	char upper[500];
	snprintf(upper, sizeof(upper), "%s/Contents/NEW", work);
	CHECK(rename(link, upper) == 0);
	CHECK(unused_find(&u, work, NULL) && u.count == before_count);
	unused_free(&u);
	CHECK(rename(upper, link) == 0);

	// The other files of the made-up drive have no track.
	CHECK(unused_find(&u, work, NULL));
	struct text *old = calloc(u.count + 1, sizeof(*old));
	for (size_t i = 0; old && i < u.count; i++)
		old[i] = u.list[i].path;
	struct unused_files gone;
	CHECK(unused_delete(&gone, work, NULL, old, u.count) && gone.count == u.count);
	unused_free(&gone);
	unused_free(&u);
	free(old);
	CHECK(unused_find(&u, work, NULL) && u.count == 0);
	unused_free(&u);

	for (size_t i = 0; i < count; i++)
		put(work, names[i] + 1, "12345");
	put(work, "Contents/A/.DS_Store", "x");
	put(work, "Contents/A/._z.mp3", "x");
	snprintf(link, sizeof(link), "%s/Contents/link", work);
	CHECK(symlink(host, link) == 0);
	CHECK(unused_find(&u, work, NULL) && find_names(&u, names, count) && u.list[0].size == 5);
	unused_free(&u);

	// Only what was asked for goes, and never what is in use or elsewhere.
	const struct text ask[] = { TEXT("/Contents/A-b/old.mp3"), TEXT("/Contents/New/UnknownAlbum/a.mp3"), TEXT("/../host/a.mp3"), TEXT("/Contents/link/a.mp3"), TEXT("/PIONEER/USBANLZ/P0/ANLZ0000.EXT") };
	CHECK(unused_delete(&u, work, NULL, ask, 5) && u.count == 2);
	unused_free(&u);
	CHECK(has(work, "Contents/A-b", NULL) && has(work, "PIONEER/USBANLZ/P0", NULL) && has(work, "Contents/New/UnknownAlbum/a.mp3", "music a") && has(host, "a.mp3", "music a"));
	CHECK(unlink(link) == 0);

	// When it cannot be known what is in use, nothing is unused.
	put(work, ".Recordbox/journal/journal.log", "B\n");
	CHECK(!unused_find(&u, work, NULL) && u.count == 0 && strstr(u.error, "not finished"));
	unused_free(&u);
	CHECK(!unused_delete(&u, work, NULL, ask, 5) && u.count == 0);
	unused_free(&u);
	CHECK(drive_recover(work) == DRIVE_UNDONE);
	put(work, "PIONEER/rekordbox/exportLibrary.db", "other");
	CHECK(!unused_find(&u, work, NULL) && strstr(u.error, "newer database"));
	unused_free(&u);
	snprintf(link, sizeof(link), "%s/PIONEER/rekordbox/exportLibrary.db", work);
	CHECK(unlink(link) == 0);
	put(work, "PIONEER/rekordbox/export.pdb", "damaged");
	CHECK(!unused_find(&u, work, NULL) && strstr(u.error, "export.pdb"));
	unused_free(&u);
	snprintf(link, sizeof(link), "%s/PIONEER/rekordbox/export.pdb", work);
	CHECK(unlink(link) == 0);
	CHECK(!unused_delete(&u, work, NULL, ask, 5) && strstr(u.error, "no library") && has(work, "Contents/A/z.mp3", "12345"));
	unused_free(&u);
	remove_tree(work);
	remove_tree(full);
}

// Gives a file on the drive another time, in seconds from now.
static void set_time(const char *root, const char *path, int seconds)
{
	char full[DRIVE_PATH];
	struct timespec t[2];

	snprintf(full, sizeof(full), "%s/%s", root, path);
	clock_gettime(CLOCK_REALTIME, &t[0]);
	t[0].tv_sec += seconds;
	t[1] = t[0];
	CHECK(utimensat(AT_FDCWD, full, t, 0) == 0);
}

// Writes the analysis files of a track with a cue at another place, as a player would.
static void move_cue(const char *root, struct text analyze_path, uint64_t us)
{
	static const char *const extensions[] = { "DAT", "EXT", "2EX" };
	const struct analysis_wave wave = {
		.blue = pattern, .small = pattern, .rgb = pattern, .bands = pattern,
		.blue_detail = pattern, .blue_count = 1000, .rgb_detail = pattern, .bands_detail = pattern, .detail_count = 1000,
	};
	const struct analysis_cue cue = { .slot = 1, .start_us = us, .end_us = us + 2000000, .active_loop = true, .comment = TEXT("Player") };
	const struct analysis a = { .path = TEXT("/x.mp3"), .cues = &cue, .cue_count = 1, .wave = &wave };
	struct buf out[ANALYSIS_FILES] = { { 0 } };

	CHECK(analysis_write(out, &a) == ANLZ_OK);
	for (size_t i = 0; i < ANALYSIS_FILES; i++) {
		char full[DRIVE_PATH];

		snprintf(full, sizeof(full), "%s%.*s%s", root, (int)(analyze_path.len - 3), analyze_path.s, extensions[i]);
		unlink(full);
		CHECK(file_write_new(full, &out[i]));
		buf_free(&out[i]);
	}
}

static void test_edits(void)
{
	struct cue_edits e;
	struct drive_contents c;
	struct text moved[2];
	size_t n = 0;

	make_full_drive(work);
	set_time(work, ".Recordbox/cues.json", -60);
	CHECK(edits_find(&e, work) && e.count == 0);
	edits_free(&e);

	CHECK(contents_read(&c, work));
	for (size_t i = 0; i < c.lib.track_count; i++) {
		if (c.sources[i].len && n < 2)
			moved[n++] = c.lib.tracks[i].analyze_path;
	}
	CHECK(n == 2);
	move_cue(work, moved[0], 3000000);
	move_cue(work, moved[1], 4000000);
	contents_free(&c);
	CHECK(edits_find(&e, work) && e.count == 2);
	if (e.count == 2) {
		const struct cue_edit *a = &e.list[0];

		CHECK(a->cues.count == 1 && a->cues.list[0].slot == 1 && a->cues.list[0].active_loop && text_equal(a->cues.list[0].comment, TEXT("Player")));
		CHECK(a->source.len && a->exported.len == CUES_CODE - 1 && strcmp(a->now, e.list[1].now) != 0);
		CHECK(edits_taken(work, &(struct record){ a->path, { a->now, strlen(a->now) } }, 1));
	}
	edits_free(&e);

	// The other one is still found.
	CHECK(edits_find(&e, work) && e.count == 1);
	edits_free(&e);

	// Files that are not newer than the export are not read.
	set_time(work, ".Recordbox/cues.json", 60);
	CHECK(edits_find(&e, work) && e.count == 0);
	edits_free(&e);
	put(work, "PIONEER/rekordbox/export.pdb", "damaged");
	CHECK(!edits_find(&e, work) && strstr(e.contents.error, "export.pdb"));
	edits_free(&e);
	CHECK(!edits_taken("/nonexistent", NULL, 0));
	remove_tree(work);
}

static void test_player_settings(void)
{
	struct settings s;
	struct settings mine;
	struct buf file = { 0 };
	bool found[SETTINGS_FILES];
	char path[400];

	mkdir(work, 0777);
	settings_init(&s);
	contents_settings(&s, found, work);
	CHECK(!found[0] && !found[1] && !found[2] && !found[3] && contents_delete_settings(work) == 0);

	mine = s;
	mine.values[SETTINGS_MY][10] ^= 1;
	mine.values[SETTINGS_DEVICE][20] ^= 1;
	put(work, "PIONEER/MYSETTING.DAT", "damaged");
	put(work, ".PIONEER/x", "");
	settings_write(&file, &mine, SETTINGS_MY);
	snprintf(path, sizeof(path), "%s/.PIONEER/MYSETTING.DAT", work);
	CHECK(file_write_new(path, &file));
	file.len = 0;
	settings_write(&file, &mine, SETTINGS_DEVICE);
	snprintf(path, sizeof(path), "%s/PIONEER/DEVSETTING.DAT", work);
	CHECK(file_write_new(path, &file));
	buf_free(&file);

	contents_settings(&s, found, work);
	CHECK(contents_has_settings(work));
	CHECK(found[SETTINGS_MY] && !found[SETTINGS_MY2] && found[SETTINGS_DEVICE] && !found[SETTINGS_MIXER] && memcmp(&s, &mine, sizeof(s)) == 0);
	CHECK(contents_delete_settings(work) == 2 && !has(work, "PIONEER/MYSETTING.DAT", "damaged"));
	CHECK(!contents_has_settings(work));
	contents_settings(&s, found, work);
	CHECK(!found[SETTINGS_MY] && found[SETTINGS_DEVICE]);
	remove_tree(work);
}

static void test_import(void)
{
	static const char song_path[] = "/Contents/New/UnknownAlbum/a.mp3";
	const struct text path = TEXT(song_path);
	struct import_report r;
	struct drive_contents c;
	char to[400];
	char link[500];
	uint64_t total;
	uint64_t available;

	make_full_drive(work);
	snprintf(to, sizeof(to), "%s/music", base);
	CHECK(import_music(&r, work, path, TEXT("AC/DC"), TEXT(""), to) && !r.reused);
	CHECK(has(to, "AC_DC/UnknownAlbum/a.mp3", "music a") && has(to, "AC_DC/UnknownAlbum/a.mp3.part", NULL));
	CHECK(import_music(&r, work, path, TEXT("AC/DC"), TEXT(""), to) && r.reused);
	put(to, "AC_DC/UnknownAlbum/a.mp3", "something else");
	CHECK(import_music(&r, work, path, TEXT("AC/DC"), TEXT(""), to) && !r.reused && strstr(r.file, "/a (2).mp3"));
	CHECK(has(to, "AC_DC/UnknownAlbum/a.mp3", "something else") && has(to, "AC_DC/UnknownAlbum/a (2).mp3", "music a"));

	// Nothing that is not on the drive.
	CHECK(!import_music(&r, work, TEXT("/Contents/none.mp3"), TEXT(""), TEXT(""), to) && r.missing);
	CHECK(!import_music(&r, work, TEXT("/../host/a.mp3"), TEXT(""), TEXT(""), to) && r.missing);
	snprintf(link, sizeof(link), "%s/Contents/link.mp3", work);
	CHECK(symlink(song[0], link) == 0);
	CHECK(!import_music(&r, work, TEXT("/Contents/link.mp3"), TEXT(""), TEXT(""), to) && r.missing);
	snprintf(link, sizeof(link), "%s/x.mp3", to);
	CHECK(!import_file(&r, work, TEXT("/Contents/link.mp3"), link) && !import_file(&r, work, TEXT("/../host/a.mp3"), link) && has(to, "x.mp3", NULL));
	CHECK(import_file(&r, work, path, link) && has(to, "x.mp3", "music a"));

	CHECK(contents_read(&c, work));
	for (size_t i = 0; i < c.lib.track_count; i++) {
		if (c.sources[i].len) {
			snprintf(link, sizeof(link), "%s/analysis", to);
			CHECK(import_analysis(&r, work, c.lib.tracks[i].analyze_path, link));
			CHECK(count_entries(link) == 4 && !has(to, "analysis/ANLZ0000.DAT", NULL));
		}
	}
	contents_free(&c);
	CHECK(!import_analysis(&r, work, TEXT("/Contents/a.DAT"), link) && r.missing);
	CHECK(drive_space(work, &total, &available) && total >= available && total > 0 && !drive_space("/nonexistent", &total, &available));
	remove_tree(to);
	remove_tree(work);
}

int main(int argc, char **argv)
{
	if (argc == 3 && strcmp(argv[1], "make") == 0)
		return make_drive(argv[2]) ? 0 : 1;
	if (argc == 4 && strcmp(argv[1], "change") == 0) {
		struct drive d;

		crash = true;
		stop_at = (unsigned)strtoul(argv[3], NULL, 10);
		return change_drive(argv[2], &d) ? 0 : 1;
	}
	if (argc != 1)
		return 2;

	const char *tmp = getenv("TMPDIR");
	snprintf(base, sizeof(base), "%s/test_drive.XXXXXX", tmp ? tmp : "/tmp");
	if (!mkdtemp(base)) {
		perror(base);
		return 2;
	}
	snprintf(before, sizeof(before), "%s/before", base);
	snprintf(after, sizeof(after), "%s/after", base);
	snprintf(work, sizeof(work), "%s/work", base);

	snprintf(host, sizeof(host), "%s/host", base);
	snprintf(song[0], sizeof(song[0]), "%s/a.mp3", host);
	snprintf(song[1], sizeof(song[1]), "%s/b.mp3", host);
	put(base, "host/a.mp3", "music a");
	put(base, "host/b.mp3", "music b");

	struct drive d;
	mkdir(before, 0777);
	CHECK(make_drive(before));
	CHECK(has(before, "Contents/AC_DC/Live_/song-1.mp3", "music of the first track"));
	copy_tree(before, after);
	CHECK(change_drive(after, &d));
	CHECK(!same_tree(before, after));
	CHECK(has(after, "PIONEER/MYSETTING.DAT", "new settings") && has(after, "Contents/old", NULL));
	CHECK(has(after, "Contents/AC_DC/Live_/song-2.mp3", "music of the first track"));

	if (!failures) {
		test_crashes();
		test_failures();
		test_misuse();
		test_foreign_journal();
		test_backups();
		test_settings();
		test_export_failures();
		test_export_refusals();
		test_foreign_database();
		test_old_folder();
		test_changes();
		test_notes();
		test_drive_notes();
		test_unused();
		test_edits();
		test_player_settings();
		test_import();
	}
	remove_tree(base);
	if (failures) {
		fprintf(stderr, "%d checks failed\n", failures);
		return 1;
	}
	printf("ok (drive)\n");
	return 0;
}
