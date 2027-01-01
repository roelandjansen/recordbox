#define _GNU_SOURCE
#define _FILE_OFFSET_BITS 64

#include "backup.h"

#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#include "database.h"
#include "database_file.h"
#include "files.h"
#include "json.h"
#include "zip.h"

#define FORMAT 1
#define PART 1048576				// bytes that are copied at once
#define MAX_MANIFEST 0x40000000

// Where a file is while it is not complete.
#define PARTIAL ".partial"
#define SNAPSHOT ".snapshot.db"

#define NO_BACKUP "This file is not a recordbox library backup."

//
// Errors and paths
//

static void add(struct buf *out, const char *s)
{
	buf_add(out, s, strlen(s));
}

static void add_text(struct buf *out, struct text t)
{
	buf_add(out, t.s, t.len);
}

static bool say(struct buf *error, const char *text)
{
	if (error)
		add(error, text);
	return false;
}

// "what path: reason in errno"
static bool say_why(struct buf *error, const char *what, const char *path)
{
	const int why = errno;

	say(error, what);
	say(error, " ");
	say(error, path);
	say(error, ": ");
	return say(error, strerror(why));
}

static struct text of(const struct buf *b)
{
	return (struct text){ (const char *)b->data, b->len };
}

// A path of up to three parts, which ends with a 0 that is not in its length.
static bool make_path(struct buf *out, struct text a, const char *b, struct text c)
{
	out->len = 0;
	add_text(out, a);
	add(out, b);
	add_text(out, c);
	buf_add_u8(out, 0);
	if (out->failed) {
		errno = ENOMEM;
		return false;
	}
	out->len--;
	return true;
}

static const char *path_of(const struct buf *b)
{
	return (const char *)b->data;
}

static bool is_there(const char *path)
{
	struct stat s;

	return lstat(path, &s) == 0;
}

// Makes the folders of a path that are not there; with `last` also what is behind the last "/".
static bool make_folders(struct buf *path, bool last)
{
	char *const s = (char *)path->data;

	for (size_t i = 1; i <= path->len; i++) {
		const char was = s[i];

		if (was != '/' && !(was == 0 && last))
			continue;
		s[i] = 0;
		if (mkdir(s, 0777) != 0 && errno != EEXIST) {
			s[i] = was;
			return false;
		}
		s[i] = was;
	}
	return true;
}

static void remove_file(const struct buf *path)
{
	const int why = errno;

	if (path->len)
		unlink(path_of(path));
	errno = why;
}

//
// Progress
//

struct work {
	const struct backup_request *r;
	struct buf *error;
	uint64_t done;
	uint64_t total;
	struct text what;
	bool stopped;
};

static bool report(struct work *w)
{
	if (!w->stopped && !w->r->progress(w->r->context, w->done < w->total ? w->done : w->total, w->total, w->what))
		w->stopped = true;
	return !w->stopped;
}

static bool now(struct work *w, struct text what)
{
	w->what = what;
	return report(w);
}

static bool moved_on(struct work *w, uint64_t bytes)
{
	w->done += bytes;
	return report(w);
}

static enum backup_result result_of(const struct work *w, bool done)
{
	return done ? BACKUP_DONE : w->stopped ? BACKUP_CANCELLED : BACKUP_FAILED;
}

//
// What is in a backup
//

static void now_as_text(struct buf *out)
{
	const time_t t = time(NULL);
	struct tm local;
	char s[40] = "";
	size_t len = 0;

	if (localtime_r(&t, &local))
		len = strftime(s, sizeof(s), "%Y-%m-%dT%H:%M:%S%z", &local);
	// +0100 is +01:00 here.
	if (len > 2) {
		buf_add(out, s, len - 2);
		add(out, ":");
		buf_add(out, s + len - 2, 2);
	}
}

struct manifest {
	struct backup_contents *c;
	struct buf app;
	int64_t format;
	bool has_format;
};

static bool read_count(struct json *in, uint64_t *n)
{
	int64_t v;

	if (!json_whole(in, 0, INT64_MAX, &v))
		return false;
	*n = (uint64_t)v;
	return true;
}

// The music is in `list` as its path and its name in the zip file, each with a 0 behind it.
static bool read_music(void *context, struct json *in)
{
	struct backup_contents *c = context;
	struct buf text = { 0 };
	bool ok = json_take(in, '[');

	for (size_t i = 0; ok && i < 2; i++) {
		text.len = 0;
		ok = (i == 0 || json_take(in, ',')) && json_text(in, &text) && !text.failed && !(text.len && memchr(text.data, 0, text.len));
		if (ok) {
			buf_add(&c->list, text.data, text.len);
			buf_add_u8(&c->list, 0);
		}
	}
	buf_free(&text);
	c->music++;
	return ok && json_take(in, ']') && !c->list.failed;
}

static bool count_missing(void *context, struct json *in)
{
	struct backup_contents *c = context;

	c->missing++;
	return json_text(in, NULL);
}

static bool manifest_field(void *context, struct text name, struct json *in)
{
	struct manifest *m = context;

	if (text_equal(name, TEXT("app")))
		return json_text(in, &m->app);
	if (text_equal(name, TEXT("format")))
		return m->has_format = json_whole(in, 0, UINT32_MAX, &m->format);
	if (text_equal(name, TEXT("created")))
		return json_text(in, &m->c->created);
	if (text_equal(name, TEXT("tracks")))
		return read_count(in, &m->c->tracks);
	if (text_equal(name, TEXT("artwork_files")))
		return read_count(in, &m->c->pictures);
	if (text_equal(name, TEXT("music")))
		return json_list(in, read_music, m->c);
	if (text_equal(name, TEXT("music_missing")))
		return json_list(in, count_missing, m->c);
	return json_skip(in);
}

static bool take_bytes(void *context, const uint8_t *data, size_t len)
{
	struct buf *out = context;

	buf_add(out, data, len);
	return !out->failed;
}

static bool read_contents(const struct zip *z, struct backup_contents *c, struct buf *error)
{
	const struct zip_entry *e = zip_find(z, TEXT("manifest.json"));
	struct manifest m = { .c = c };
	struct buf text = { 0 };
	struct json in;
	bool ok = false;

	if (!e)
		return say(error, NO_BACKUP);
	if (e->size <= MAX_MANIFEST && zip_read(z, e, take_bytes, &text) == ZIP_OK && text.len) {
		in = (struct json){ text.data, text.data + text.len };
		ok = json_object(&in, manifest_field, &m) && json_end(&in) && m.has_format && !m.app.failed && !c->created.failed && !c->list.failed;
	}
	// (Those of older versions have a capital.)
	if (!ok)
		say(error, "The backup's contents list cannot be read.");
	else if (!text_same_letters(of(&m.app), TEXT("recordbox")))
		ok = say(error, NO_BACKUP);
	else if (m.format > FORMAT)
		ok = say(error, "This backup was made by a newer version of recordbox.");
	else if (!zip_find(z, TEXT("library.db")))
		ok = say(error, "The backup has no database file.");
	buf_free(&m.app);
	buf_free(&text);
	return ok;
}

static bool open_backup(struct text archive, struct zip *z, struct backup_contents *c, struct buf *error)
{
	struct buf path = { 0 };
	bool done;

	*z = (struct zip){ .fd = -1 };
	if (!make_path(&path, archive, "", TEXT(""))) {
		done = say(error, "out of memory");
	} else {
		errno = 0;
		done = zip_open(z, path_of(&path));
		if (!done && z->fd < 0)
			say_why(error, "could not open", path_of(&path));
		else if (!done)
			say(error, NO_BACKUP);
	}
	buf_free(&path);
	return done && read_contents(z, c, error);
}

bool backup_read(struct text archive, struct backup_contents *contents, struct buf *error)
{
	struct zip z;
	const bool done = open_backup(archive, &z, contents, error);

	zip_close(&z);
	return done;
}

void backup_free_contents(struct backup_contents *c)
{
	buf_free(&c->created);
	buf_free(&c->list);
	*c = (struct backup_contents){ 0 };
}

//
// Making one
//

struct maker {
	struct work w;
	struct zip_writer zip;
	struct backup_contents *c;
	struct buf partial;			// path
	struct buf snapshot;		// path
	struct buf tracks;			// paths, each with a 0 behind it
	struct buf pictures;		// names in the folder, each with a 0 behind it
	struct buf missing;			// JSON
	struct buf music;			// JSON
	struct buf path;
	struct buf name;
	uint8_t *part;
	int64_t version;
};

static bool no_memory(struct work *w)
{
	return say(w->error, "out of memory");
}

static bool zip_failed(struct maker *m)
{
	return say_why(m->w.error, "could not write", path_of(&m->partial));
}

enum added {
	ADDED,
	UNREADABLE,					// the reason is in errno
	STOPPED,					// or the backup could not be written
};

static enum added add_open_file(struct maker *m, int fd, struct text name)
{
	if (!zip_begin(&m->zip, name)) {
		zip_failed(m);
		return STOPPED;
	}
	for (;;) {
		const ssize_t n = read(fd, m->part, PART);

		if (n < 0 && errno == EINTR)
			continue;
		if (n < 0)
			return UNREADABLE;
		if (n == 0)
			break;
		if (!zip_add(&m->zip, m->part, (size_t)n)) {
			zip_failed(m);
			return STOPPED;
		}
		if (!moved_on(&m->w, (uint64_t)n))
			return STOPPED;
	}
	if (!zip_end(&m->zip)) {
		zip_failed(m);
		return STOPPED;
	}
	return ADDED;
}

static enum added add_file(struct maker *m, const char *path, struct text name)
{
	const int fd = open(path, O_RDONLY | O_CLOEXEC);
	enum added r;
	int why;

	if (fd < 0)
		return UNREADABLE;
	r = add_open_file(m, fd, name);
	why = errno;
	close(fd);
	errno = why;
	return r;
}

static bool add_bytes(struct maker *m, struct text name, struct text bytes)
{
	return (zip_begin(&m->zip, name) && zip_add(&m->zip, bytes.s, bytes.len) && zip_end(&m->zip)) || zip_failed(m);
}

static bool is_utf8(const char *s)
{
	for (size_t left = strlen(s); left;) {
		uint32_t cp;
		size_t bad;
		const size_t n = utf8_decode((const uint8_t *)s, left, &cp, &bad);

		if (!n)
			return false;
		s += n;
		left -= n;
	}
	return true;
}

// The size when it is a file, and else 0.
static bool file_size(const char *path, uint64_t *size)
{
	struct stat s;
	const bool is = stat(path, &s) == 0 && S_ISREG(s.st_mode);

	*size = is ? (uint64_t)s.st_size : 0;
	return is;
}

// A copy that is complete: it has what is in the write-ahead log too. Then reads what the backup needs to know.
static bool take_library(struct maker *m, struct buf *prefs)
{
	const struct text snapshot = of(&m->snapshot);
	struct sqlite3 *db = NULL;
	struct sqlite3_stmt *rows;
	struct db_track t;
	enum db_step step;
	bool done;

	unlink(path_of(&m->snapshot));
	done = db_open_copy(m->w.r->library, &db, m->w.error) && db_copy(db, snapshot, m->w.error);
	db_close(db);
	db = NULL;
	if (!done || !db_open_copy(snapshot, &db, m->w.error))
		return false;
	m->version = db_version(db);
	rows = db_tracks(db);
	while ((step = db_next_track(rows, &t)) == DB_ROW) {
		m->c->tracks++;
		if (m->w.r->music) {
			add_text(&m->tracks, t.texts[DB_PATH]);
			buf_add_u8(&m->tracks, 0);
		}
	}
	db_end(rows);
	done = step == DB_END || say(m->w.error, "the tracks of the library could not be read");
	if (!db_setting(db, TEXT("prefs"), prefs))
		prefs->len = 0;
	db_close(db);
	return done && (!(m->tracks.failed || prefs->failed) || no_memory(&m->w));
}

// The names of the pictures, and the size of everything.
static bool find_files(struct maker *m)
{
	DIR *d;
	uint64_t size;

	file_size(path_of(&m->snapshot), &m->w.total);
	if (!make_path(&m->path, m->w.r->pictures, "", TEXT("")))
		return no_memory(&m->w);
	d = opendir(path_of(&m->path));
	if (d) {
		for (const struct dirent *e; (e = readdir(d));) {
			if (!make_path(&m->path, m->w.r->pictures, "/", (struct text){ e->d_name, strlen(e->d_name) }))
				break;
			if (!is_utf8(e->d_name) || !file_size(path_of(&m->path), &size))
				continue;
			m->w.total += size;
			buf_add(&m->pictures, e->d_name, strlen(e->d_name) + 1);
		}
		closedir(d);
	}
	for (size_t at = 0; at < m->tracks.len; at += strlen((const char *)m->tracks.data + at) + 1) {
		file_size((const char *)m->tracks.data + at, &size);
		m->w.total += size;
	}
	return !(m->pictures.failed || m->path.failed) || no_memory(&m->w);
}

static bool add_pictures(struct maker *m)
{
	for (size_t at = 0; at < m->pictures.len;) {
		const char *s = (const char *)m->pictures.data + at;
		const struct text name = { s, strlen(s) };
		enum added r;

		if (!make_path(&m->path, m->w.r->pictures, "/", name) || !make_path(&m->name, TEXT("artwork/"), "", name))
			return no_memory(&m->w);
		if (!now(&m->w, TEXT("Analysis and image files")))
			return false;
		r = add_file(m, path_of(&m->path), of(&m->name));
		if (r == UNREADABLE)
			return say_why(m->w.error, "could not read", path_of(&m->path));
		if (r != ADDED)
			return false;
		m->c->pictures++;
		at += name.len + 1;
	}
	return true;
}

static void add_to_list(struct buf *list, struct text path)
{
	if (list->len)
		add(list, ",");
	add(list, "\n    ");
	json_write_text(list, path);
}

static bool add_music(struct maker *m)
{
	uint64_t number = 0;

	for (size_t at = 0; at < m->tracks.len; number++) {
		const char *path = (const char *)m->tracks.data + at;
		const struct text whole = { path, strlen(path) };
		struct text name = text_file_name(whole);
		char folder[32];
		uint64_t size;
		enum added r = UNREADABLE;
		const uint64_t before = m->w.done;

		at += whole.len + 1;
		if (!name.len)
			name = TEXT("track");
		snprintf(folder, sizeof(folder), "music/%llu/", (unsigned long long)number);
		if (!make_path(&m->name, TEXT(""), folder, name))
			return no_memory(&m->w);
		if (!now(&m->w, name))
			return false;
		if (file_size(path, &size))
			r = add_file(m, path, of(&m->name));
		if (r == STOPPED)
			return false;
		if (r == ADDED) {
			struct buf *list = &m->music;

			add(list, list->len ? ",\n    [" : "\n    [");
			json_write_text(list, whole);
			add(list, ", ");
			json_write_text(list, of(&m->name));
			add(list, "]");
			m->c->music++;
			continue;
		}
		// One that can not be read does not stop the backup.
		if (m->zip.open && !zip_undo(&m->zip))
			return zip_failed(m);
		m->w.done = before + size;
		add_to_list(&m->missing, whole);
		m->c->missing++;
	}
	return true;
}

static void write_whole(struct buf *out, const char *name, uint64_t n)
{
	add(out, ",\n  \"");
	add(out, name);
	add(out, "\": ");
	json_write_whole(out, (int64_t)n);
}

static bool add_contents(struct maker *m)
{
	struct buf out = { 0 };
	bool done;

	now_as_text(&m->c->created);
	add(&out, "{\n  \"app\": \"recordbox\"");
	write_whole(&out, "format", FORMAT);
	add(&out, ",\n  \"created\": ");
	json_write_text(&out, of(&m->c->created));
	add(&out, ",\n  \"schema\": ");
	json_write_whole(&out, m->version);
	write_whole(&out, "tracks", m->c->tracks);
	write_whole(&out, "artwork_files", m->c->pictures);
	add(&out, ",\n  \"music\": [");
	add_text(&out, of(&m->music));
	add(&out, "],\n  \"music_missing\": [");
	add_text(&out, of(&m->missing));
	add(&out, "]\n}\n");
	if (out.failed || m->music.failed || m->missing.failed || m->c->created.failed)
		done = no_memory(&m->w);
	else
		done = add_bytes(m, TEXT("manifest.json"), of(&out));
	buf_free(&out);
	return done;
}

static bool make_backup(struct maker *m, uint64_t *size)
{
	struct buf prefs = { 0 };
	struct text folder;
	enum added r = STOPPED;
	bool done;

	m->part = malloc(PART);
	if (!m->part || !make_path(&m->partial, m->w.r->archive, PARTIAL, TEXT("")) || !make_path(&m->snapshot, m->w.r->archive, SNAPSHOT, TEXT("")))
		return no_memory(&m->w);
	m->w.total = 1;
	done = now(&m->w, TEXT("Preparing backup...")) && take_library(m, &prefs) && report(&m->w);
	m->w.total = 0;
	done = done && find_files(m) && (zip_create(&m->zip, path_of(&m->partial)) || zip_failed(m)) && now(&m->w, TEXT("Database file"));
	if (done) {
		r = add_file(m, path_of(&m->snapshot), TEXT("library.db"));
		if (r == UNREADABLE)
			say_why(m->w.error, "could not read", path_of(&m->snapshot));
	}
	// The contents come last: a backup without them is not complete.
	done = done && r == ADDED && (!prefs.len || add_bytes(m, TEXT("preferences.json"), of(&prefs))) && add_pictures(m) && add_music(m) && add_contents(m);
	buf_free(&prefs);
	if (!done)
		return false;
	if (!zip_finish(&m->zip))
		return zip_failed(m);
	*size = 0;
	file_size(path_of(&m->partial), size);
	if (!make_path(&m->path, m->w.r->archive, "", TEXT("")))
		return no_memory(&m->w);
	if (rename(path_of(&m->partial), path_of(&m->path)) != 0)
		return say_why(m->w.error, "could not make", path_of(&m->path));
	folder = text_file_name(of(&m->path));
	if (folder.s > path_of(&m->path)) {
		m->path.data[folder.s - path_of(&m->path)] = 0;
		files_sync_folder(path_of(&m->path));
	}
	m->w.done = m->w.total;
	m->w.what = TEXT("");
	// (It is there: too late to stop.)
	m->w.r->progress(m->w.r->context, m->w.total, m->w.total, m->w.what);
	return true;
}

enum backup_result backup_write(const struct backup_request *r, struct backup_contents *contents, uint64_t *size, struct buf *error)
{
	struct maker m = { .w = { .r = r, .error = error }, .zip = { .fd = -1 }, .c = contents };
	const bool done = make_backup(&m, size);

	zip_close_writer(&m.zip);
	if (!done)
		remove_file(&m.partial);
	remove_file(&m.snapshot);
	free(m.part);
	buf_free(&m.partial);
	buf_free(&m.snapshot);
	buf_free(&m.tracks);
	buf_free(&m.pictures);
	buf_free(&m.missing);
	buf_free(&m.music);
	buf_free(&m.path);
	buf_free(&m.name);
	return result_of(&m.w, done);
}

//
// Putting one back
//

struct target {
	struct work *w;
	int fd;
	bool failed;				// in writing; the reason is in errno
};

static bool take_part(void *context, const uint8_t *data, size_t len)
{
	struct target *t = context;

	if (!files_write(t->fd, data, len)) {
		t->failed = true;
		return false;
	}
	return moved_on(t->w, len);
}

// Gives a file its name, when nothing has that yet.
static bool publish(const char *from, const char *to)
{
	if (renameat2(AT_FDCWD, from, AT_FDCWD, to, RENAME_NOREPLACE) == 0)
		return true;
	// Not every filesystem can do this.
	if (errno != EINVAL && errno != ENOSYS)
		return false;
	if (is_there(to)) {
		errno = EEXIST;
		return false;
	}
	return rename(from, to) == 0;
}

// Unpacks one file to a place where there is none. Nothing is left when it fails.
static bool unpack_file(struct work *w, const struct zip *z, const struct zip_entry *e, struct buf *path, struct buf *error)
{
	struct buf partial = { 0 };
	struct target t = { .w = w };
	enum zip_result r;
	bool done;

	if (!make_path(&partial, of(path), PARTIAL, TEXT(""))) {
		buf_free(&partial);
		return say(error, "out of memory");
	}
	if (!make_folders(path, false)) {
		buf_free(&partial);
		return say_why(error, "could not make the folder of", path_of(path));
	}
	// What is there is of an earlier time that was cut off.
	unlink(path_of(&partial));
	t.fd = open(path_of(&partial), O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0666);
	if (t.fd < 0) {
		buf_free(&partial);
		return say_why(error, "could not write", path_of(path));
	}
	r = zip_read(z, e, take_part, &t);
	done = r == ZIP_OK;
	if (r == ZIP_DAMAGED)
		say(error, "The backup is damaged.");
	else if (r == ZIP_UNREADABLE)
		say_why(error, "could not read the backup for", path_of(path));
	else if (t.failed)
		say_why(error, "could not write", path_of(path));
	if (done && fsync(t.fd) != 0)
		done = say_why(error, "could not write", path_of(path));
	if (close(t.fd) != 0 && done)
		done = say_why(error, "could not write", path_of(path));
	// (Somebody else made the file meanwhile: then that one stays.)
	if (done && !publish(path_of(&partial), path_of(path)) && errno != EEXIST)
		done = say_why(error, "could not write", path_of(path));
	remove_file(&partial);
	buf_free(&partial);
	return done;
}

// Removes the library and what goes with it from the folder to work in, and the folder when nothing else is in it.
static void clear_folder(struct text folder)
{
	struct buf path = { 0 };
	DIR *d = NULL;

	if (make_path(&path, folder, "", TEXT("")))
		d = opendir(path_of(&path));
	if (d) {
		for (const struct dirent *e; (e = readdir(d));) {
			const struct text name = { e->d_name, strlen(e->d_name) };

			if (text_starts_with(name, TEXT("library.")) && make_path(&path, folder, "/", name))
				unlink(path_of(&path));
		}
		closedir(d);
		if (make_path(&path, folder, "", TEXT("")))
			rmdir(path_of(&path));
	}
	buf_free(&path);
}

// Checks the library, and brings an older one up to date.
static bool make_usable(struct text path, struct text pictures, struct buf *error)
{
	struct sqlite3 *db = NULL;
	bool done;

	switch (db_check(path)) {
	case DB_SOUND:
		break;
	case DB_OTHER:
		return say(error, "The backup's database file is not a recordbox library.");
	default:
		return say(error, "The backup's database file is damaged.");
	}
	// The paths of pictures are complete ones: here they are in another folder.
	done = db_open(path, &db, error) && db_move_artwork(db, pictures, error) && db_make_single(db, error);
	db_close(db);
	return done;
}

// (In a zip file that was packed again, folders have a name too, with a "/" at the end.)
static struct text picture_name(const struct zip_entry *e)
{
	size_t at = e->name.len;

	if (!text_starts_with(e->name, TEXT("artwork/")))
		return (struct text){ 0 };
	while (e->name.s[at - 1] != '/')
		at--;

	const struct text name = { e->name.s + at, e->name.len - at };

	if (text_equal(name, TEXT(".")) || text_equal(name, TEXT("..")) || (name.len && memchr(name.s, 0, name.len)))
		return (struct text){ 0 };
	return name;
}

static bool restore_pictures(struct work *w, const struct zip *z, struct buf *path)
{
	for (size_t i = 0; i < z->count; i++) {
		const struct zip_entry *e = &z->entries[i];
		const struct text name = picture_name(e);

		if (!name.len)
			continue;
		if (!now(w, TEXT("Analysis and image files")))
			return false;
		if (!make_path(path, w->r->pictures, "/", name))
			return no_memory(w);
		if (is_there(path_of(path)))
			w->done += e->size;
		else if (!unpack_file(w, z, e, path, w->error))
			return false;
	}
	return true;
}

// Only music: a backup of somebody else must not be able to put a program or a setting somewhere.
static bool is_music(struct text path)
{
	static const char *const extensions[] = { "mp3", "m4a", "aac", "mp4", "wav", "aif", "aiff", "flac", "alac", "ogg" };
	const struct text extension = text_extension(text_file_name(path));

	for (size_t i = 0; i < sizeof(extensions) / sizeof(extensions[0]); i++) {
		if (text_same_letters(extension, (struct text){ extensions[i], strlen(extensions[i]) }))
			return true;
	}
	return false;
}

static bool restore_music(struct work *w, const struct zip *z, struct backup_unpacked *u, struct buf *path)
{
	const struct buf *list = &u->contents.list;

	for (size_t at = 0; at < list->len;) {
		const char *s = (const char *)list->data + at;
		const struct text to = { s, strlen(s) };
		const struct text name = { s + to.len + 1, strlen(s + to.len + 1) };
		const struct zip_entry *e = zip_find(z, name);
		const uint64_t before = w->done;

		at += to.len + name.len + 2;
		if (to.len == 0 || to.s[0] != '/' || is_there(to.s)) {
			w->done += e ? e->size : 0;
			continue;
		}
		if (!now(w, text_file_name(to)))
			return false;
		if (!make_path(path, to, "", TEXT("")))
			return no_memory(w);
		if (e && is_music(to) && unpack_file(w, z, e, path, NULL)) {
			u->music++;
			continue;
		}
		if (w->stopped)
			return false;
		w->done = before + (e ? e->size : 0);
		u->failed++;
	}
	return true;
}

static bool unpack_all(struct work *w, const struct zip *z, struct backup_unpacked *u, struct buf *path)
{
	const struct text folder = w->r->library;

	clear_folder(folder);
	if (!make_path(path, folder, "", TEXT("")))
		return no_memory(w);
	if (!make_folders(path, true))
		return say_why(w->error, "could not make the folder", path_of(path));
	if (!make_path(path, folder, "/library.db", TEXT("")))
		return no_memory(w);
	w->total = 0;
	for (size_t i = 0; i < z->count; i++) {
		// (A size that is not true does not matter: this is only for the progress.)
		if (z->entries[i].size <= INT64_MAX - w->total)
			w->total += z->entries[i].size;
	}
	return now(w, TEXT("Database file")) && unpack_file(w, z, zip_find(z, TEXT("library.db")), path, w->error)
		&& make_usable(of(path), w->r->pictures, w->error) && restore_pictures(w, z, path)
		&& (!w->r->music || restore_music(w, z, u, path));
}

enum backup_result backup_unpack(const struct backup_request *r, struct backup_unpacked *u, struct buf *error)
{
	struct work w = { .r = r, .error = error, .total = 1 };
	struct buf path = { 0 };
	struct zip z = { .fd = -1 };
	bool done = now(&w, TEXT("Preparing restore...")) && open_backup(r->archive, &z, &u->contents, error);

	done = done && unpack_all(&w, &z, u, &path);
	zip_close(&z);
	buf_free(&path);
	if (done) {
		w.done = w.total;
		done = now(&w, TEXT(""));
	}
	if (!done)
		clear_folder(r->library);
	return result_of(&w, done);
}

// The path of a new file, with the time in its name.
static bool name_copy(struct buf *out, struct text folder)
{
	struct timespec t;
	struct tm local;
	char day[32] = "";
	char name[80];

	clock_gettime(CLOCK_REALTIME, &t);
	if (localtime_r(&t.tv_sec, &local))
		strftime(day, sizeof(day), "%Y%m%d-%H%M%S", &local);
	snprintf(name, sizeof(name), "/library-before-restore-%s%03ld.db", day, t.tv_nsec / 1000000);
	return make_path(out, folder, name, TEXT(""));
}

static void sync_file(const char *path)
{
	const int fd = open(path, O_RDONLY | O_CLOEXEC);

	if (fd >= 0) {
		fsync(fd);
		close(fd);
	}
}

bool backup_restore(struct sqlite3 *db, struct text folder, struct text copies, struct buf *copy, struct buf *error)
{
	struct buf path = { 0 };
	bool done;

	if (!make_path(&path, copies, "", TEXT("")) || !name_copy(copy, copies)) {
		done = say(error, "out of memory");
	} else if (!make_folders(&path, true)) {
		done = say_why(error, "could not make the folder", path_of(&path));
	} else {
		struct buf why = { 0 };

		done = db_copy(db, of(copy), &why);
		if (!done && error) {
			say(error, "copy of the present library: ");
			add_text(error, of(&why));
		}
		buf_free(&why);
		if (done) {
			sync_file(path_of(copy));
			files_sync_folder(path_of(&path));
			done = (make_path(&path, folder, "/library.db", TEXT("")) || say(error, "out of memory")) && db_replace(db, of(&path), error);
		}
	}
	buf_free(&path);
	clear_folder(folder);
	return done;
}
