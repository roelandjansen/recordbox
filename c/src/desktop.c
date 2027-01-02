#define _GNU_SOURCE

#include "desktop.h"

#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "run.h"
#include "text_number.h"

bool desktop_open(const char *target)
{
	return run_program((const char *const[]){ "xdg-open", target, NULL }, NULL, NULL) == 0;
}

void desktop_address(struct buf *out, struct text path)
{
	static const char hex[] = "0123456789ABCDEF";

	buf_add(out, "file://", 7);
	for (size_t i = 0; i < path.len; i++) {
		const uint8_t c = (uint8_t)path.s[i];

		if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || (c && strchr("/-_.~", c))) {
			buf_add_u8(out, c);
		} else {
			buf_add_u8(out, '%');
			buf_add_u8(out, (uint8_t)hex[c >> 4]);
			buf_add_u8(out, (uint8_t)hex[c & 15]);
		}
	}
}

bool desktop_show(const char *path)
{
	struct buf list = { 0 };
	struct buf folder = { 0 };
	const char *const end = strrchr(path, '/');
	bool done;

	buf_add(&list, "['", 2);
	desktop_address(&list, (struct text){ path, strlen(path) });
	buf_add(&list, "']", 3);
	done = !list.failed && run_program((const char *const[]){ "gdbus", "call", "--session", "--timeout", "5", "--dest", "org.freedesktop.FileManager1", "--object-path", "/org/freedesktop/FileManager1", "--method", "org.freedesktop.FileManager1.ShowItems", (const char *)list.data, "", NULL }, NULL, NULL) == 0;
	if (!done) {
		buf_add(&folder, path, end ? (size_t)(end - path) + (end == path) : strlen(path));
		buf_add_u8(&folder, 0);
		done = !folder.failed && desktop_open((const char *)folder.data);
	}
	buf_free(&list);
	buf_free(&folder);
	return done;
}

bool desktop_setting(struct buf *out, const char *key)
{
	struct buf said = { 0 };
	const bool done = run_program((const char *const[]){ "gsettings", "get", "org.gnome.desktop.interface", key, NULL }, &said, NULL) == 0 && !said.failed;

	if (done) {
		struct text t = text_trim((struct text){ (const char *)said.data, said.len });

		if (t.len >= 2 && t.s[0] == '\'' && t.s[t.len - 1] == '\'')
			t = (struct text){ t.s + 1, t.len - 2 };
		buf_add(out, t.s, t.len);
	}
	buf_free(&said);
	return done;
}

bool desktop_computer(struct buf *out)
{
	const int fd = open("/proc/sys/kernel/hostname", O_RDONLY | O_CLOEXEC);
	char s[256];
	ssize_t n;
	struct text t;

	if (fd < 0)
		return false;
	n = read(fd, s, sizeof(s));
	close(fd);
	t = text_trim((struct text){ s, n > 0 ? (size_t)n : 0 });
	buf_add(out, t.s, t.len);
	return t.len && !out->failed;
}

// Whether two lists, with commas between what is in them, have something in common.
static bool have_same(struct text a, struct text b)
{
	for (size_t i = 0; i < a.len;) {
		size_t n = 0;

		while (i + n < a.len && a.s[i + n] != ',')
			n++;
		for (size_t k = 0; k < b.len;) {
			size_t m = 0;

			while (k + m < b.len && b.s[k + m] != ',')
				m++;
			if (n && n == m && memcmp(a.s + i, b.s + k, n) == 0)
				return true;
			k += m + 1;
		}
		i += n + 1;
	}
	return false;
}

bool desktop_font(struct buf *file, const char *pattern, const char *families, unsigned *number)
{
	struct buf said = { 0 };
	struct text line[3] = { { 0 } };
	int64_t n = 0;
	bool done = run_program((const char *const[]){ "fc-match", "-f", "%{file}\n%{index}\n%{family}", pattern, NULL }, &said, NULL) == 0 && !said.failed;

	for (size_t i = 0, at = 0; i < 3 && done; i++) {
		const size_t start = at;

		while (at < said.len && said.data[at] != '\n')
			at++;
		line[i] = (struct text){ (const char *)said.data + start, at - start };
		at += at < said.len;
	}
	done = done && line[0].len && text_whole(line[1], &n) && n >= 0 && (!*families || have_same(line[2], (struct text){ families, strlen(families) }));
	if (done) {
		buf_add(file, line[0].s, line[0].len);
		buf_add_u8(file, 0);
		// (The upper half is the number of a variant.)
		*number = (unsigned)(n & 0xffff);
		done = !file->failed;
	}
	buf_free(&said);
	return done;
}
