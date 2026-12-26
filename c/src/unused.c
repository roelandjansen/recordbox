#define _GNU_SOURCE
#include "unused.h"

#include <dirent.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "analysis.h"

static bool stop(struct unused_files *u, const char *why)
{
	snprintf(u->error, sizeof(u->error), "%s", why);
	return false;
}

// By bytes, but a folder comes before what is next to it: "a/b" before "a.b".
static int compare(struct text a, struct text b)
{
	const size_t n = a.len < b.len ? a.len : b.len;

	for (size_t i = 0; i < n; i++) {
		const int x = a.s[i] == '/' ? 0 : (uint8_t)a.s[i];
		const int y = b.s[i] == '/' ? 0 : (uint8_t)b.s[i];

		if (x != y)
			return x - y;
	}
	return (a.len > b.len) - (a.len < b.len);
}

static int by_text(const void *a, const void *b)
{
	return compare(*(const struct text *)a, *(const struct text *)b);
}

static int by_path(const void *a, const void *b)
{
	return compare(((const struct unused_file *)a)->path, ((const struct unused_file *)b)->path);
}

// ---------------------------------------------------------------------------------------
// What is in use
// ---------------------------------------------------------------------------------------

struct used {
	const struct path_rule *rule;
	struct library *lib;
	struct text *list;
	size_t count;
};

// A path in the form in which it is compared.
static struct text fold(const struct path_rule *rule, struct library *lib, struct text path)
{
	struct buf b = { 0 };

	if (rule && rule->fold)
		rule->fold(rule->context, path, &b);
	else
		text_fold(&b, path);
	if (b.failed)
		lib->failed = true;

	const struct text folded = library_text(lib, b.data, b.len);
	buf_free(&b);
	return folded;
}

static void add_used(struct used *used, struct text path)
{
	if (!path.len)
		return;
	if (path.s[0] != '/')
		path = library_join(used->lib, TEXT("/"), path);
	used->list[used->count++] = fold(used->rule, used->lib, path);
}

#define FILES_OF_TRACK 8

static bool find_used(struct used *used, const struct drive *d)
{
	struct library *lib = used->lib;

	used->list = calloc(lib->track_count * FILES_OF_TRACK + 1, sizeof(*used->list));
	if (!used->list)
		return false;
	for (size_t i = 0; i < lib->track_count; i++) {
		const struct lib_track *t = &lib->tracks[i];
		const struct text base = change_analysis_base(d, t->analyze_path);

		add_used(used, t->file_path);
		add_used(used, t->analyze_path);
		for (size_t k = 0; base.len && k < ANALYSIS_FILES; k++)
			add_used(used, library_join(lib, base, analysis_extensions[k]));
		if (base.len)
			add_used(used, library_join(lib, base, TEXT(".3EX")));
		if (t->artwork_path.len) {
			add_used(used, t->artwork_path);
			add_used(used, change_large_picture(lib, t->artwork_path));
		}
	}
	qsort(used->list, used->count, sizeof(*used->list), by_text);
	return !lib->failed;
}

// ---------------------------------------------------------------------------------------
// What is there
// ---------------------------------------------------------------------------------------

static bool add_file(struct unused_files *u, size_t *room, struct text path, uint64_t size)
{
	if (u->count == *room) {
		const size_t more = *room ? 2 * *room : 64;
		struct unused_file *list = realloc(u->list, more * sizeof(*list));

		if (!list)
			return false;
		u->list = list;
		*room = more;
	}
	u->list[u->count++] = (struct unused_file){ path, size };
	return true;
}

// Looks through a folder and the ones in it. Links are not followed, and system files of other
// computers are not listed. `path` is the folder's own path, and is that again afterwards.
static bool walk(struct unused_files *u, size_t *room, const struct used *used, DIR *dir, struct buf *path)
{
	const size_t len = path->len;
	struct dirent *e;
	bool ok = true;

	while (ok && (e = readdir(dir))) {
		struct stat st;

		if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0 || fstatat(dirfd(dir), e->d_name, &st, AT_SYMLINK_NOFOLLOW) != 0)
			continue;
		path->len = len;
		buf_add_u8(path, '/');
		buf_add(path, e->d_name, strlen(e->d_name));
		ok = !path->failed;
		if (ok && S_ISDIR(st.st_mode)) {
			const int fd = openat(dirfd(dir), e->d_name, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
			DIR *sub = fd >= 0 ? fdopendir(fd) : NULL;

			if (sub) {
				ok = walk(u, room, used, sub, path);
				closedir(sub);
			} else if (fd >= 0) {
				close(fd);
			}
		} else if (ok && S_ISREG(st.st_mode) && strcmp(e->d_name, ".DS_Store") != 0 && strncmp(e->d_name, "._", 2) != 0) {
			const struct text name = library_text(&u->lib, path->data, path->len);
			const struct text folded = fold(used->rule, &u->lib, name);

			ok = !u->lib.failed;
			if (ok && !bsearch(&folded, used->list, used->count, sizeof(folded), by_text))
				ok = add_file(u, room, name, (uint64_t)st.st_size);
		}
	}
	path->len = len;
	return ok;
}

static bool find_unused(struct unused_files *u, const struct used *used, const struct drive *d)
{
	static const char *const folders[] = { "/Contents", "/PIONEER/USBANLZ", "/PIONEER/Artwork" };
	struct buf path = { 0 };
	size_t room = 0;
	bool ok = true;

	for (size_t i = 0; ok && i < sizeof(folders) / sizeof(*folders); i++) {
		char full[DRIVE_PATH + 32];
		struct stat st;

		snprintf(full, sizeof(full), "%s%s", d->root, folders[i]);
		DIR *dir = lstat(full, &st) == 0 && S_ISDIR(st.st_mode) ? opendir(full) : NULL;
		if (!dir)
			continue;
		path.len = 0;
		buf_add(&path, folders[i], strlen(folders[i]));
		ok = !path.failed && walk(u, &room, used, dir, &path);
		closedir(dir);
	}
	buf_free(&path);
	if (u->count)
		qsort(u->list, u->count, sizeof(*u->list), by_path);
	return ok;
}

static bool find(struct unused_files *u, struct drive *d, const char *root, const struct path_rule *rule)
{
	struct used used = { .rule = rule, .lib = &u->lib };

	*u = (struct unused_files){ 0 };
	if (!drive_open(d, root))
		return stop(u, d->error);
	if (drive_look(d, TEXT("/.Recordbox/journal/journal.log")) != DRIVE_MISSING)
		return stop(u, "an earlier change of the drive is not finished");
	if (change_has_onelibrary(d))
		return stop(u, "the drive also has rekordbox's newer database, which can use other files");
	if (drive_look(d, TEXT("/PIONEER/rekordbox/export.pdb")) != DRIVE_PRESENT)
		return stop(u, "the drive has no library");
	if (!drive_read(d, &u->lib))
		return stop(u, d->error);

	const bool ok = find_used(&used, d) && find_unused(u, &used, d);
	free(used.list);
	return ok || stop(u, "out of memory");
}

bool unused_find(struct unused_files *u, const char *root, const struct path_rule *rule)
{
	struct drive d;

	return find(u, &d, root, rule);
}

bool unused_delete(struct unused_files *u, const char *root, const struct path_rule *rule, const struct text *paths, size_t count)
{
	struct drive d;
	struct text *wanted = NULL;
	size_t deleted = 0;
	bool ok = find(u, &d, root, rule);

	if (ok) {
		wanted = calloc(count + 1, sizeof(*wanted));
		ok = wanted || stop(u, "out of memory");
	}
	if (ok && count) {
		memcpy(wanted, paths, count * sizeof(*wanted));
		qsort(wanted, count, sizeof(*wanted), by_text);
	}
	for (size_t i = 0; ok && i < u->count; i++) {
		if (bsearch(&u->list[i].path, wanted, count, sizeof(*wanted), by_text) && drive_remove(&d, u->list[i].path))
			u->list[deleted++] = u->list[i];
	}
	u->count = deleted;
	free(wanted);
	return ok;
}

void unused_free(struct unused_files *u)
{
	library_free(&u->lib);
	free(u->list);
	u->list = NULL;
	u->count = 0;
}
