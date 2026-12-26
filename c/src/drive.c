#define _GNU_SOURCE
#include "drive.h"

#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <time.h>
#include <unistd.h>

#include "analysis.h"

#define JOURNAL ".Recordbox/journal"
#define JOURNAL_LOG JOURNAL "/journal.log"
#define BACKUP ".Recordbox/backup"
#define DATABASES "PIONEER/rekordbox"
#define BACKUPS 5

// Endings of files that are not complete yet.
#define PARTIAL ".tmp_write"
#define PARTIAL_COPY ".part"

#define MAX_NAME_CHARS 48

static const char *const databases[2] = { "export.pdb", "exportExt.pdb" };

// The tests stop the program, or let a step fail, at every place where this is called.
#ifdef DRIVE_FAULTS
bool drive_fault(void);
#else
static bool drive_fault(void)
{
	return false;
}
#endif

struct path {
	char s[DRIVE_PATH];
};

// ---------------------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------------------

__attribute__((format(printf, 2, 3))) static bool make_path(struct path *p, const char *format, ...)
{
	va_list args;

	va_start(args, format);
	int n = vsnprintf(p->s, sizeof(p->s), format, args);
	va_end(args);
	if (n >= 0 && (size_t)n < sizeof(p->s))
		return true;
	errno = ENAMETOOLONG;
	return false;
}

// The folder of a path; the path has a "/".
static struct path parent_of(const struct path *p)
{
	struct path dir = *p;

	*strrchr(dir.s, '/') = '\0';
	return dir;
}

static bool sync_dir(const char *path)
{
	int fd = open(path, O_RDONLY | O_DIRECTORY | O_CLOEXEC);

	if (fd < 0)
		return false;
	// Not every filesystem can do this for a folder.
	bool ok = fsync(fd) == 0 || errno == EINVAL;
	close(fd);
	return ok;
}

// Makes the missing folders below `root`.
static bool make_dirs(const char *root, const struct path *dir)
{
	struct path p = *dir;

	for (char *s = p.s + strlen(root) + 1; ; s++) {
		if (*s != '/' && *s != '\0')
			continue;

		char end = *s;
		*s = '\0';
		if (mkdir(p.s, 0777) != 0 && errno != EEXIST)
			return false;
		*s = end;
		if (end == '\0')
			return true;
	}
}

static bool write_all(int fd, const uint8_t *data, size_t len)
{
	while (len) {
		ssize_t n = write(fd, data, len);

		if (n < 0 && errno == EINTR)
			continue;
		if (n < 0)
			return false;
		data += n;
		len -= (size_t)n;
	}
	return true;
}

// Reads until `len` bytes or the end of the file; -1 on failure.
static ssize_t read_full(int fd, uint8_t *data, size_t len)
{
	size_t got = 0;

	while (got < len) {
		ssize_t n = read(fd, data + got, len - got);

		if (n < 0 && errno == EINTR)
			continue;
		if (n < 0)
			return -1;
		if (n == 0)
			break;
		got += (size_t)n;
	}
	return (ssize_t)got;
}

// Closes a file that was written; false when any of it did not reach the drive.
static bool close_written(int fd, bool ok)
{
	int error = errno;

	if (ok && fsync(fd) != 0) {
		ok = false;
		error = errno;
	}
	if (close(fd) != 0 && ok) {
		ok = false;
		error = errno;
	}
	errno = error;
	return ok;
}

// Always a new file: one that is left from before could be a link to somewhere else.
static int create_new(const char *path)
{
	if (unlink(path) != 0 && errno != ENOENT)
		return -1;
	return open(path, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0666);
}

static bool write_new(const char *path, const struct buf *data)
{
	int fd = create_new(path);

	return fd >= 0 && close_written(fd, write_all(fd, data->data, data->len));
}

static bool copy_new(const char *from, const char *to)
{
	static const size_t size = 1 << 20;
	uint8_t *chunk = malloc(size);
	int in = chunk ? open(from, O_RDONLY | O_CLOEXEC) : -1;
	int out = in >= 0 ? create_new(to) : -1;
	bool ok = out >= 0;

	while (ok) {
		ssize_t n = read_full(in, chunk, size);

		if (n <= 0) {
			ok = n == 0;
			break;
		}
		ok = write_all(out, chunk, (size_t)n);
	}
	if (out >= 0) {
		ok = close_written(out, ok);
	}
	int error = errno;
	if (in >= 0)
		close(in);
	free(chunk);
	errno = error;
	return ok;
}

// Compares two files. The second one is read from the drive again where the system allows it,
// not from memory.
static bool same_files(const char *a, const char *b)
{
	static const size_t size = 1 << 20;
	uint8_t *chunk = malloc(2 * size);
	int x = open(a, O_RDONLY | O_CLOEXEC);
	int y = open(b, O_RDONLY | O_CLOEXEC);
	bool same = chunk && x >= 0 && y >= 0;

	if (same)
		(void)posix_fadvise(y, 0, 0, POSIX_FADV_DONTNEED);
	while (same) {
		ssize_t n = read_full(x, chunk, size);
		ssize_t m = read_full(y, chunk + size, size);

		same = n >= 0 && n == m && memcmp(chunk, chunk + size, (size_t)n) == 0;
		if (n <= 0)
			break;
	}
	if (x >= 0)
		close(x);
	if (y >= 0)
		close(y);
	free(chunk);
	return same;
}

// Gives a complete file its name.
static bool publish(const struct path *from, const struct path *to)
{
	struct path dir = parent_of(to);

	return rename(from->s, to->s) == 0 && sync_dir(dir.s);
}

// Writes a file so that its old contents stay until the new ones are complete.
static bool replace_file(const struct path *p, const struct buf *data)
{
	struct path partial;

	return make_path(&partial, "%s" PARTIAL, p->s) && write_new(partial.s, data) && publish(&partial, p);
}

// false when it cannot be read; there is no message, and a link is not followed.
static bool read_plain(const char *path, struct buf *out)
{
	uint8_t chunk[65536];
	struct stat st;
	ssize_t n = -1;
	int fd = open(path, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);

	if (fd < 0)
		return false;
	if (fstat(fd, &st) == 0 && S_ISREG(st.st_mode)) {
		while ((n = read_full(fd, chunk, sizeof(chunk))) > 0)
			buf_add(out, chunk, (size_t)n);
	} else {
		errno = EINVAL;
	}
	int error = errno;
	close(fd);
	errno = error;
	return n == 0 && !out->failed;
}

static bool is_file(const char *path)
{
	struct stat st;

	return stat(path, &st) == 0 && S_ISREG(st.st_mode);
}

static bool exists(const char *path)
{
	struct stat st;

	return lstat(path, &st) == 0;
}

// Removes the folders above a file that are empty, but not the ones every drive has. The last two
// go when they were made by the change that is undone.
static void remove_empty_dirs(const char *root, const struct path *file, bool undoing)
{
	static const char *const keep[] = { "Contents", "PIONEER", ".PIONEER", ".Recordbox", "PIONEER/USBANLZ", "PIONEER/Artwork" };
	const size_t count = sizeof(keep) / sizeof(*keep) - (undoing ? 2 : 0);
	const size_t top = strlen(root) + 1;
	struct path dir = parent_of(file);

	while (strlen(dir.s) > top) {
		for (size_t i = 0; i < count; i++) {
			if (strcmp(dir.s + top, keep[i]) == 0)
				return;
		}
		if (rmdir(dir.s) != 0)
			return;
		dir = parent_of(&dir);
	}
}

// ---------------------------------------------------------------------------------------
// Paths on the drive
// ---------------------------------------------------------------------------------------

// Names only: no empty ones, "." or "..", and nothing that would break a line of the journal.
static bool plain_path(const char *rel)
{
	for (const char *s = rel; *s; s++) {
		if ((uint8_t)*s < 0x20 || *s == 0x7f)
			return false;
	}
	for (;;) {
		size_t n = strcspn(rel, "/");

		if (n == 0 || (n == 1 && rel[0] == '.') || (n == 2 && rel[0] == '.' && rel[1] == '.'))
			return false;
		if (rel[n] == '\0')
			return true;
		rel += n + 1;
	}
}

// Whether a file is on the drive, and not behind a link that leads away from it.
static bool inside(const char *root, const struct path *file)
{
	char real_root[PATH_MAX];
	char real_dir[PATH_MAX];
	const size_t top = strlen(root);
	struct path dir = parent_of(file);

	while (strlen(dir.s) > top && !exists(dir.s))
		dir = parent_of(&dir);
	if (!realpath(root, real_root) || !realpath(dir.s, real_dir))
		return false;

	size_t n = strlen(real_root);
	return strcmp(real_root, "/") == 0 || (strncmp(real_dir, real_root, n) == 0 && (real_dir[n] == '/' || real_dir[n] == '\0'));
}

// The full path of a file on the drive; `rel` has no "/" at the start.
static bool drive_path(struct path *p, const char *root, const char *rel)
{
	if (!plain_path(rel)) {
		errno = EINVAL;
		return false;
	}
	if (!make_path(p, "%s/%s", root, rel))
		return false;
	if (inside(root, p))
		return true;
	errno = EXDEV;
	return false;
}

// ---------------------------------------------------------------------------------------
// Journal. A line for every step, on the drive before the step is made:
//   B                 begin
//   C <file>          a new file
//   R <file> <copy>   a file that is replaced, and the copy of its old contents
//   D <file>          a file to delete at the end
//   P                 the new databases are complete: from here on the change is finished
// with tabs between the parts.
// ---------------------------------------------------------------------------------------

__attribute__((format(printf, 2, 3))) static bool fail(struct drive *d, const char *format, ...)
{
	const int error = errno;
	va_list args;

	if (d->failed)
		return false;
	d->failed = true;

	va_start(args, format);
	int n = vsnprintf(d->error, sizeof(d->error), format, args);
	va_end(args);
	if (error && n >= 0 && (size_t)n < sizeof(d->error))
		snprintf(d->error + n, sizeof(d->error) - (size_t)n, ": %s", strerror(error));
	return false;
}

// Whether a step can be made.
static bool ready(struct drive *d)
{
	if (d->failed)
		return false;
	errno = 0;
	return d->log >= 0 ? true : fail(d, "no change of the drive was begun");
}

static bool fault(struct drive *d)
{
	errno = 0;
	return drive_fault() && !fail(d, "a test let this step fail");
}

__attribute__((format(printf, 2, 3))) static bool log_line(struct drive *d, const char *format, ...)
{
	char line[2 * DRIVE_PATH];
	va_list args;

	va_start(args, format);
	int n = vsnprintf(line, sizeof(line), format, args);
	va_end(args);
	if (n < 0 || (size_t)n >= sizeof(line)) {
		errno = ENAMETOOLONG;
		return fail(d, "journal");
	}
	if (fault(d))
		return false;
	if (!write_all(d->log, (const uint8_t *)line, (size_t)n) || fsync(d->log) != 0)
		return fail(d, "journal");
	return !fault(d);
}

// Before a file is written: notes that it is new, or keeps what is there.
static bool will_write(struct drive *d, const char *rel, const struct path *file)
{
	struct path copy;
	struct path dir;

	if (!is_file(file->s))
		return log_line(d, "C\t%s\n", rel);
	if (!make_path(&copy, "%s/" JOURNAL "/r%u", d->root, d->saved) || !copy_new(file->s, copy.s))
		return fail(d, "%s could not be kept", file->s);
	dir = parent_of(&copy);
	if (!sync_dir(dir.s))
		return fail(d, "%s", dir.s);
	return log_line(d, "R\t%s\tr%u\n", rel, d->saved++);
}

// Removes the journal, the log first: without it the copies mean nothing.
static bool remove_journal(const char *root)
{
	struct path p;
	struct dirent *e;

	if (!make_path(&p, "%s/" JOURNAL_LOG, root) || (unlink(p.s) != 0 && errno != ENOENT))
		return false;
	if (!make_path(&p, "%s/" JOURNAL, root))
		return false;

	int fd = open(p.s, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
	if (fd < 0)
		return errno == ENOENT;
	(void)fsync(fd);
	DIR *dir = fdopendir(fd);
	if (!dir) {
		close(fd);
		return false;
	}
	while ((e = readdir(dir))) {
		if (strcmp(e->d_name, ".") != 0 && strcmp(e->d_name, "..") != 0)
			(void)unlinkat(fd, e->d_name, 0);
	}
	closedir(dir);
	return rmdir(p.s) == 0;
}

// ---------------------------------------------------------------------------------------
// Recovery. The journal can come from anyone who had the drive: every path in it is checked.
// ---------------------------------------------------------------------------------------

struct entry {
	char kind;
	const char *file;		// NULL when the line has none
	const char *copy;
};

// Splits the journal in place. A last line without its end was cut off: its step was not made,
// and its name could be the one of another file.
static struct entry *split_journal(struct buf *text, size_t *count)
{
	size_t lines = 0;

	buf_add_u8(text, '\0');
	if (text->failed)
		return NULL;
	for (size_t i = 0; i < text->len; i++)
		lines += text->data[i] == '\n';

	struct entry *list = calloc(lines + 1, sizeof(*list));
	*count = 0;
	char *line = (char *)text->data;
	for (char *next; list && (next = strchr(line, '\n')); line = next) {
		*next++ = '\0';

		char *file = strchr(line, '\t');
		if (file)
			*file++ = '\0';
		char *copy = file ? strchr(file, '\t') : NULL;
		if (copy)
			*copy++ = '\0';
		if (strlen(line) == 1)
			list[(*count)++] = (struct entry){ line[0], file, copy };
	}
	return list;
}

static bool finish(const char *root, const struct entry *list, size_t count)
{
	bool ok = true;
	struct path from;
	struct path to;

	for (size_t i = 0; i < 2; i++) {
		if (!make_path(&to, "%s/" DATABASES "/%s", root, databases[i]) || !make_path(&from, "%s" PARTIAL, to.s) || !inside(root, &to))
			ok = false;
		else if (exists(from.s))
			ok = publish(&from, &to) && ok;
		if (drive_fault())
			return false;
	}
	// Files of tracks that are gone; only when the databases are the new ones.
	for (size_t i = 0; i < count && ok; i++) {
		if (list[i].kind != 'D' || !list[i].file || !drive_path(&to, root, list[i].file))
			continue;
		if (unlink(to.s) == 0)
			remove_empty_dirs(root, &to, false);
		else if (errno != ENOENT && errno != ENOTDIR)
			ok = false;
	}
	return ok;
}

static bool put_back(const char *root, const struct entry *e, const struct path *file)
{
	struct path copy;
	struct path dir = parent_of(file);
	struct stat st;

	if (!e->copy || !plain_path(e->copy) || strchr(e->copy, '/') || !make_path(&copy, "%s/" JOURNAL "/%s", root, e->copy))
		return true;
	// Gone: it was put back before. Moving it needs no space, which a full drive does not have.
	if (lstat(copy.s, &st) != 0)
		return errno == ENOENT;
	if (!S_ISREG(st.st_mode))
		return true;
	return rename(copy.s, file->s) == 0 && sync_dir(dir.s);
}

static bool undo(const char *root, const struct entry *list, size_t count)
{
	bool ok = true;
	struct path file;
	struct path partial;

	for (size_t i = count; i-- > 0;) {
		if (drive_fault())
			return false;
		if (!list[i].file || !drive_path(&file, root, list[i].file))
			continue;
		if (list[i].kind == 'R') {
			ok = put_back(root, &list[i], &file) && ok;
		} else if (list[i].kind == 'C') {
			if (unlink(file.s) != 0 && errno != ENOENT && errno != ENOTDIR)
				ok = false;
		}
		if (make_path(&partial, "%s" PARTIAL, file.s))
			(void)unlink(partial.s);
		if (list[i].kind == 'C')
			remove_empty_dirs(root, &file, true);
	}
	for (size_t i = 0; i < 2; i++) {
		if (make_path(&file, "%s/" DATABASES "/%s" PARTIAL, root, databases[i]) && inside(root, &file) && unlink(file.s) != 0 && errno != ENOENT && errno != ENOTDIR)
			ok = false;
	}
	return ok;
}

// Before the app got its name, its folder on a drive was called .PrepDeck.
static void rename_old_folder(const char *root)
{
	struct path from;
	struct path to;
	struct stat st;

	if (make_path(&from, "%s/.PrepDeck", root) && make_path(&to, "%s/.Recordbox", root) && !exists(to.s) && lstat(from.s, &st) == 0 && S_ISDIR(st.st_mode))
		(void)rename(from.s, to.s);
}

enum drive_recovery drive_recover(const char *root)
{
	struct path log;
	struct buf text = { 0 };
	size_t count = 0;
	bool publishing = false;

	rename_old_folder(root);
	if (!make_path(&log, "%s/" JOURNAL_LOG, root))
		return DRIVE_FAILED;
	if (!exists(log.s) || !inside(root, &log))
		return DRIVE_NOTHING;

	struct entry *list = read_plain(log.s, &text) ? split_journal(&text, &count) : NULL;
	if (!list) {
		buf_free(&text);
		return DRIVE_FAILED;
	}
	for (size_t i = 0; i < count; i++)
		publishing = publishing || list[i].kind == 'P';

	// The journal stays until all is done, so that it can be tried again.
	bool ok = publishing ? finish(root, list, count) : undo(root, list, count);
	free(list);
	buf_free(&text);
	if (!ok || !remove_journal(root))
		return DRIVE_FAILED;
	return publishing ? DRIVE_FINISHED : DRIVE_UNDONE;
}

// ---------------------------------------------------------------------------------------
// Changing
// ---------------------------------------------------------------------------------------

static bool set_root(struct drive *d, const char *root)
{
	struct stat st;
	size_t n = strlen(root);

	*d = (struct drive){ .log = -1 };
	while (n > 1 && root[n - 1] == '/')
		n--;
	if (n >= sizeof(d->root)) {
		errno = ENAMETOOLONG;
		return fail(d, "%s", root);
	}
	memcpy(d->root, root, n);
	if (stat(d->root, &st) != 0)
		return fail(d, "%s", d->root);
	errno = ENOTDIR;
	return S_ISDIR(st.st_mode) || fail(d, "%s", d->root);
}

bool drive_open(struct drive *d, const char *root)
{
	if (!set_root(d, root))
		return false;
	rename_old_folder(d->root);
	return true;
}

bool drive_begin(struct drive *d, const char *root)
{
	struct path log;
	struct path dir;

	if (!drive_open(d, root))
		return false;
	if (drive_recover(d->root) == DRIVE_FAILED)
		return fail(d, "an earlier change of the drive could not be undone or finished");

	if (!drive_path(&log, d->root, JOURNAL_LOG))
		return fail(d, "%s/" JOURNAL, d->root);
	dir = parent_of(&log);
	// Copies without a log can be left over.
	if (!remove_journal(d->root) || !make_dirs(d->root, &dir))
		return fail(d, "%s", dir.s);
	d->log = open(log.s, O_WRONLY | O_CREAT | O_EXCL | O_APPEND | O_CLOEXEC, 0666);
	if (d->log < 0 || !sync_dir(dir.s))
		return fail(d, "%s", log.s);
	dir = parent_of(&dir);
	if (!sync_dir(dir.s) || !sync_dir(d->root))
		return fail(d, "%s", dir.s);
	return log_line(d, "B\n");
}

// Checks a path a caller gives, and makes its folder. `rel` receives it as the journal has it.
static bool open_path(struct drive *d, const char *path, const char **rel, struct path *file)
{
	if (!ready(d))
		return false;
	*rel = path[0] == '/' ? path + 1 : path;
	if (!drive_path(file, d->root, *rel))
		return fail(d, "%s", path);
	return true;
}

// The folder of a file whose line is in the journal; undoing removes it again.
static bool make_folder(struct drive *d, const struct path *file)
{
	struct path dir = parent_of(file);

	return strlen(dir.s) == strlen(d->root) || make_dirs(d->root, &dir) || fail(d, "%s", dir.s);
}

bool drive_copy(struct drive *d, const char *from, const char *path)
{
	const char *rel;
	struct path file;
	struct path partial;
	struct path partial_rel;

	if (!open_path(d, path, &rel, &file))
		return false;
	if (!make_path(&partial, "%s" PARTIAL_COPY, file.s) || !make_path(&partial_rel, "%s" PARTIAL_COPY, rel))
		return fail(d, "%s", path);
	if (!log_line(d, "C\t%s\n", partial_rel.s) || !make_folder(d, &file))
		return false;
	if (!copy_new(from, partial.s))
		return fail(d, "%s could not be copied to %s", from, path);
	if (fault(d))
		return false;
	errno = 0;
	if (!same_files(from, partial.s))
		return fail(d, "the copy of %s is not the same as the original; the drive may be failing", from);
	if (!will_write(d, rel, &file))
		return false;
	if (!publish(&partial, &file))
		return fail(d, "%s", path);
	return !fault(d);
}

bool drive_write(struct drive *d, const char *path, const struct buf *data)
{
	const char *rel;
	struct path file;

	if (!open_path(d, path, &rel, &file))
		return false;
	if (data->failed) {
		errno = ENOMEM;
		return fail(d, "%s", path);
	}
	if (!will_write(d, rel, &file) || !make_folder(d, &file))
		return false;
	if (!replace_file(&file, data))
		return fail(d, "%s", path);
	return !fault(d);
}

bool drive_delete(struct drive *d, const char *path)
{
	const char *rel;
	struct path file;

	return open_path(d, path, &rel, &file) && log_line(d, "D\t%s\n", rel);
}

//
// Databases
//

static int by_name(const void *a, const void *b)
{
	return strcmp(*(char *const *)a, *(char *const *)b);
}

// Removes the oldest backups. Their names start with the time, as 20241231-235959.
static void remove_old_backups(const char *dir)
{
	static const size_t stamp = 15;
	struct dirent **list;
	int n = scandir(dir, &list, NULL, NULL);
	char **names = n > 0 ? calloc((size_t)n, sizeof(*names)) : NULL;
	size_t count = 0;
	size_t stamps = 0;

	if (n < 0)
		return;
	for (int i = 0; i < n && names; i++) {
		const char *name = list[i]->d_name;

		if (strspn(name, "0123456789") == 8 && name[8] == '-' && strspn(name + 9, "0123456789") == 6 && name[stamp] == '-')
			names[count++] = list[i]->d_name;
	}
	if (count)
		qsort(names, count, sizeof(*names), by_name);
	for (size_t i = count; i-- > 0;) {
		struct path p;

		if (i + 1 == count || strncmp(names[i], names[i + 1], stamp) != 0)
			stamps++;
		if (stamps > BACKUPS && make_path(&p, "%s/%s", dir, names[i]))
			(void)unlink(p.s);
	}
	free(names);
	for (int i = 0; i < n; i++)
		free(list[i]);
	free(list);
}

// A backup is an extra: that it fails does not stop the change.
static void back_up(const struct drive *d)
{
	char stamp[32];
	struct path dir;
	struct path from;
	struct path to;
	time_t now = time(NULL);
	struct tm tm;

	if (!make_path(&from, "%s/" DATABASES "/%s", d->root, databases[0]) || !is_file(from.s))
		return;
	if (!drive_path(&to, d->root, BACKUP "/x") || !localtime_r(&now, &tm) || strftime(stamp, sizeof(stamp), "%Y%m%d-%H%M%S", &tm) == 0)
		return;
	dir = parent_of(&to);
	if (!make_dirs(d->root, &dir))
		return;
	for (size_t i = 0; i < 2; i++) {
		if (make_path(&from, "%s/" DATABASES "/%s", d->root, databases[i]) && is_file(from.s) && make_path(&to, "%s/%s-%s", dir.s, stamp, databases[i]))
			(void)copy_new(from.s, to.s);
	}
	remove_old_backups(dir.s);
}

// Makes both databases, and reads them again to be sure.
static bool make_databases(struct drive *d, struct buf out[2], const struct library *lib, struct text date)
{
	struct library check = { 0 };
	enum pdb_status status = library_write(&out[0], lib, date);

	if (status == PDB_OK)
		status = library_write_tags(&out[1], lib);
	if (status == PDB_OK)
		status = library_read(&check, out[0].data, out[0].len);
	if (status == PDB_OK)
		status = library_read_tags(&check, out[1].data, out[1].len);

	size_t tracks = check.track_count;
	library_free(&check);
	errno = 0;
	if (status != PDB_OK)
		return fail(d, "the databases could not be made: %s", pdb_strerror(status));
	return tracks == lib->track_count || fail(d, "the database that was made has %zu tracks, not %zu", tracks, lib->track_count);
}

bool drive_commit(struct drive *d, const struct library *lib, struct text date)
{
	struct buf out[2] = { { 0 } };
	struct path file[2];
	struct path partial[2];

	if (!ready(d))
		return false;

	bool ok = make_databases(d, out, lib, date);
	if (ok)
		back_up(d);
	for (size_t i = 0; i < 2 && ok; i++) {
		struct path rel;

		ok = make_path(&rel, DATABASES "/%s", databases[i]) && drive_path(&file[i], d->root, rel.s) && make_path(&partial[i], "%s" PARTIAL, file[i].s);
		if (!ok)
			fail(d, "%s", databases[i]);
		ok = ok && make_folder(d, &file[i]);
		if (ok && !write_new(partial[i].s, &out[i]))
			ok = fail(d, "%s", partial[i].s);
		ok = ok && !fault(d);
	}
	buf_free(&out[0]);
	buf_free(&out[1]);
	if (ok) {
		struct path dir = parent_of(&file[0]);

		ok = sync_dir(dir.s) || fail(d, "%s", dir.s);
	}
	if (!ok)
		return false;

	// From here on drive_recover() finishes the change; it is used for the normal case as well. When
	// writing this line fails, it can be on the drive all the same: what the drive says counts.
	(void)log_line(d, "P\n");
	close(d->log);
	d->log = -1;
	errno = 0;
	enum drive_recovery result = drive_recover(d->root);
	if (result == DRIVE_FAILED)
		return fail(d, "the change could not be completed or undone; that is tried again next time");
	if (result != DRIVE_FINISHED)
		return fail(d, "the change was undone");
	d->failed = false;
	d->error[0] = '\0';
	return true;
}

void drive_end(struct drive *d)
{
	if (d->log >= 0) {
		close(d->log);
		d->log = -1;
		errno = 0;
		if (drive_recover(d->root) == DRIVE_FAILED) {
			size_t n = strlen(d->error);

			snprintf(d->error + n, sizeof(d->error) - n, "%scould not be undone completely; that is tried again next time", n ? "; the change " : "the change ");
			d->failed = true;
		}
	}
}

// ---------------------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------------------

static bool text_path(struct path *p, const struct drive *d, struct text path)
{
	struct path rel;

	if (path.len && path.s[0] == '/') {
		path.s++;
		path.len--;
	}
	return path.len < sizeof(rel.s) && !(path.len && memchr(path.s, '\0', path.len)) && make_path(&rel, "%.*s", (int)path.len, path.len ? path.s : "") &&
	       drive_path(p, d->root, rel.s);
}

enum drive_file drive_look(const struct drive *d, struct text path)
{
	struct path p;

	if (!text_path(&p, d, path))
		return DRIVE_BAD_PATH;
	return exists(p.s) ? DRIVE_PRESENT : DRIVE_MISSING;
}

bool drive_load(const struct drive *d, struct text path, struct buf *out)
{
	struct path p;

	return text_path(&p, d, path) && read_plain(p.s, out);
}

bool drive_size(const struct drive *d, struct text path, uint64_t *size)
{
	struct path p;
	struct stat st;

	if (!text_path(&p, d, path) || lstat(p.s, &st) != 0 || !S_ISREG(st.st_mode))
		return false;
	*size = (uint64_t)st.st_size;
	return true;
}

bool drive_modified(const struct drive *d, struct text path, int64_t *ns)
{
	struct path p;
	struct stat st;

	if (!text_path(&p, d, path) || lstat(p.s, &st) != 0)
		return false;
	*ns = (int64_t)st.st_mtim.tv_sec * 1000000000 + st.st_mtim.tv_nsec;
	return true;
}

bool drive_fetch(struct drive *d, struct text path, const char *to)
{
	struct path from;
	struct path partial;
	struct path file;
	struct stat st;

	errno = 0;
	if (d->failed)
		return false;
	// A link could lead away from the drive.
	if (!text_path(&from, d, path) || lstat(from.s, &st) != 0 || !S_ISREG(st.st_mode))
		return fail(d, "%.*s is not on the drive", (int)(path.len < 1000 ? path.len : 1000), path.s);
	if (!strchr(to, '/') || !make_path(&file, "%s", to) || !make_path(&partial, "%s" PARTIAL_COPY, to))
		return fail(d, "%s", to);
	if (!copy_new(from.s, partial.s)) {
		fail(d, "%s could not be copied", from.s);
	} else if (!same_files(from.s, partial.s)) {
		errno = 0;
		fail(d, "the copy of %s is not the same as the original; the drive may be failing", from.s);
	} else if (!publish(&partial, &file)) {
		fail(d, "%s", to);
	}
	if (d->failed)
		(void)unlink(partial.s);
	return !d->failed;
}

bool drive_read(struct drive *d, struct library *lib)
{
	if (d->failed)
		return false;
	for (size_t i = 0; i < 2; i++) {
		struct path p;
		struct buf data = { 0 };
		enum pdb_status status = PDB_OK;

		if (!make_path(&p, "%s/" DATABASES "/%s", d->root, databases[i]))
			return fail(d, "%s", databases[i]);
		if (!exists(p.s)) {
			// Tags without tracks mean nothing.
			if (i == 0)
				return true;
			continue;
		}
		if (!read_plain(p.s, &data)) {
			buf_free(&data);
			return fail(d, "%s", p.s);
		}
		status = i == 0 ? library_read(lib, data.data, data.len) : library_read_tags(lib, data.data, data.len);
		buf_free(&data);
		errno = 0;
		if (status != PDB_OK)
			return fail(d, "%s: %s", p.s, pdb_strerror(status));
	}
	return true;
}

// ---------------------------------------------------------------------------------------
// Steps that need no journal
// ---------------------------------------------------------------------------------------

bool drive_remove(const struct drive *d, struct text path)
{
	struct path p;

	if (!text_path(&p, d, path) || unlink(p.s) != 0)
		return false;
	remove_empty_dirs(d->root, &p, false);
	return true;
}

bool drive_note(const struct drive *d, struct text path, const struct buf *data, bool keep_time)
{
	struct path p;
	struct path dir;
	struct path partial;
	struct stat st;

	if (data->failed || !text_path(&p, d, path) || !make_path(&partial, "%s" PARTIAL, p.s))
		return false;
	dir = parent_of(&p);

	const bool old = keep_time && lstat(p.s, &st) == 0;
	if ((strlen(dir.s) > strlen(d->root) && !make_dirs(d->root, &dir)) || !write_new(partial.s, data))
		return false;
	if (old)
		(void)utimensat(AT_FDCWD, partial.s, (struct timespec[]){ st.st_atim, st.st_mtim }, 0);
	return publish(&partial, &p);
}

bool drive_space(const char *path, uint64_t *total, uint64_t *available)
{
	struct statvfs v;

	if (statvfs(path, &v) != 0)
		return false;
	*total = (uint64_t)v.f_blocks * v.f_frsize;
	*available = (uint64_t)v.f_bavail * v.f_frsize;
	return true;
}

// ---------------------------------------------------------------------------------------
// Names
// ---------------------------------------------------------------------------------------

// Appends a text with "_" for what a name on a drive cannot have.
static void add_clean(struct buf *out, struct text t)
{
	struct buf clean = { 0 };

	for (size_t at = 0; at < t.len;) {
		uint32_t cp;
		size_t bad;
		size_t n = utf8_decode((const uint8_t *)t.s + at, t.len - at, &cp, &bad);

		if (!n || cp < 0x20 || (cp >= 0x7f && cp <= 0x9f) || (cp < 0x7f && strchr("/\\:?*\"<>|~", (int)cp)))
			buf_add_u8(&clean, '_');
		else
			buf_add(&clean, t.s + at, n);
		at += n ? n : bad;
	}
	if (clean.failed)
		out->failed = true;

	struct text trimmed = text_trim((struct text){ (const char *)clean.data, clean.len });
	if (trimmed.len && trimmed.s[trimmed.len - 1] == '.')
		clean.data[(const uint8_t *)trimmed.s - clean.data + (ptrdiff_t)trimmed.len - 1] = '_';
	buf_add(out, trimmed.s, trimmed.len);
	buf_free(&clean);
}

// Shortens what was added since `from`; a name must not end with a dot or a space.
static void cut_name(struct buf *out, size_t from, size_t max)
{
	if (out->failed)
		return;

	struct text t = text_clip((struct text){ (const char *)out->data + from, out->len - from }, max);
	while (t.len && (t.s[t.len - 1] == '.' || t.s[t.len - 1] == ' '))
		t.len--;
	out->len = from + t.len;
}

static void add_folder(struct buf *out, struct text name, struct text unknown)
{
	buf_add_u8(out, '/');

	size_t from = out->len;
	add_clean(out, name);
	cut_name(out, from, MAX_NAME_CHARS);
	if (out->len == from)
		buf_add(out, unknown.s, unknown.len);
}

void drive_media_folder(struct buf *out, struct text artist, struct text album)
{
	buf_add(out, "/Contents", 9);
	add_folder(out, artist, TEXT("UnknownArtist"));
	add_folder(out, album, TEXT("UnknownAlbum"));
}

void drive_media_name(struct buf *out, struct text name, unsigned n)
{
	struct text stem = text_file_name(name);
	struct text extension = { 0 };
	char number[16] = "";

	// A dot at the start does not begin an extension.
	for (size_t i = stem.len; i-- > 1;) {
		if (stem.s[i] == '.') {
			extension = (struct text){ stem.s + i, stem.len - i };
			stem.len = i;
			break;
		}
	}
	if (extension.len == 1)
		extension.len = 0;
	if (n)
		snprintf(number, sizeof(number), "-%u", n);

	size_t tail = strlen(number) + text_chars(extension);
	size_t from = out->len;
	add_clean(out, stem);
	cut_name(out, from, tail < MAX_NAME_CHARS ? MAX_NAME_CHARS - tail : 1);
	buf_add(out, number, strlen(number));
	buf_add(out, extension.s, extension.len);
}

void drive_media_path(const struct drive *d, struct buf *out, struct text artist, struct text album, struct text name, unsigned n)
{
	struct buf path = { 0 };

	drive_media_folder(&path, artist, album);
	buf_add_u8(&path, '/');
	drive_media_name(&path, name, n);
	if (d->spell && !path.failed)
		d->spell(d->spell_context, &path);
	buf_add(out, path.data, path.len);
	if (path.failed)
		out->failed = true;
	buf_free(&path);
}

bool drive_new_media_path(struct drive *d, struct buf *out, struct text artist, struct text album, struct text name)
{
	const size_t from = out->len;

	if (d->failed)
		return false;
	for (unsigned n = 0; ; n++) {
		struct path p;

		out->len = from;
		drive_media_path(d, out, artist, album, name, n);
		errno = ENOMEM;
		if (out->failed || !make_path(&p, "%s%.*s", d->root, (int)(out->len - from), (const char *)out->data + from))
			return fail(d, "%.*s", (int)(name.len < 1000 ? name.len : 1000), name.s);
		if (!exists(p.s))
			return true;
	}
}

// The number in "ANLZ0012.DAT"; -1 for another file. rekordbox takes all hexadecimal digits in
// the rest of the name, 32 bits of them, as a signed number.
static int32_t analysis_number(const char *name)
{
	const char *end = strrchr(name, '.');
	uint32_t n = 0;

	if (strncasecmp(name, "ANLZ", 4) != 0)
		return -1;
	for (const char *s = name + 4; *s && s != end; s++) {
		if (*s >= '0' && *s <= '9')
			n = n * 16 + (uint32_t)(*s - '0');
		else if ((*s | 0x20) >= 'a' && (*s | 0x20) <= 'f')
			n = n * 16 + (uint32_t)((*s | 0x20) - 'a' + 10);
	}
	return n > INT32_MAX ? (int32_t)(n - INT32_MAX - 1) + INT32_MIN : (int32_t)n;
}

bool drive_new_analysis_path(struct drive *d, struct buf *out, struct text media_path)
{
	const size_t from = out->len;
	struct path p;
	int32_t last = -1;
	char name[24];

	if (d->failed)
		return false;
	errno = 0;
	enum anlz_status status = analysis_folder(out, media_path);
	if (status != ANLZ_OK)
		return fail(d, "%.*s: %s", (int)(media_path.len < 1000 ? media_path.len : 1000), media_path.s, anlz_strerror(status));
	if (!make_path(&p, "%s%.*s", d->root, (int)(out->len - from), (const char *)out->data + from))
		return fail(d, "%s", d->root);

	DIR *dir = opendir(p.s);
	if (dir) {
		struct dirent *e;

		while ((e = readdir(dir))) {
			int32_t n = analysis_number(e->d_name);

			last = n > last ? n : last;
		}
		closedir(dir);
	}
	int len = snprintf(name, sizeof(name), "/ANLZ%04X", (unsigned)last + 1);
	buf_add(out, name, (size_t)len);
	errno = ENOMEM;
	return !out->failed || fail(d, "%s", p.s);
}
