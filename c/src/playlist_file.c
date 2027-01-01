#include "playlist_file.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "collection.h"
#include "text_number.h"

static void add(struct buf *out, struct text t)
{
	buf_add(out, t.s, t.len);
}

static bool is_control(char c)
{
	return (uint8_t)c < 0x20 || c == 0x7f;
}

enum playlist_format playlist_format_of(struct text path)
{
	const struct text e = text_extension(text_file_name(path));

	if (text_same_letters(e, TEXT("m3u")) || text_same_letters(e, TEXT("m3u8")))
		return PLAYLIST_M3U;
	return text_same_letters(e, TEXT("pls")) ? PLAYLIST_PLS : text_same_letters(e, TEXT("txt")) ? PLAYLIST_TXT : PLAYLIST_NONE;
}

//
// Writing
//

// A text within one line, and within one column.
static void add_clean(struct buf *out, struct text t)
{
	for (size_t i = 0; i < t.len; i++)
		buf_add_u8(out, t.s[i] == '\n' || t.s[i] == '\r' || t.s[i] == '\t' ? ' ' : (uint8_t)t.s[i]);
}

// One that would not be read again as it is, is written as a location.
static void add_path(struct buf *out, struct text path)
{
	bool plain = text_trim(path).len == path.len;

	for (size_t i = 0; i < path.len; i++)
		plain = plain && !is_control(path.s[i]);
	if (plain)
		add(out, path);
	else
		collection_write_location(out, path);
}

static void add_name(struct buf *out, const struct playlist_entry *e)
{
	if (!text_blank(e->artist)) {
		add_clean(out, e->artist);
		add(out, TEXT(" - "));
	}
	add_clean(out, e->title);
}

static long long seconds(double duration)
{
	return isfinite(duration) && fabs(duration) < 1e15 ? llround(duration) : 0;
}

static void write_m3u(struct buf *out, const struct playlist_entry *entries, size_t count)
{
	add(out, TEXT("#EXTM3U\n"));
	for (size_t i = 0; i < count; i++) {
		char s[48];

		snprintf(s, sizeof(s), "#EXTINF:%lld,", seconds(entries[i].duration));
		buf_add(out, s, strlen(s));
		add_name(out, &entries[i]);
		buf_add_u8(out, '\n');
		add_path(out, entries[i].path);
		buf_add_u8(out, '\n');
	}
}

static void write_pls(struct buf *out, const struct playlist_entry *entries, size_t count)
{
	char s[96];

	add(out, TEXT("[playlist]\n"));
	for (size_t i = 0; i < count; i++) {
		snprintf(s, sizeof(s), "File%zu=", i + 1);
		buf_add(out, s, strlen(s));
		add_path(out, entries[i].path);
		snprintf(s, sizeof(s), "\nTitle%zu=", i + 1);
		buf_add(out, s, strlen(s));
		add_name(out, &entries[i]);
		snprintf(s, sizeof(s), "\nLength%zu=%lld\n", i + 1, seconds(entries[i].duration));
		buf_add(out, s, strlen(s));
	}
	snprintf(s, sizeof(s), "NumberOfEntries=%zu\nVersion=2\n", count);
	buf_add(out, s, strlen(s));
}

static void write_table(struct buf *out, const struct playlist_entry *entries, size_t count)
{
	add(out, TEXT("#\tTrack Title\tArtist\tAlbum\tGenre\tBPM\tRating\tTime\tKey\tDate Added\tLocation\r\n"));
	for (size_t i = 0; i < count; i++) {
		const struct playlist_entry *const e = &entries[i];
		const long long time = e->duration > 0 ? seconds(e->duration) : 0;
		const int stars = e->rating < 5 ? e->rating : 5;
		const struct text first[] = { e->title, e->artist, e->album, e->genre };
		// (A tempo can be any number.)
		char s[400];

		snprintf(s, sizeof(s), "%zu\t", i + 1);
		buf_add(out, s, strlen(s));
		for (size_t k = 0; k < 4; k++) {
			add_clean(out, first[k]);
			buf_add_u8(out, '\t');
		}
		if (e->bpm > 0 && isfinite(e->bpm)) {
			snprintf(s, sizeof(s), "%.2f", e->bpm);
			buf_add(out, s, strlen(s));
		}
		snprintf(s, sizeof(s), "\t%.*s%.*s\t%02lld:%02lld\t", stars, "*****", 5 - stars, "     ", time / 60, time % 60);
		buf_add(out, s, strlen(s));
		add_clean(out, e->key);
		buf_add_u8(out, '\t');
		add_clean(out, e->date_added);
		buf_add_u8(out, '\t');
		add_path(out, e->path);
		add(out, TEXT("\r\n"));
	}
}

static void add_unit(struct buf *out, uint32_t unit)
{
	buf_add_u8(out, (uint8_t)unit);
	buf_add_u8(out, (uint8_t)(unit >> 8));
}

static void add_utf16(struct buf *out, const struct buf *utf8)
{
	add_unit(out, 0xfeff);
	for (size_t at = 0; at < utf8->len;) {
		uint32_t cp;
		size_t bad;
		const size_t n = utf8_decode(utf8->data + at, utf8->len - at, &cp, &bad);

		at += n ? n : bad;
		if (!n)
			cp = 0xfffd;
		if (cp < 0x10000) {
			add_unit(out, cp);
		} else {
			add_unit(out, 0xd800 + ((cp - 0x10000) >> 10));
			add_unit(out, 0xdc00 + ((cp - 0x10000) & 0x3ff));
		}
	}
}

void playlist_write(struct buf *out, enum playlist_format format, const struct playlist_entry *entries, size_t count)
{
	struct buf table = { 0 };

	switch (format) {
	case PLAYLIST_M3U:
		write_m3u(out, entries, count);
		break;
	case PLAYLIST_PLS:
		write_pls(out, entries, count);
		break;
	case PLAYLIST_TXT:
		write_table(&table, entries, count);
		add_utf16(out, &table);
		out->failed = out->failed || table.failed;
		buf_free(&table);
		break;
	default:
		break;
	}
}

//
// Reading
//

// Old files that are not UTF-8 are taken as Latin-1.
static void decode(struct buf *out, const uint8_t *data, size_t len)
{
	struct text t = { (const char *)data, len };
	bool valid = true;

	if (text_starts_with(t, TEXT("\xff\xfe")) || text_starts_with(t, TEXT("\xfe\xff"))) {
		buf_add_utf16_lossy(out, data + 2, len / 2 - 1, data[0] == 0xfe);
		return;
	}
	if (text_starts_with(t, TEXT("\xef\xbb\xbf")))
		t = (struct text){ t.s + 3, t.len - 3 };
	for (size_t at = 0; at < t.len && valid;) {
		uint32_t cp;
		size_t bad;
		const size_t n = utf8_decode((const uint8_t *)t.s + at, t.len - at, &cp, &bad);

		valid = n != 0;
		at += n;
	}
	for (size_t i = 0; i < t.len && !valid; i++)
		buf_add_codepoint(out, (uint8_t)t.s[i]);
	if (valid)
		add(out, t);
}

// Takes the next line. Its end can be that of any system.
static bool next_line(struct text *rest, struct text *line)
{
	size_t n = 0;

	if (!rest->len)
		return false;
	while (n < rest->len && rest->s[n] != '\n' && rest->s[n] != '\r')
		n++;
	*line = (struct text){ rest->s, n };
	n += n < rest->len;
	*rest = (struct text){ rest->s + n, rest->len - n };
	return true;
}

// Splits a text at the first of these; `after` is empty when there is none.
static bool split(struct text t, struct text at, struct text *before, struct text *after)
{
	for (size_t i = 0; at.len <= t.len && i <= t.len - at.len; i++) {
		if (memcmp(t.s + i, at.s, at.len) == 0) {
			*before = (struct text){ t.s, i };
			*after = (struct text){ t.s + i + at.len, t.len - i - at.len };
			return true;
		}
	}
	*before = t;
	*after = (struct text){ 0 };
	return false;
}

// Takes "." and ".." out of a path that begins at `start`, so that it is the one that the library has.
static void shorten(struct buf *paths, size_t start)
{
	char *const s = (char *)paths->data + start;
	const size_t len = paths->len - start;
	size_t to = 0;

	for (size_t i = 0; i < len;) {
		size_t n = 0;

		while (i < len && s[i] == '/')
			i++;
		while (i + n < len && s[i + n] != '/')
			n++;
		if (n == 2 && s[i] == '.' && s[i + 1] == '.') {
			while (to && s[to - 1] != '/')
				to--;
			to -= to != 0;
		} else if (n && !(n == 1 && s[i] == '.')) {
			s[to++] = '/';
			memmove(s + to, s + i, n);
			to += n;
		}
		i += n;
	}
	paths->len = start + to;
}

// The path of an entry: a whole one, a location, or one from the folder of the file. Its text gets its place when all
// of them are there; until then `s` is NULL and only the length is known.
static struct text add_entry_path(struct playlist *p, struct text raw, struct text folder)
{
	const size_t start = p->paths.len;

	raw = text_trim(raw);
	if (!raw.len)
		return raw;
	if (text_starts_with(raw, TEXT("file://"))) {
		collection_read_location(&p->paths, raw);
	} else {
		if (raw.s[0] != '/') {
			add(&p->paths, folder);
			buf_add_u8(&p->paths, '/');
		}
		if (memchr(raw.s, '/', raw.len)) {
			add(&p->paths, raw);
		} else {
			// Windows has "\" between folders.
			for (size_t i = 0; i < raw.len; i++)
				buf_add_u8(&p->paths, raw.s[i] == '\\' ? '/' : (uint8_t)raw.s[i]);
		}
	}
	if (!p->paths.failed && p->paths.len > start && p->paths.data[start] == '/')
		shorten(&p->paths, start);
	return (struct text){ NULL, p->paths.len - start };
}

static void read_name(struct playlist_entry *e, struct text name)
{
	struct text first;
	struct text rest;

	e->artist = (struct text){ 0 };
	if (split(name, TEXT(" - "), &first, &rest)) {
		e->artist = text_trim(first);
		e->title = text_trim(rest);
	} else {
		e->title = text_trim(name);
	}
}

static double positive(double v)
{
	return v > 0 ? v : 0;
}

static void read_m3u(struct playlist *p, struct text rest, struct text folder)
{
	struct playlist_entry e = { 0 };
	struct text line;

	while (next_line(&rest, &line)) {
		line = text_trim(line);
		if (text_starts_with(line, TEXT("#EXTINF:"))) {
			struct text length;
			struct text name;

			e = (struct playlist_entry){ 0 };
			split((struct text){ line.s + 8, line.len - 8 }, TEXT(","), &length, &name);
			// Behind the length there can be more, as in "#EXTINF:-1 logo="x",Name".
			split(text_trim(length), TEXT(" "), &length, &(struct text){ 0 });
			e.duration = positive(text_number(length));
			read_name(&e, name);
		} else if (line.len && line.s[0] != '#') {
			e.path = add_entry_path(p, line, folder);
			buf_add(&p->memory, &e, sizeof(e));
			e = (struct playlist_entry){ 0 };
		}
	}
}

struct pls_line {
	int64_t number;				// of the entry
	size_t order;
	struct text value;
	enum { PLS_FILE, PLS_TITLE, PLS_LENGTH } kind;
};

static int compare_lines(const void *a, const void *b)
{
	const struct pls_line *const x = a;
	const struct pls_line *const y = b;

	if (x->number != y->number)
		return x->number < y->number ? -1 : 1;
	return x->order < y->order ? -1 : x->order > y->order;
}

static bool read_pls_line(struct text line, struct pls_line *l)
{
	static const struct text names[] = { { "file", 4 }, { "title", 5 }, { "length", 6 } };
	struct text key;

	if (!split(line, TEXT("="), &key, &l->value))
		return false;
	key = text_trim(key);
	for (size_t i = 0; i < 3; i++) {
		const size_t n = names[i].len;

		if (key.len > n && text_same_letters((struct text){ key.s, n }, names[i]) && text_whole((struct text){ key.s + n, key.len - n }, &l->number) && l->number >= 0) {
			l->kind = i == 0 ? PLS_FILE : i == 1 ? PLS_TITLE : PLS_LENGTH;
			return true;
		}
	}
	return false;
}

// The entries can be in any order.
static void read_pls(struct playlist *p, struct text rest, struct text folder)
{
	struct buf found = { 0 };
	struct pls_line l = { 0 };
	struct text line;
	struct pls_line *lines;
	size_t count;

	while (next_line(&rest, &line)) {
		if (read_pls_line(line, &l)) {
			l.order++;
			buf_add(&found, &l, sizeof(l));
		}
	}
	lines = (struct pls_line *)(void *)found.data;
	count = found.failed ? 0 : found.len / sizeof(*lines);
	if (count)
		qsort(lines, count, sizeof(*lines), compare_lines);
	for (size_t i = 0; i < count;) {
		struct playlist_entry e = { 0 };
		struct text path = { 0 };
		const int64_t number = lines[i].number;

		for (; i < count && lines[i].number == number; i++) {
			if (lines[i].kind == PLS_FILE)
				path = lines[i].value;
			else if (lines[i].kind == PLS_TITLE)
				read_name(&e, lines[i].value);
			else
				e.duration = positive(text_number(lines[i].value));
		}
		if (text_blank(path))
			continue;
		e.path = add_entry_path(p, path, folder);
		buf_add(&p->memory, &e, sizeof(e));
	}
	p->memory.failed = p->memory.failed || found.failed;
	buf_free(&found);
}

static struct text next_column(struct text *rest)
{
	struct text column;

	split(*rest, TEXT("\t"), &column, rest);
	return text_trim(column);
}

static uint8_t count_stars(struct text t)
{
	size_t n = 0;

	for (size_t i = 0; i < t.len; i++)
		n += t.s[i] == '*' || text_starts_with((struct text){ t.s + i, t.len - i }, TEXT("\xe2\x98\x85"));
	return (uint8_t)(n < 5 ? n : 5);
}

// The names of the columns are in the first line; they can be in any order.
static void read_table(struct playlist *p, struct text rest, struct text folder)
{
	static const struct text names[] = {
		{ "track title", 11 }, { "title", 5 }, { "artist", 6 }, { "album", 5 }, { "genre", 5 }, { "bpm", 3 }, { "rating", 6 }, { "time", 4 }, { "key", 3 }, { "date added", 10 }, { "location", 8 },
	};
	enum { TITLE, TITLE_TOO, ARTIST, ALBUM, GENRE, BPM, RATING, TIME, KEY, DATE_ADDED, LOCATION, NAMES };
	size_t place[NAMES];
	struct text line;
	struct text head;

	if (!next_line(&rest, &head))
		return;
	for (size_t k = 0; k < NAMES; k++)
		place[k] = SIZE_MAX;
	for (size_t i = 0; head.len; i++) {
		const struct text name = next_column(&head);

		for (size_t k = 0; k < NAMES; k++) {
			if (place[k] == SIZE_MAX && text_same_letters(name, names[k]))
				place[k] = i;
		}
	}
	if (place[TITLE_TOO] < place[TITLE])
		place[TITLE] = place[TITLE_TOO];
	if (place[TITLE] == SIZE_MAX && place[LOCATION] == SIZE_MAX)
		return;
	while (next_line(&rest, &line)) {
		struct playlist_entry e = { 0 };

		if (text_blank(line))
			continue;
		for (size_t i = 0; line.len; i++) {
			const struct text t = next_column(&line);

			if (i == place[TITLE])
				e.title = t;
			else if (i == place[ARTIST])
				e.artist = t;
			else if (i == place[ALBUM])
				e.album = t;
			else if (i == place[GENRE])
				e.genre = t;
			else if (i == place[BPM])
				e.bpm = text_number(t);
			else if (i == place[RATING])
				e.rating = count_stars(t);
			else if (i == place[TIME])
				e.duration = text_time(t);
			else if (i == place[KEY])
				e.key = t;
			else if (i == place[DATE_ADDED])
				e.date_added = t;
			else if (i == place[LOCATION])
				e.path = add_entry_path(p, t, folder);
		}
		buf_add(&p->memory, &e, sizeof(e));
	}
}

bool playlist_read(struct playlist *p, enum playlist_format format, const void *data, size_t len, struct text folder)
{
	struct playlist_entry *entries;
	const char *path;
	struct text t;

	decode(&p->text, data, len);
	if (p->text.failed)
		return false;
	t = (struct text){ (const char *)p->text.data, p->text.len };
	if (format == PLAYLIST_M3U)
		read_m3u(p, t, folder);
	else if (format == PLAYLIST_PLS)
		read_pls(p, t, folder);
	else if (format == PLAYLIST_TXT)
		read_table(p, t, folder);
	if (p->memory.failed || p->paths.failed)
		return false;
	entries = (struct playlist_entry *)(void *)p->memory.data;
	p->entries = entries;
	p->count = p->memory.len / sizeof(*entries);
	path = (const char *)p->paths.data;
	for (size_t i = 0; i < p->count; i++) {
		if (entries[i].path.len) {
			entries[i].path.s = path;
			path += entries[i].path.len;
		}
	}
	return true;
}

void playlist_free(struct playlist *p)
{
	buf_free(&p->memory);
	buf_free(&p->text);
	buf_free(&p->paths);
	*p = (struct playlist){ 0 };
}

//
// Names
//

#define NAME_MAX_BYTES 200			// 255 is the most there can be, and something comes behind it

void playlist_file_name(struct buf *out, struct text name)
{
	const size_t start = out->len;
	size_t len = 0;

	name = text_trim(name);
	while (len < name.len) {
		uint32_t cp;
		size_t bad;
		size_t n = utf8_decode((const uint8_t *)name.s + len, name.len - len, &cp, &bad);

		n = n ? n : bad;
		if (len + n > NAME_MAX_BYTES)
			break;
		len += n;
	}
	name = text_trim((struct text){ name.s, len });
	while (name.len && name.s[name.len - 1] == '.')
		name = text_trim((struct text){ name.s, name.len - 1 });
	for (size_t i = 0; i < name.len; i++) {
		const uint8_t c = (uint8_t)name.s[i];

		// (From C2 80 to C2 9F are control characters too.)
		if (c == 0xc2 && i + 1 < name.len && (uint8_t)name.s[i + 1] < 0xa0) {
			buf_add_u8(out, '_');
			i++;
		} else {
			buf_add_u8(out, is_control(name.s[i]) || strchr("/\\:?*\"<>|", c) ? '_' : c);
		}
	}
	if (out->len == start)
		add(out, TEXT("Untitled Playlist"));
}
