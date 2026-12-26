#define _DEFAULT_SOURCE
#include "import.h"

#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>

#include "change.h"

static bool stop(struct import_report *report, const char *why)
{
	snprintf(report->error, sizeof(report->error), "%s", why);
	return false;
}

static bool open_drive(struct import_report *report, struct drive *d, const char *root)
{
	*report = (struct import_report){ 0 };
	return drive_open(d, root) || stop(report, d->error);
}

static bool fetch(struct import_report *report, struct drive *d, struct text path)
{
	report->missing = drive_look(d, path) != DRIVE_PRESENT;
	return drive_fetch(d, path, report->file) || stop(report, d->error);
}

// Makes the folder a path is in, and those above it.
static bool make_folder(struct import_report *report, const char *path)
{
	char dir[DRIVE_PATH];
	char message[DRIVE_PATH + 128];

	snprintf(dir, sizeof(dir), "%s", path);
	for (char *s = dir + 1; (s = strchr(s, '/')); s++) {
		*s = '\0';
		if (mkdir(dir, 0777) != 0 && errno != EEXIST && errno != EISDIR) {
			struct stat st;

			// A folder above can be on a filesystem that says something else.
			if (stat(dir, &st) != 0 || !S_ISDIR(st.st_mode)) {
				snprintf(message, sizeof(message), "%s: %s", dir, strerror(errno));
				return stop(report, message);
			}
		}
		*s = '/';
	}
	return true;
}

// The path for a copy; `n` from 2 on gives another name.
static bool name_copy(struct import_report *report, const char *folder, const struct buf *dir, struct text name, unsigned n)
{
	char number[24] = "";
	size_t dot = name.len;

	for (size_t i = name.len; i-- > 0 && dot == name.len;) {
		if (name.s[i] == '.')
			dot = i;
	}
	if (n > 1)
		snprintf(number, sizeof(number), " (%u)", n);

	const int len = snprintf(report->file, sizeof(report->file), "%s%.*s/%.*s%s%.*s", folder, (int)dir->len, (const char *)dir->data, (int)dot, name.s, number, (int)(name.len - dot), name.s + dot);
	return (len >= 0 && (size_t)len < sizeof(report->file)) || stop(report, "the path of the copy is too long");
}

bool import_music(struct import_report *report, const char *root, struct text path, struct text artist, struct text album, const char *folder)
{
	static const size_t top = sizeof("/Contents") - 1;
	const struct text name = text_file_name(path);
	struct drive d;
	struct buf dir = { 0 };
	struct stat st;
	uint64_t size = 0;
	bool ok = open_drive(report, &d, root);

	if (!ok)
		return false;
	if (!name.len || name.len >= DRIVE_PATH || !drive_size(&d, path, &size)) {
		report->missing = true;
		return stop(report, "the file is not on the drive");
	}
	drive_media_folder(&dir, artist, album);
	ok = !dir.failed || stop(report, "out of memory");
	if (ok) {
		memmove(dir.data, dir.data + top, dir.len - top);
		dir.len -= top;
	}
	for (unsigned n = 1; ok; n++) {
		ok = name_copy(report, folder, &dir, name, n);
		if (!ok || stat(report->file, &st) != 0)
			break;
		report->reused = S_ISREG(st.st_mode) && (uint64_t)st.st_size == size;
		if (report->reused)
			break;
	}
	buf_free(&dir);
	return ok && (report->reused || (make_folder(report, report->file) && fetch(report, &d, path)));
}

bool import_analysis(struct import_report *report, const char *root, struct text path, const char *folder)
{
	static const char *const extensions[] = { ".DAT", ".EXT", ".2EX", ".3EX" };
	struct drive d;
	bool ok = open_drive(report, &d, root);

	if (!ok)
		return false;

	const struct text base = change_analysis_base(&d, path);
	if (!base.len || base.len >= DRIVE_PATH) {
		report->missing = true;
		return stop(report, "the track has no analysis files");
	}
	for (size_t i = 0; ok && i < sizeof(extensions) / sizeof(*extensions); i++) {
		char from[DRIVE_PATH + 8];
		const int from_len = snprintf(from, sizeof(from), "%.*s%s", (int)base.len, base.s, extensions[i]);
		const struct text file = { from, (size_t)from_len };
		const int len = snprintf(report->file, sizeof(report->file), "%s/ANLZ0000%s", folder, extensions[i]);

		if (len < 0 || (size_t)len >= sizeof(report->file))
			return stop(report, "the path of the copy is too long");
		if (drive_look(&d, file) == DRIVE_PRESENT)
			ok = make_folder(report, report->file) && fetch(report, &d, file);
	}
	return ok;
}

bool import_file(struct import_report *report, const char *root, struct text path, const char *to)
{
	struct drive d;

	if (!open_drive(report, &d, root))
		return false;
	if (strlen(to) >= sizeof(report->file))
		return stop(report, "the path of the copy is too long");
	memcpy(report->file, to, strlen(to) + 1);
	return make_folder(report, to) && fetch(report, &d, path);
}
