#define _GNU_SOURCE
#define _FILE_OFFSET_BITS 64

#include "pack.h"

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "files.h"
#include "json.h"
#include "zip.h"

#define MAX_DATA 16777216			// bytes of the XML, and of an analysis file
#define LIST 2

void pack_free(struct pack *p)
{
	buf_free(&p->folder);
	buf_free(&p->texts);
	buf_free(&p->grids);
	for (size_t i = 0; i < 3; i++)
		buf_free(&p->memory[i]);
	*p = (struct pack){ 0 };
}

static struct text of(const struct buf *b)
{
	return (struct text){ (const char *)b->data, b->len };
}

static const char *path_of(const struct buf *b)
{
	return (const char *)b->data;
}

//
// The XML
//

static bool is_space(char c)
{
	return c == ' ' || (c >= '\t' && c <= '\r');
}

// &#233; or &#xe9; from behind the "&#" up to the ";"; 0 when it is none.
static uint32_t numbered(struct text t)
{
	const bool hex = t.len && (t.s[0] == 'x' || t.s[0] == 'X');
	uint32_t cp = 0;

	if (t.len == hex)
		return 0;
	for (size_t i = hex; i < t.len; i++) {
		const char c = t.s[i];
		uint32_t digit;

		if (c >= '0' && c <= '9')
			digit = (uint32_t)(c - '0');
		else if (hex && (c | 0x20) >= 'a' && (c | 0x20) <= 'f')
			digit = (uint32_t)((c | 0x20) - 'a') + 10;
		else
			return 0;
		cp = cp * (hex ? 16 : 10) + digit;
		if (cp > 0x10ffff)
			return 0;
	}
	return cp >= 0xd800 && cp < 0xe000 ? 0 : cp;
}

// Puts the characters in the place of their names, as in "&amp;". The text only gets shorter.
static struct text plain(char *s, size_t len)
{
	static const struct { struct text name; char c; } names[] = {
		{ { "amp", 3 }, '&' }, { { "lt", 2 }, '<' }, { { "gt", 2 }, '>' }, { { "quot", 4 }, '"' }, { { "apos", 4 }, '\'' },
	};
	size_t to = 0;

	for (size_t i = 0; i < len;) {
		const char *const end = s[i] == '&' ? memchr(s + i, ';', len - i < 12 ? len - i : 12) : NULL;
		const struct text name = { s + i + 1, end ? (size_t)(end - s) - i - 1 : 0 };
		uint32_t cp = 0;

		if (name.len > 1 && name.s[0] == '#')
			cp = numbered((struct text){ name.s + 1, name.len - 1 });
		for (size_t k = 0; end && k < sizeof(names) / sizeof(names[0]); k++) {
			if (text_equal(name, names[k].name))
				cp = (uint32_t)names[k].c;
		}
		if (cp) {
			struct buf one = { 0 };

			i += name.len + 2;
			buf_add_codepoint(&one, cp);
			if (one.len)
				memcpy(s + to, one.data, one.len);
			to += one.len;
			buf_free(&one);
		} else {
			s[to++] = s[i++];
		}
	}
	return (struct text){ s, to };
}

// What is between the "<" and the ">": its name, and then the rest.
struct element {
	struct text name;
	char *at;
	char *end;
	bool closed;				// with "/" at the end
};

// Takes the next attribute with a value in quotes.
static bool next_attribute(struct element *e, struct text *name, struct text *value)
{
	while (e->at < e->end) {
		char *s;
		char *quote;

		while (e->at < e->end && is_space(*e->at))
			e->at++;
		s = e->at;
		while (e->at < e->end && !is_space(*e->at) && *e->at != '=')
			e->at++;
		*name = (struct text){ s, (size_t)(e->at - s) };
		while (e->at < e->end && is_space(*e->at))
			e->at++;
		if (e->at == e->end || *e->at != '=')
			continue;
		do
			e->at++;
		while (e->at < e->end && is_space(*e->at));
		if (e->at == e->end || (*e->at != '"' && *e->at != '\''))
			continue;
		quote = e->at;
		s = memchr(quote + 1, *quote, (size_t)(e->end - quote) - 1);
		if (!s)
			return false;
		e->at = s + 1;
		*value = plain(quote + 1, (size_t)(s - quote) - 1);
		return true;
	}
	return false;
}

// The ">" of an element of which the "<" is before `s`. There can be one in a value too.
static char *find_close(char *s, char *end)
{
	char quote = 0;

	for (char *p = s; p < end; p++) {
		if (quote)
			quote = *p == quote ? 0 : quote;
		else if (*p == '"' || *p == '\'')
			quote = *p;
		else if (*p == '>')
			return p;
	}
	return memchr(s, '>', (size_t)(end - s));
}

// Gives the next element; `*at` moves behind it.
static bool next_element(char **at, char *end, struct element *e)
{
	while (*at < end) {
		char *s = memchr(*at, '<', (size_t)(end - *at));
		char *next;
		char *close;

		if (!s)
			return false;
		s++;
		if (end - s >= 3 && memcmp(s, "!--", 3) == 0) {
			next = memmem(s + 3, (size_t)(end - s) - 3, "-->", 3);
			*at = next ? next + 3 : s;
			continue;
		}
		next = memchr(s, '<', (size_t)(end - s));
		*at = next ? next : end;
		close = find_close(s, *at);
		if (!close)
			continue;
		while (s < close && is_space(*s))
			s++;
		while (close > s && is_space(close[-1]))
			close--;
		e->closed = close > s && close[-1] == '/';
		while (close > s && close[-1] == '/')
			close--;
		e->at = s;
		e->end = close;
		while (e->at < close && !is_space(*e->at))
			e->at++;
		e->name = (struct text){ s, (size_t)(e->at - s) };
		return true;
	}
	return false;
}

static bool whole(struct text t, int64_t *n)
{
	struct json in = { (const uint8_t *)t.s, (const uint8_t *)t.s + t.len };

	if (t.len == 0 || is_space(t.s[0]) || is_space(t.s[t.len - 1]))
		return false;
	// 007 and +7 are numbers here, but not in JSON.
	if (t.s[0] == '+')
		in.at++;
	while (in.end - in.at > 1 && in.at[0] == '0' && in.at[1] >= '0' && in.at[1] <= '9')
		in.at++;
	return json_whole(&in, INT64_MIN, INT64_MAX, n) && json_end(&in);
}

static bool number(struct text t, double *n)
{
	struct json in;

	t = text_trim(t);
	in = (struct json){ (const uint8_t *)t.s, (const uint8_t *)t.s + t.len };
	if (t.len && t.s[0] == '+')
		in.at++;
	while (in.end - in.at > 1 && in.at[0] == '0' && in.at[1] >= '0' && in.at[1] <= '9')
		in.at++;
	return json_number(&in, n) && json_end(&in);
}

struct attributes {
	struct text location;
	struct text name;
	int64_t id;
	int64_t key;
	int64_t mode;
	int64_t attr;
	int64_t seq;
	double bpm;
	bool has_id;
	bool has_key;
	bool has_bpm;
};

// Of two with the same name, the first counts.
static struct attributes read_attributes(struct element *e)
{
	static const char *const names[] = { "id", "key", "mode", "attr", "seq", "bpm", "location", "name" };
	struct attributes a = { .attr = LIST };
	unsigned seen = 0;
	struct text name;
	struct text value;

	while (next_attribute(e, &name, &value)) {
		unsigned i = 0;

		while (i < 8 && !text_equal(name, (struct text){ names[i], strlen(names[i]) }))
			i++;
		if (i == 8 || seen >> i & 1)
			continue;
		seen |= 1u << i;
		switch (i) {
		case 0:
			a.has_id = whole(value, &a.id);
			break;
		case 1:
			a.has_key = whole(value, &a.key);
			break;
		case 2:
			if (!whole(value, &a.mode))
				a.mode = 0;
			break;
		case 3:
			if (!whole(value, &a.attr))
				a.attr = LIST;
			break;
		case 4:
			if (!whole(value, &a.seq))
				a.seq = 0;
			break;
		case 5:
			a.has_bpm = number(value, &a.bpm);
			break;
		case 6:
			a.location = value;
			break;
		default:
			a.name = value;
			break;
		}
	}
	return a;
}

static void set_lists(struct pack *p)
{
	p->tracks = (const struct pack_track *)(const void *)p->memory[0].data;
	p->track_count = p->memory[0].len / sizeof(*p->tracks);
	p->lists = (const struct pack_list *)(const void *)p->memory[1].data;
	p->list_count = p->memory[1].len / sizeof(*p->lists);
	p->members = (const struct pack_member *)(const void *)p->memory[2].data;
	p->member_count = p->memory[2].len / sizeof(*p->members);
}

bool pack_read_list(struct text xml, struct pack *p)
{
	struct element e;
	bool in_tracks = false;
	int64_t list = -1;			// that is open
	char *at;

	buf_add_utf8_lossy(&p->texts, (const uint8_t *)xml.s, xml.len);
	if (p->texts.failed)
		return false;
	// The texts of the pack are in here: it does not grow any more.
	at = (char *)p->texts.data;
	while (p->texts.len && next_element(&at, (char *)p->texts.data + p->texts.len, &e)) {
		if (text_equal(e.name, TEXT("TRACKS"))) {
			in_tracks = !e.closed;
		} else if (text_equal(e.name, TEXT("/TRACKS"))) {
			in_tracks = false;
		} else if (text_equal(e.name, TEXT("TRACK"))) {
			const struct attributes a = read_attributes(&e);

			if (in_tracks && a.has_id && a.location.s) {
				const struct pack_track t = { .id = a.id, .mode = a.mode, .bpm = a.has_bpm ? a.bpm : 0, .has_bpm = a.has_bpm, .location = a.location };

				buf_add(&p->memory[0], &t, sizeof(t));
			} else if (!in_tracks && list >= 0 && a.has_key) {
				const struct pack_member m = { .list = (size_t)list, .track = a.key };

				buf_add(&p->memory[2], &m, sizeof(m));
			}
		} else if (text_equal(e.name, TEXT("LIST"))) {
			const struct attributes a = read_attributes(&e);
			const struct pack_list l = { .name = a.name, .attr = a.attr, .seq = a.seq, .parent = list };

			if (!e.closed)
				list = (int64_t)(p->memory[1].len / sizeof(l));
			buf_add(&p->memory[1], &l, sizeof(l));
			if (p->memory[1].failed)
				return false;
		} else if (text_equal(e.name, TEXT("/LIST")) && list >= 0) {
			list = ((const struct pack_list *)(const void *)p->memory[1].data)[list].parent;
		}
	}
	if (p->memory[0].failed || p->memory[1].failed || p->memory[2].failed)
		return false;
	set_lists(p);
	return true;
}

//
// Paths
//

static bool is_folder(const char *path)
{
	struct stat s;

	if (lstat(path, &s) != 0)
		return false;
	errno = ENOTDIR;
	return S_ISDIR(s.st_mode);
}

static bool is_safe(struct text location)
{
	size_t part = 0;

	for (size_t i = 0; i <= location.len; i++) {
		const char c = i < location.len ? location.s[i] : '/';

		if (c == 0 || c == '\\' || c == ':')
			return false;
		if (c == '/') {
			const struct text t = { location.s + part, i - part };

			if (t.len == 0 || text_equal(t, TEXT(".")) || text_equal(t, TEXT("..")))
				return false;
			part = i + 1;
		}
	}
	return !text_starts_with(location, TEXT("Anlz/")) && !text_starts_with(location, TEXT("__MACOSX/")) && files_is_music(location);
}

// The path of a sample. Each folder on the way must be a real one, and no link; with `make` those that are not there
// are made. The reason why not is in errno.
static bool make_path(struct buf *path, struct text folder, struct text location, bool make)
{
	if (!is_safe(location)) {
		errno = EINVAL;
		return false;
	}
	if (!files_path(path, folder, TEXT(""), TEXT("")) || !is_folder(path_of(path)) || !files_path(path, folder, TEXT("/"), location))
		return false;
	for (size_t i = folder.len + 1; i < path->len; i++) {
		bool ok;

		if (path->data[i] != '/')
			continue;
		path->data[i] = 0;
		ok = (!make || mkdir(path_of(path), 0777) == 0 || errno == EEXIST) && is_folder(path_of(path));
		path->data[i] = '/';
		if (!ok)
			return false;
	}
	return true;
}

bool pack_sample_path(struct text folder, struct text location, struct buf *path)
{
	struct stat s;

	return make_path(path, folder, location, false) && lstat(path_of(path), &s) == 0 && S_ISREG(s.st_mode);
}

//
// Unpacking
//

static bool say(struct buf *error, const char *text)
{
	buf_add(error, text, strlen(text));
	return false;
}

static bool say_why(struct buf *error, const char *what, struct text name, int why)
{
	say(error, what);
	buf_add(error, name.s, name.len);
	say(error, ": ");
	return say(error, strerror(why));
}

static bool take_bytes(void *context, const uint8_t *data, size_t len)
{
	struct buf *out = context;

	buf_add(out, data, len);
	return !out->failed;
}

// Adds a small file of the pack to `out`.
static bool read_data(const struct zip *z, struct text name, struct buf *out)
{
	const struct zip_entry *e = zip_find(z, name);
	const size_t before = out->len;

	if (e && !e->link && e->size <= MAX_DATA && zip_read(z, e, take_bytes, out) == ZIP_OK)
		return true;
	out->len = before;
	return false;
}

struct comparison {
	int fd;
	bool same;
};

static bool compare(void *context, const uint8_t *data, size_t len)
{
	struct comparison *c = context;
	uint8_t there[16384];

	while (c->same && len) {
		const ssize_t n = read(c->fd, there, len < sizeof(there) ? len : sizeof(there));

		if (n < 0 && errno == EINTR)
			continue;
		c->same = n > 0 && memcmp(there, data, (size_t)n) == 0;
		if (c->same) {
			data += n;
			len -= (size_t)n;
		}
	}
	// (The rest is read too, to know that the pack is not damaged.)
	return true;
}

static bool write_part(void *context, const uint8_t *data, size_t len)
{
	return files_write(*(const int *)context, data, len);
}

// Opens a new file beside the one at `path`, which gets that name when it is complete.
static int open_partial(const char *path, struct buf *partial)
{
	for (unsigned i = 0; i < 1000; i++) {
		char end[32];
		int fd;

		snprintf(end, sizeof(end), ".partial%u", i);
		if (!files_path(partial, (struct text){ path, strlen(path) }, (struct text){ end, strlen(end) }, TEXT("")))
			return -1;
		fd = open(path_of(partial), O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0666);
		if (fd >= 0 || errno != EEXIST)
			return fd;
	}
	return -1;
}

static bool write_sample(const struct zip *z, const struct zip_entry *e, const char *path, struct buf *error)
{
	struct buf partial = { 0 };
	int fd = open_partial(path, &partial);
	bool done = false;
	int why = errno;

	if (fd >= 0) {
		const enum zip_result r = zip_read(z, e, write_part, &fd);

		why = errno;
		done = r == ZIP_OK;
		if (done) {
			done = fsync(fd) == 0;
			why = errno;
		}
		if (close(fd) != 0 && done) {
			done = false;
			why = errno;
		}
		if (done) {
			done = files_publish(path_of(&partial), path);
			why = errno;
		}
		if (!done)
			unlink(path_of(&partial));
		if (r == ZIP_DAMAGED)
			why = 0;
	}
	buf_free(&partial);
	if (done)
		return true;
	return why ? say_why(error, "", (struct text){ path, strlen(path) }, why) : say(error, "it is damaged in the pack");
}

enum sample {
	MISSING = 0,				// the pack does not have it
	PRESENT,					// with the bytes of the pack
	CHANGED,					// by the user
};

static bool install(const struct zip *z, const struct zip_entry *e, const char *path, bool reuse, enum sample *is, struct buf *error)
{
	struct comparison c = { .same = true };
	struct stat s;
	enum zip_result r;

	*is = PRESENT;
	if (e->link)
		return say(error, "it is no file in the pack");
	if (lstat(path, &s) != 0)
		return errno == ENOENT ? write_sample(z, e, path, error) : say_why(error, "", (struct text){ path, strlen(path) }, errno);
	if (!reuse || !S_ISREG(s.st_mode)) {
		say(error, "Refusing to replace ");
		return say(error, path);
	}
	if ((uint64_t)s.st_size != e->size) {
		*is = CHANGED;
		return true;
	}
	c.fd = open(path, O_RDONLY | O_NOFOLLOW | O_CLOEXEC);
	if (c.fd < 0)
		return say_why(error, "", (struct text){ path, strlen(path) }, errno);
	r = zip_read(z, e, compare, &c);
	close(c.fd);
	if (r == ZIP_UNREADABLE)
		return say_why(error, "", TEXT("the pack"), errno);
	if (r != ZIP_OK)
		return say(error, "it is damaged in the pack");
	if (!c.same)
		*is = CHANGED;
	return true;
}

// Makes a folder with the name of the pack, or with a number behind it when there is one already.
static bool make_own_folder(struct text archive, struct text to, struct buf *folder, struct buf *error)
{
	struct text name = text_file_name(archive);
	const struct text extension = text_extension(name);
	struct buf valid = { 0 };

	if (extension.s)
		name.len -= extension.len + 1;
	buf_add_utf8_lossy(&valid, (const uint8_t *)name.s, name.len);
	if (!text_equal(of(&valid), name))
		name = TEXT("pack");
	buf_free(&valid);
	if (name.len == 0)
		return say(error, "Invalid pack name");
	if (!files_path(folder, to, TEXT(""), TEXT("")) || !files_make_folders((char *)folder->data, true) || !is_folder(path_of(folder)))
		return say_why(error, "could not make the folder ", to, errno);
	// Another import at the same time can be looking for a name too.
	for (unsigned i = 0;; i++) {
		char number[16] = "";

		if (i)
			snprintf(number, sizeof(number), "(%u)", i);
		if (!files_path(folder, to, TEXT("/"), name))
			return say(error, "out of memory");
		buf_add(folder, number, strlen(number) + 1);
		if (folder->failed)
			return say(error, "out of memory");
		folder->len--;
		if (mkdir(path_of(folder), 0777) == 0)
			return true;
		if (errno != EEXIST) {
			const int why = errno;

			say_why(error, "could not make the folder ", of(folder), why);
			return false;
		}
	}
}

static bool make_this_folder(struct text to, struct buf *folder, struct buf *error)
{
	if (!files_path(folder, to, TEXT(""), TEXT("")) || !files_make_folders((char *)folder->data, true) || !is_folder(path_of(folder)))
		return say_why(error, "could not make the folder ", to, errno);
	return true;
}

// Takes out again what was added to a new folder.
static void remove_folder(const struct pack *p, const enum sample *is)
{
	struct buf path = { 0 };

	if (!p->folder.len)
		return;
	for (size_t i = 0; i < p->track_count; i++) {
		if (!make_path(&path, of(&p->folder), p->tracks[i].location, false))
			continue;
		if (is[i] == PRESENT)
			unlink(path_of(&path));
		// The folders that are empty now.
		for (size_t at = path.len; at-- > p->folder.len + 1;) {
			if (path.data[at] == '/') {
				path.data[at] = 0;
				rmdir(path_of(&path));
			}
		}
	}
	rmdir(path_of(&p->folder));
	buf_free(&path);
}

static bool check_list(struct pack *p, bool own_folder, struct buf *error)
{
	struct pack_track *const tracks = (struct pack_track *)(void *)p->memory[0].data;
	size_t count = 0;

	for (size_t i = 0; i < p->track_count; i++) {
		char *const s = (char *)p->texts.data + (tracks[i].location.s - (const char *)p->texts.data);

		for (size_t k = 0; k < tracks[i].location.len; k++) {
			if (s[k] == '\\')
				s[k] = '/';
		}
		if (!is_safe(tracks[i].location))
			return say(error, "Invalid sample location in sampler_pack.xml");
	}
	for (size_t i = 0; i < p->track_count; i++) {
		if (own_folder || text_same_letters(text_extension(text_file_name(tracks[i].location)), TEXT("wav")))
			tracks[count++] = tracks[i];
	}
	p->track_count = count;
	return count || say(error, "The pack holds no samples.");
}

static const struct zip_entry *find_sample(const struct zip *z, struct text location)
{
	const struct zip_entry *e = zip_find(z, location);
	struct buf name = { 0 };

	if (e)
		return e;
	// Some are made with the other kind of "/".
	buf_add(&name, location.s, location.len);
	for (size_t i = 0; i < name.len; i++) {
		if (name.data[i] == '/')
			name.data[i] = '\\';
	}
	if (!name.failed)
		e = zip_find(z, of(&name));
	buf_free(&name);
	return e;
}

static bool unpack_samples(const struct zip *z, bool own_folder, struct pack *p, enum sample *is, struct buf *error)
{
	struct pack_track *const tracks = (struct pack_track *)(void *)p->memory[0].data;
	struct buf path = { 0 };
	bool done = true;

	for (size_t i = 0; done && i < p->track_count; i++) {
		const struct text location = tracks[i].location;
		const struct zip_entry *e;
		size_t same = 0;
		char name[40];

		// Tracks can share a file.
		while (same < i && !text_equal(tracks[same].location, location))
			same++;
		if (same < i) {
			is[i] = is[same];
		} else if ((e = find_sample(z, location))) {
			struct buf why = { 0 };

			done = make_path(&path, of(&p->folder), location, true) || say_why(&why, "", TEXT("its folder"), errno);
			if (done && !install(z, e, path_of(&path), !own_folder, &is[i], &why)) {
				done = false;
				is[i] = MISSING;
			}
			if (!done) {
				say(error, "Importing ");
				buf_add(error, location.s, location.len);
				say(error, ": ");
				buf_add(error, why.data, why.len);
			}
			buf_free(&why);
		}
		if (done && is[i] == PRESENT) {
			const size_t before = p->grids.len;

			// It has the number of the track, and not its place in the list.
			snprintf(name, sizeof(name), "Anlz/%05lld.DAT", (long long)tracks[i].id);
			read_data(z, (struct text){ name, strlen(name) }, &p->grids);
			tracks[i].grid.len = p->grids.len - before;
		}
	}
	buf_free(&path);
	if (done && p->grids.failed)
		done = say(error, "out of memory");
	return done;
}

// Leaves the tracks that have a file, and gives them their grids.
static bool finish(struct pack *p, const enum sample *is, struct buf *error)
{
	struct pack_track *const tracks = (struct pack_track *)(void *)p->memory[0].data;
	size_t count = 0;
	size_t at = 0;

	for (size_t i = 0; i < p->track_count; i++)
		count += is[i] != MISSING;
	if (!count)
		return say(error, "No listed sample audio in the pack.");
	count = 0;
	for (size_t i = 0; i < p->track_count; i++) {
		if (is[i] == MISSING)
			continue;
		tracks[count] = tracks[i];
		if (tracks[count].grid.len)
			tracks[count].grid.s = (const char *)p->grids.data + at;
		at += tracks[count++].grid.len;
	}
	p->track_count = count;
	return true;
}

static bool unpack_all(const struct zip *z, struct text archive, struct text to, bool own_folder, struct pack *p, struct buf *error)
{
	struct buf xml = { 0 };
	enum sample *is;
	bool done;

	done = read_data(z, TEXT("sampler_pack.xml"), &xml) || say(error, "Missing or damaged sampler_pack.xml");
	done = done && (pack_read_list(of(&xml), p) || say(error, "out of memory"));
	buf_free(&xml);
	if (!done || !check_list(p, own_folder, error))
		return false;
	is = calloc(p->track_count, sizeof(*is));
	if (!is)
		return say(error, "out of memory");
	done = own_folder ? make_own_folder(archive, to, &p->folder, error) : make_this_folder(to, &p->folder, error);
	// (Only a folder that was made here may be removed.)
	if (!done)
		p->folder.len = 0;
	done = done && unpack_samples(z, own_folder, p, is, error) && finish(p, is, error);
	if (!done && own_folder)
		remove_folder(p, is);
	free(is);
	return done;
}

bool pack_unpack(struct text archive, struct text to, bool own_folder, struct pack *p, struct buf *error)
{
	struct buf path = { 0 };
	struct zip z = { .fd = -1 };
	bool done = files_path(&path, archive, TEXT(""), TEXT("")) || say(error, "out of memory");

	if (done) {
		done = zip_open(&z, path_of(&path));
		if (!done && z.fd < 0)
			say_why(error, "could not open ", archive, errno);
		else if (!done)
			say(error, "This file is not a pack of samples.");
	}
	done = done && unpack_all(&z, archive, to, own_folder, p, error);
	zip_close(&z);
	buf_free(&path);
	return done;
}
