#define _GNU_SOURCE

#include "files.h"

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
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
