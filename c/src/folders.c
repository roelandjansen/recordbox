// For getpwuid_r().
#define _POSIX_C_SOURCE 200809L

#include "folders.h"

#include <pwd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

bool folders_home(struct buf *out)
{
	const char *const home = getenv("HOME");
	char names[4096];
	struct passwd user;
	struct passwd *found = NULL;

	if (home && *home) {
		buf_add(out, home, strlen(home));
		return !out->failed;
	}
	if (getpwuid_r(getuid(), &user, names, sizeof(names), &found) != 0 || !found || !found->pw_dir || !*found->pw_dir)
		return false;
	buf_add(out, found->pw_dir, strlen(found->pw_dir));
	return !out->failed;
}

static void add_slash(struct buf *out, size_t start)
{
	if (out->len > start && out->data[out->len - 1] != '/')
		buf_add_u8(out, '/');
}

// A folder that a variable of the desktop names, else the usual one in that of the user
static bool usual(struct buf *out, const char *variable, const char *in_home)
{
	const char *const path = getenv(variable);
	const size_t start = out->len;

	// (A path that does not start at the root does not count.)
	if (path && *path == '/') {
		buf_add(out, path, strlen(path));
		return !out->failed;
	}
	if (!folders_home(out))
		return false;
	add_slash(out, start);
	buf_add(out, in_home, strlen(in_home));
	return !out->failed;
}

bool folders_data(struct buf *out)
{
	return usual(out, "XDG_DATA_HOME", ".local/share");
}

static struct text without_blanks(struct text t)
{
	while (t.len && (t.s[0] == ' ' || t.s[0] == '\t'))
		t = (struct text){ t.s + 1, t.len - 1 };
	while (t.len && (t.s[t.len - 1] == ' ' || t.s[t.len - 1] == '\t'))
		t.len--;
	return t;
}

// The name in `XDG_MUSIC_DIR="$HOME/Music"`, or an empty one
static struct text named(struct text line, struct text *value)
{
	const char *const end = memchr(line.s, '=', line.len);
	struct text name;

	if (!end)
		return (struct text){ 0 };
	name = without_blanks((struct text){ line.s, (size_t)(end - line.s) });
	*value = without_blanks((struct text){ end + 1, line.len - (size_t)(end - line.s) - 1 });
	if (name.len < 8 || memcmp(name.s, "XDG_", 4) != 0 || memcmp(name.s + name.len - 4, "_DIR", 4) != 0)
		return (struct text){ 0 };
	return (struct text){ name.s + 4, name.len - 8 };
}

bool folders_read(struct buf *out, struct text settings, struct text home, const char *which)
{
	for (size_t at = 0; at < settings.len;) {
		const char *const start = settings.s + at;
		const char *const end = memchr(start, '\n', settings.len - at);
		const struct text line = { start, end ? (size_t)(end - start) : settings.len - at };
		struct text v = { 0 };
		const struct text name = named(line, &v);

		at += line.len + 1;
		if (!name.len || name.len != strlen(which) || memcmp(name.s, which, name.len) != 0 || v.len < 2 || v.s[0] != '"' || v.s[v.len - 1] != '"')
			continue;
		v = (struct text){ v.s + 1, v.len - 2 };
		// (The folder of the user itself means that it is switched off.)
		if (v.len > 6 && memcmp(v.s, "$HOME/", 6) == 0) {
			const size_t from = out->len;

			buf_add(out, home.s, home.len);
			add_slash(out, from);
			v = (struct text){ v.s + 6, v.len - 6 };
		} else if (!v.len || v.s[0] != '/') {
			continue;
		}
		for (size_t i = 0; i < v.len; i++) {
			if (v.s[i] == '\\' && ++i == v.len)
				break;
			buf_add_u8(out, (uint8_t)v.s[i]);
		}
		return !out->failed;
	}
	return false;
}

bool folders_user(struct buf *out, const char *which)
{
	struct buf path = { 0 };
	struct buf home = { 0 };
	struct buf settings = { 0 };
	FILE *f = NULL;
	bool found = false;

	if (folders_home(&home) && usual(&path, "XDG_CONFIG_HOME", ".config/user-dirs.dirs")) {
		const char *const config = getenv("XDG_CONFIG_HOME");

		if (config && *config == '/')
			buf_add(&path, "/user-dirs.dirs", 15);
		buf_add_u8(&path, 0);
		if (!path.failed)
			f = fopen((const char *)path.data, "rbe");
	}
	if (f) {
		// (It has a line for each of eight folders.)
		while (settings.len < 1000000 && buf_reserve(&settings, 4096)) {
			const size_t n = fread(settings.data + settings.len, 1, 4096, f);

			settings.len += n;
			if (!n)
				break;
		}
		fclose(f);
		found = settings.len && folders_read(out, (struct text){ (const char *)settings.data, settings.len }, (struct text){ (const char *)home.data, home.len }, which);
	}
	buf_free(&path);
	buf_free(&home);
	buf_free(&settings);
	return found;
}
