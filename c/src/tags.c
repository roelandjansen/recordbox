#define _DEFAULT_SOURCE
#define _FILE_OFFSET_BITS 64
#include "tags.h"

#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "bytes.h"
#include "tags_read.h"

//
// Reading
//

struct source source_memory(const uint8_t *data, size_t len)
{
	return (struct source){ .fd = -1, .size = len, .data = data };
}

static size_t read_file(int fd, uint64_t at, uint8_t *out, size_t len)
{
	size_t done = 0;

	while (done < len) {
		const ssize_t n = pread(fd, out + done, len - done, (off_t)(at + done));

		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0)
			break;
		done += (size_t)n;
	}
	return done;
}

bool source_read(struct source *s, uint64_t at, void *out, size_t len)
{
	if (at > s->size || len > s->size - at)
		return false;
	if (!len)
		return true;
	if (s->fd < 0) {
		memcpy(out, s->data + at, len);
		return true;
	}
	if (len >= SOURCE_WINDOW)
		return read_file(s->fd, at, out, len) == len;
	for (uint8_t *to = out; len > 0;) {
		if (at < s->window_at || at - s->window_at >= s->window_len) {
			// Always from a multiple of its size, so that reading backwards is fast too.
			s->window_at = at / SOURCE_WINDOW * SOURCE_WINDOW;
			s->window_len = read_file(s->fd, s->window_at, s->window, SOURCE_WINDOW);
			if (at - s->window_at >= s->window_len)
				return false;
		}

		const size_t from = (size_t)(at - s->window_at);
		const size_t n = len < s->window_len - from ? len : s->window_len - from;

		memcpy(to, s->window + from, n);
		to += n;
		at += n;
		len -= n;
	}
	return true;
}

bool source_u8(struct source *s, uint64_t at, uint8_t *v)
{
	*v = 0;
	return source_read(s, at, v, 1);
}

bool source_be32(struct source *s, uint64_t at, uint32_t *v)
{
	uint8_t b[4] = { 0 };
	const bool ok = source_read(s, at, b, sizeof(b));

	*v = get_be32(b);
	return ok;
}

bool source_le32(struct source *s, uint64_t at, uint32_t *v)
{
	uint8_t b[4] = { 0 };
	const bool ok = source_read(s, at, b, sizeof(b));

	*v = get_le32(b);
	return ok;
}

bool source_add(struct source *s, uint64_t at, uint64_t len, struct buf *out)
{
	if (at > s->size || len > s->size - at || len > MAX_PART || !buf_reserve(out, (size_t)len))
		return false;
	if (len && !source_read(s, at, out->data + out->len, (size_t)len))
		return false;
	out->len += (size_t)len;
	return true;
}

//
// Texts
//

struct text tags_text(const struct buf *b)
{
	return (struct text){ (const char *)b->data, b->len };
}

struct text tags_cut(struct text t)
{
	while (t.len > 0 && t.s[t.len - 1] == '\0')
		t.len--;
	return t;
}

struct text tags_first(struct text t)
{
	const char *end = t.len ? memchr(t.s, '\0', t.len) : NULL;

	return end ? (struct text){ t.s, (size_t)(end - t.s) } : t;
}

bool tags_utf8(struct text t)
{
	for (size_t at = 0; at < t.len;) {
		uint32_t cp;
		size_t bad;
		const size_t n = utf8_decode((const uint8_t *)t.s + at, t.len - at, &cp, &bad);

		if (!n)
			return false;
		at += n;
	}
	return true;
}

static char small(char c)
{
	return c >= 'A' && c <= 'Z' ? (char)(c + 32) : c;
}

bool tags_same_key(struct text a, struct text b)
{
	if (a.len != b.len)
		return false;
	for (size_t i = 0; i < a.len; i++) {
		if (small(a.s[i]) != small(b.s[i]))
			return false;
	}
	return true;
}

bool tags_number(struct text t, uint32_t *v)
{
	uint64_t n = 0;
	size_t i = t.len > 1 && t.s[0] == '+' ? 1 : 0;

	*v = 0;
	if (!t.len)
		return false;
	for (; i < t.len; i++) {
		if (t.s[i] < '0' || t.s[i] > '9')
			return false;
		n = n * 10 + (uint64_t)(t.s[i] - '0');
		if (n > UINT32_MAX)
			return false;
	}
	*v = (uint32_t)n;
	return true;
}

bool tags_is_png(struct text mime)
{
	return tags_same_key(mime, TEXT("image/png"));
}

uint64_t tags_divide(uint64_t a, uint64_t b)
{
	return b ? (a + b / 2) / b : 0;
}

//
// What was found
//

void tags_set(struct tags *tags, enum tag_text kind, struct text text)
{
	struct buf *b = &tags->texts[kind];

	b->len = 0;
	buf_add(b, text.s, text.len);
	tags->found |= 1u << kind;
}

void tags_give(struct tags *tags, enum tag_text kind, struct text text)
{
	if (!(tags->found & 1u << kind))
		tags_set(tags, kind, text);
}

void tags_give_picture(struct tags *tags, const uint8_t *data, size_t len, bool png)
{
	if (tags->has_picture)
		return;
	buf_add(&tags->picture, data, len);
	tags->has_picture = true;
	tags->png = png;
}

void tags_clear(struct tags *tags)
{
	for (size_t i = 0; i < TAG_TEXTS; i++)
		buf_free(&tags->texts[i]);
	buf_free(&tags->picture);
	tags->found = 0;
	tags->has_picture = false;
	tags->png = false;
}

void tags_move(struct tags *tags, struct tags *from)
{
	memcpy(tags->texts, from->texts, sizeof(tags->texts));
	tags->found = from->found;
	tags->picture = from->picture;
	tags->has_picture = from->has_picture;
	tags->png = from->png;
	memset(from, 0, sizeof(*from));
}

void tags_free(struct tags *tags)
{
	tags_clear(tags);
	memset(tags, 0, sizeof(*tags));
}

// The four digits a year or a date begins with.
static uint32_t year_of(struct text t)
{
	uint32_t year;

	// Only the start may have white space before it.
	while (t.len > 0) {
		uint32_t cp;
		size_t bad;
		const size_t n = utf8_decode((const uint8_t *)t.s, t.len, &cp, &bad);

		if (!n || !text_blank((struct text){ t.s, n }))
			break;
		t.s += n;
		t.len -= n;
	}
	if (t.len < 4 || t.s[0] == '+' || !tags_number((struct text){ t.s, 4 }, &year))
		return 0;
	return year;
}

// The texts that are numbers, and whether there was memory for all.
static bool finish(struct tags *tags)
{
	const bool has_year = tags->found & 1u << TAG_YEAR;

	tags->year = year_of(tags_text(&tags->texts[has_year ? TAG_YEAR : TAG_DATE]));
	tags_number(tags_text(&tags->texts[TAG_TRACK]), &tags->track);
	tags_number(tags_text(&tags->texts[TAG_DISC]), &tags->disc);
	for (size_t i = 0; i < TAG_TEXTS; i++) {
		if (tags->texts[i].failed)
			return false;
	}
	return !tags->picture.failed;
}

//
// Kinds of files
//

typedef bool (*reader)(struct tags *tags, struct source *s);

static reader reader_for(const char *path)
{
	static const struct {
		const char *extension;
		reader read;
	} kinds[] = {
		{ "mp3", tags_mpeg }, { "mp2", tags_mpeg }, { "mp1", tags_mpeg },
		{ "aac", tags_aac },
		{ "flac", tags_flac },
		{ "ogg", tags_ogg },
		{ "m4a", tags_mp4 }, { "mp4", tags_mp4 }, { "alac", tags_mp4 }, { "m4b", tags_mp4 }, { "m4p", tags_mp4 },
		{ "m4r", tags_mp4 }, { "m4v", tags_mp4 }, { "3gp", tags_mp4 },
		{ "wav", tags_wav }, { "wave", tags_wav },
		{ "aif", tags_aiff }, { "aiff", tags_aiff }, { "aifc", tags_aiff }, { "afc", tags_aiff },
	};
	const struct text extension = text_extension(text_file_name((struct text){ path, strlen(path) }));

	for (size_t i = 0; i < sizeof(kinds) / sizeof(*kinds); i++) {
		if (tags_same_key(extension, (struct text){ kinds[i].extension, strlen(kinds[i].extension) }))
			return kinds[i].read;
	}
	return NULL;
}

bool tags_load(struct tags *tags, const char *path)
{
	const reader read = reader_for(path);
	struct source s = { .fd = -1 };
	struct stat st;
	bool ok = false;

	memset(tags, 0, sizeof(*tags));
	if (!read)
		return false;
	// A pipe with such a name must not keep the app waiting.
	s.fd = open(path, O_RDONLY | O_CLOEXEC | O_NONBLOCK);
	if (s.fd < 0)
		return false;
	s.window = malloc(SOURCE_WINDOW);
	if (s.window && fstat(s.fd, &st) == 0 && S_ISREG(st.st_mode)) {
		s.size = (uint64_t)st.st_size;
		ok = read(tags, &s) && finish(tags);
	}
	free(s.window);
	close(s.fd);
	if (!ok)
		tags_free(tags);
	return ok;
}
