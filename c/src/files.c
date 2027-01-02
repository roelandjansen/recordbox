#define _GNU_SOURCE

#include "files.h"

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

bool files_write(int fd, const void *data, size_t len)
{
	const uint8_t *p = data;

	while (len) {
		const ssize_t n = write(fd, p, len);

		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0)
			return false;
		p += n;
		len -= (size_t)n;
	}
	return true;
}

bool files_sync_folder(const char *path)
{
	const int fd = open(path, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
	bool ok;

	if (fd < 0)
		return false;
	// Not every filesystem can do this for a folder.
	ok = fsync(fd) == 0 || errno == EINVAL;
	close(fd);
	return ok;
}

bool files_path(struct buf *out, struct text a, struct text b, struct text c)
{
	out->len = 0;
	buf_add(out, a.s, a.len);
	buf_add(out, b.s, b.len);
	buf_add(out, c.s, c.len);
	buf_add_u8(out, 0);
	if (out->failed) {
		errno = ENOMEM;
		return false;
	}
	out->len--;
	return true;
}

bool files_make_folders(char *path, bool last)
{
	const size_t len = strlen(path);

	for (size_t i = 1; i <= len; i++) {
		const char was = path[i];
		bool made;

		if (was != '/' && !(i == len && last))
			continue;
		path[i] = 0;
		made = mkdir(path, 0777) == 0 || errno == EEXIST;
		path[i] = was;
		if (!made)
			return false;
	}
	return true;
}

bool files_there(const char *path)
{
	struct stat s;

	return lstat(path, &s) == 0;
}

bool files_publish(const char *from, const char *to)
{
	if (renameat2(AT_FDCWD, from, AT_FDCWD, to, RENAME_NOREPLACE) == 0)
		return true;
	// Not every filesystem can do this.
	if (errno != EINVAL && errno != ENOSYS)
		return false;
	if (files_there(to)) {
		errno = EEXIST;
		return false;
	}
	return rename(from, to) == 0;
}

bool files_is_music(struct text path)
{
	static const char *const extensions[] = { "mp3", "m4a", "aac", "mp4", "wav", "aif", "aiff", "flac", "alac", "ogg" };
	const struct text extension = text_extension(text_file_name(path));

	for (size_t i = 0; i < sizeof(extensions) / sizeof(extensions[0]); i++) {
		if (text_same_letters(extension, (struct text){ extensions[i], strlen(extensions[i]) }))
			return true;
	}
	return false;
}

int files_open_partial(const char *path, struct buf *partial)
{
	for (unsigned i = 0; i < 1000; i++) {
		char end[32];
		int fd;

		snprintf(end, sizeof(end), ".partial%u", i);
		if (!files_path(partial, (struct text){ path, strlen(path) }, (struct text){ end, strlen(end) }, TEXT("")))
			return -1;
		fd = open((const char *)partial->data, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0666);
		if (fd >= 0 || errno != EEXIST)
			return fd;
	}
	return -1;
}

static bool replace(const char *path, const void *data, size_t len)
{
	struct buf partial = { 0 };
	struct stat s;
	const bool known = stat(path, &s) == 0;
	const int fd = files_open_partial(path, &partial);
	bool done = false;
	int why = errno;

	if (fd >= 0) {
		// The same people can read it as before.
		done = (!known || fchmod(fd, s.st_mode & 0777) == 0) && files_write(fd, data, len) && fsync(fd) == 0;
		why = errno;
		if (close(fd) != 0 && done) {
			done = false;
			why = errno;
		}
		if (done && rename((const char *)partial.data, path) != 0) {
			done = false;
			why = errno;
		}
		if (!done)
			unlink((const char *)partial.data);
	}
	buf_free(&partial);
	errno = why;
	return done;
}

bool files_save(const char *path, const void *data, size_t len)
{
	// A link stays a link: the file that it leads to is replaced.
	char *const real = realpath(path, NULL);
	const bool done = replace(real ? real : path, data, len);
	const int why = errno;

	free(real);
	errno = why;
	return done;
}

// Gives it the first name that is free.
static bool publish_new(const char *partial, struct buf *path, struct text base, struct text end)
{
	for (unsigned long n = 0;; n++) {
		char number[32] = "";

		if (n)
			snprintf(number, sizeof(number), "(%lu)", n);
		if (!files_path(path, base, (struct text){ number, strlen(number) }, end))
			return false;
		if (files_publish(partial, (const char *)path->data))
			return true;
		if (errno != EEXIST)
			return false;
	}
}

bool files_save_new(struct buf *path, struct text base, struct text end, const void *data, size_t len)
{
	struct buf partial = { 0 };
	bool done = false;
	int why = ENOMEM;
	int fd;

	if (files_path(path, base, end, TEXT(""))) {
		fd = files_open_partial((const char *)path->data, &partial);
		why = errno;
		if (fd >= 0) {
			done = files_write(fd, data, len);
			why = errno;
			if (close(fd) != 0 && done) {
				done = false;
				why = errno;
			}
			if (done) {
				done = publish_new((const char *)partial.data, path, base, end);
				why = errno;
			}
			if (!done)
				unlink((const char *)partial.data);
		}
	}
	buf_free(&partial);
	errno = why;
	return done;
}
