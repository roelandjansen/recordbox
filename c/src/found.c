#define _GNU_SOURCE

#include "found.h"

#include <dirent.h>
#include <fcntl.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "files.h"
#include "fold.h"

// A folder to look in
struct folder {
	size_t path;				// where it is in `paths` of the search
	size_t parent;				// SIZE_MAX for the one that was asked for
	dev_t device;
	ino_t number;
};

struct looking {
	struct found *f;
	struct buf folders;
	struct buf paths;			// of the folders, each with a 0 behind it
	bool names;
};

static void add_file(struct looking *l, const char *path, size_t len)
{
	struct found *const f = l->f;
	struct found_file file = { { NULL, len }, { 0 } };

	buf_add(&f->paths, path, len);
	buf_add_u8(&f->paths, 0);
	if (l->names) {
		const size_t start = f->names.len;

		fold_text(&f->names, text_file_name((struct text){ path, len }));
		file.name.len = f->names.len - start;
	}
	// (The texts get their places when all of them are there.)
	buf_add(&f->memory, &file, sizeof(file));
}

static void add_folder(struct looking *l, const char *path, size_t len, size_t parent)
{
	const struct folder one = { .path = l->paths.len, .parent = parent };

	buf_add(&l->paths, path, len);
	buf_add_u8(&l->paths, 0);
	buf_add(&l->folders, &one, sizeof(one));
}

static struct folder *folder_at(struct looking *l, size_t i)
{
	return (struct folder *)(void *)l->folders.data + i;
}

// Whether it is in itself, by a link.
static bool comes_back(struct looking *l, size_t i)
{
	const struct folder *const own = folder_at(l, i);

	for (size_t k = own->parent; k != SIZE_MAX; k = folder_at(l, k)->parent) {
		if (folder_at(l, k)->device == own->device && folder_at(l, k)->number == own->number)
			return true;
	}
	return false;
}

static void look_in(struct looking *l, size_t i, struct buf *path)
{
	const int fd = open((const char *)l->paths.data + folder_at(l, i)->path, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
	DIR *const dir = fd < 0 ? NULL : fdopendir(fd);
	const struct dirent *e;
	struct stat s;
	size_t start;
	bool again;

	if (!dir) {
		if (fd >= 0)
			close(fd);
		return;
	}
	if (fstat(fd, &s) != 0) {
		closedir(dir);
		return;
	}
	folder_at(l, i)->device = s.st_dev;
	folder_at(l, i)->number = s.st_ino;
	path->len = 0;
	buf_add(path, l->paths.data + folder_at(l, i)->path, strlen((const char *)l->paths.data + folder_at(l, i)->path));
	if (!path->len || path->data[path->len - 1] != '/')
		buf_add_u8(path, '/');
	start = path->len;
	again = comes_back(l, i);
	while (!again && (e = readdir(dir)) != NULL) {
		const size_t len = strlen(e->d_name);
		unsigned char type = e->d_type;

		if (type == DT_LNK || type == DT_UNKNOWN)
			type = fstatat(fd, e->d_name, &s, 0) != 0 ? DT_UNKNOWN : S_ISDIR(s.st_mode) ? DT_DIR : S_ISREG(s.st_mode) ? DT_REG : DT_UNKNOWN;
		if ((type != DT_DIR && type != DT_REG) || (e->d_name[0] == '.' && (type == DT_DIR || !l->names)))
			continue;
		if (type == DT_REG && !l->names && !files_is_music((struct text){ e->d_name, len }))
			continue;
		path->len = start;
		buf_add(path, e->d_name, len);
		if (path->failed)
			break;
		if (type == DT_DIR)
			add_folder(l, (const char *)path->data, path->len, i);
		else
			add_file(l, (const char *)path->data, path->len);
		if (l->folders.failed || l->paths.failed)
			break;
	}
	closedir(dir);
}

static int compare_texts(struct text a, struct text b)
{
	const size_t n = a.len < b.len ? a.len : b.len;
	const int c = n ? memcmp(a.s, b.s, n) : 0;

	return c ? c : a.len < b.len ? -1 : a.len > b.len;
}

// By the names of the folders on the way, so that what is in one folder stays together: a "/" comes before all else.
static int compare_paths(struct text a, struct text b)
{
	size_t i = 0;

	while (i < a.len && i < b.len && a.s[i] == b.s[i])
		i++;
	if (i == a.len || i == b.len)
		return a.len < b.len ? -1 : a.len > b.len;
	if (a.s[i] == '/' || b.s[i] == '/')
		return a.s[i] == '/' ? -1 : 1;
	return (uint8_t)a.s[i] < (uint8_t)b.s[i] ? -1 : 1;
}

static int compare_files(const void *a, const void *b)
{
	const struct found_file *const x = a;
	const struct found_file *const y = b;
	const int c = compare_texts(x->name, y->name);

	return c ? c : compare_paths(x->path, y->path);
}

static bool finish(struct found *f)
{
	struct found_file *const files = (struct found_file *)(void *)f->memory.data;
	const size_t count = f->memory.len / sizeof(*files);
	const char *path = (const char *)f->paths.data;
	const char *name = (const char *)f->names.data;

	if (f->memory.failed || f->paths.failed || f->names.failed)
		return false;
	for (size_t i = 0; i < count; i++) {
		files[i].path.s = path;
		path += files[i].path.len + 1;
		if (files[i].name.len) {
			files[i].name.s = name;
			name += files[i].name.len;
		}
	}
	if (count)
		qsort(files, count, sizeof(*files), compare_files);
	for (size_t i = 0; i < count; i++) {
		if (!f->count || !text_equal(files[f->count - 1].path, files[i].path))
			files[f->count++] = files[i];
	}
	f->files = files;
	return true;
}

static bool find(struct found *f, const struct text *places, size_t count, bool names)
{
	struct looking l = { .f = f, .names = names };
	struct buf path = { 0 };
	bool done;

	for (size_t i = 0; i < count; i++) {
		struct stat s;

		path.len = 0;
		buf_add(&path, places[i].s, places[i].len);
		buf_add_u8(&path, 0);
		if (path.failed)
			break;
		if (stat((const char *)path.data, &s) == 0 && S_ISDIR(s.st_mode))
			add_folder(&l, places[i].s, places[i].len, SIZE_MAX);
		else if (!names && files_is_music(places[i]))
			add_file(&l, places[i].s, places[i].len);
	}
	// (More are added on the way.)
	for (size_t i = 0; !l.folders.failed && !l.paths.failed && i < l.folders.len / sizeof(struct folder); i++)
		look_in(&l, i, &path);
	done = !l.folders.failed && !l.paths.failed && !path.failed && finish(f);
	buf_free(&l.folders);
	buf_free(&l.paths);
	buf_free(&path);
	return done;
}

bool find_music(struct found *f, const struct text *places, size_t count)
{
	return find(f, places, count, false);
}

bool find_names(struct found *f, const struct text *places, size_t count)
{
	return find(f, places, count, true);
}

size_t found_named(const struct found *f, struct text name, size_t *first)
{
	struct buf folded = { 0 };
	struct text wanted;
	size_t from = 0;
	size_t to = f->count;
	size_t n = 0;

	fold_text(&folded, name);
	if (folded.failed)
		return 0;
	wanted = (struct text){ (const char *)folded.data, folded.len };
	while (from < to) {
		const size_t i = (from + to) / 2;

		if (compare_texts(f->files[i].name, wanted) < 0)
			from = i + 1;
		else
			to = i;
	}
	while (from + n < f->count && text_equal(f->files[from + n].name, wanted))
		n++;
	*first = from;
	buf_free(&folded);
	return n;
}

void found_free(struct found *f)
{
	buf_free(&f->memory);
	buf_free(&f->paths);
	buf_free(&f->names);
	*f = (struct found){ 0 };
}

size_t find_lost(const struct text *paths, size_t count, uint64_t size)
{
	size_t which = SIZE_MAX;

	if (!size)
		return count == 1 ? 0 : SIZE_MAX;
	for (size_t i = 0; i < count; i++) {
		struct buf path = { 0 };
		struct stat s;
		bool same;

		buf_add(&path, paths[i].s, paths[i].len);
		buf_add_u8(&path, 0);
		same = !path.failed && stat((const char *)path.data, &s) == 0 && s.st_size >= 0 && (uint64_t)s.st_size == size;
		buf_free(&path);
		if (same && which != SIZE_MAX)
			return SIZE_MAX;
		if (same)
			which = i;
	}
	return which;
}
