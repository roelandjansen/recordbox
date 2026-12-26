#include "records.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void records_free(struct records *r)
{
	free(r->list);
	*r = (struct records){ 0 };
}

static int compare(struct text a, struct text b)
{
	const size_t n = a.len < b.len ? a.len : b.len;
	const int order = n ? memcmp(a.s, b.s, n) : 0;

	return order ? order : (a.len > b.len) - (a.len < b.len);
}

// The place of a key, or where it would be.
static size_t place(const struct records *r, struct text key)
{
	size_t from = 0;
	size_t to = r->count;

	while (from < to) {
		size_t mid = from + (to - from) / 2;

		if (compare(r->list[mid].key, key) < 0)
			from = mid + 1;
		else
			to = mid;
	}
	return from;
}

const struct text *records_find(const struct records *r, struct text key)
{
	size_t at = place(r, key);

	return at < r->count && text_equal(r->list[at].key, key) ? &r->list[at].value : NULL;
}

void records_set(struct records *r, struct library *lib, struct text key, struct text value)
{
	size_t at = place(r, key);

	if (at < r->count && text_equal(r->list[at].key, key)) {
		r->list[at].value = value;
		return;
	}
	if (r->count == r->room) {
		size_t room = r->room ? 2 * r->room : 64;
		struct record *list = realloc(r->list, room * sizeof(*list));

		if (!list) {
			lib->failed = true;
			return;
		}
		r->list = list;
		r->room = room;
	}
	memmove(r->list + at + 1, r->list + at, (r->count - at) * sizeof(*r->list));
	r->list[at] = (struct record){ key, value };
	r->count++;
}

void records_remove(struct records *r, size_t index)
{
	r->count--;
	memmove(r->list + index, r->list + index + 1, (r->count - index) * sizeof(*r->list));
}

// ---------------------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------------------

struct input {
	const uint8_t *at;
	const uint8_t *end;
};

static void skip_space(struct input *in)
{
	while (in->at < in->end && (*in->at == ' ' || *in->at == '\t' || *in->at == '\n' || *in->at == '\r'))
		in->at++;
}

// Skips one character, and the white space around it.
static bool take(struct input *in, char c)
{
	skip_space(in);
	if (in->at == in->end || *in->at != (uint8_t)c)
		return false;
	in->at++;
	skip_space(in);
	return true;
}

static bool read_hex4(struct input *in, uint32_t *out)
{
	*out = 0;
	if (in->end - in->at < 4)
		return false;
	for (int i = 0; i < 4; i++) {
		const uint8_t c = *in->at++;

		if (c >= '0' && c <= '9')
			*out = *out * 16 + (uint32_t)(c - '0');
		else if ((c | 0x20) >= 'a' && (c | 0x20) <= 'f')
			*out = *out * 16 + (uint32_t)((c | 0x20) - 'a' + 10);
		else
			return false;
	}
	return true;
}

// The part of an escape behind the backslash.
static bool read_escape(struct input *in, struct buf *out)
{
	static const char names[] = "\"\\/bfnrt";
	static const char values[] = "\"\\/\b\f\n\r\t";
	uint32_t c;
	uint32_t low;

	if (in->at == in->end)
		return false;
	if (*in->at != 'u') {
		const char *name = *in->at ? strchr(names, *in->at) : NULL;

		if (!name)
			return false;
		buf_add_u8(out, (uint8_t)values[name - names]);
		in->at++;
		return true;
	}
	in->at++;
	if (!read_hex4(in, &c))
		return false;
	if (c >= 0xd800 && c < 0xdc00) {
		if (in->end - in->at < 6 || in->at[0] != '\\' || in->at[1] != 'u')
			return false;
		in->at += 2;
		if (!read_hex4(in, &low) || low < 0xdc00 || low > 0xdfff)
			return false;
		c = 0x10000 + ((c - 0xd800) << 10) + (low - 0xdc00);
	} else if (c >= 0xdc00 && c < 0xe000) {
		return false;
	}
	buf_add_codepoint(out, c);
	return true;
}

static bool read_text(struct input *in, struct library *lib, struct text *out)
{
	struct buf b = { 0 };
	bool ok;

	skip_space(in);
	ok = in->at < in->end && *in->at == '"';
	if (ok)
		in->at++;
	while (ok && in->at < in->end && *in->at != '"') {
		uint32_t cp;
		size_t bad;
		size_t n = utf8_decode(in->at, (size_t)(in->end - in->at), &cp, &bad);

		ok = n && cp >= 0x20;
		if (ok && cp == '\\') {
			in->at++;
			ok = read_escape(in, &b);
		} else if (ok) {
			buf_add(&b, in->at, n);
			in->at += n;
		}
	}
	ok = ok && in->at < in->end;
	if (ok) {
		in->at++;
		*out = library_text(lib, b.data, b.len);
	}
	if (b.failed)
		lib->failed = true;
	buf_free(&b);
	return ok;
}

static bool read_number(struct input *in, struct library *lib, struct text *out)
{
	const uint8_t *from = in->at;
	uint64_t n = 0;

	while (in->at < in->end && *in->at >= '0' && *in->at <= '9' && n <= UINT32_MAX)
		n = n * 10 + (uint64_t)(*in->at++ - '0');

	const size_t len = (size_t)(in->at - from);
	*out = library_text(lib, from, len);
	return len && n <= UINT32_MAX && (len == 1 || *from != '0');
}

void records_read(struct records *r, struct library *lib, enum record_kind kind, const uint8_t *data, size_t len)
{
	struct input in = { data, data + len };
	bool ok = len && take(&in, '{');
	bool more = ok && !take(&in, '}');

	while (more) {
		struct text key = { 0 };
		struct text value = { 0 };

		ok = read_text(&in, lib, &key) && take(&in, ':') && (kind == RECORD_TEXTS ? read_text(&in, lib, &value) : read_number(&in, lib, &value));
		if (ok)
			records_set(r, lib, key, value);
		more = ok && take(&in, ',');
		if (ok && !more)
			ok = take(&in, '}');
	}
	skip_space(&in);
	if (!ok || in.at != in.end)
		r->count = 0;
}

void records_load(struct records *r, struct library *lib, const struct drive *d, struct text path, enum record_kind kind)
{
	struct buf b = { 0 };

	if (drive_load(d, path, &b))
		records_read(r, lib, kind, b.data, b.len);
	buf_free(&b);
}

// ---------------------------------------------------------------------------------------
// Writing, as the app does it
// ---------------------------------------------------------------------------------------

static void write_text(struct buf *out, struct text t)
{
	static const char from[] = "\"\\\b\f\n\r\t";
	static const char to[] = "\"\\bfnrt";

	buf_add_u8(out, '"');
	for (size_t i = 0; i < t.len; i++) {
		const char *special = t.s[i] ? strchr(from, t.s[i]) : NULL;
		char code[8];

		if (special) {
			buf_add_u8(out, '\\');
			buf_add_u8(out, (uint8_t)to[special - from]);
		} else if ((uint8_t)t.s[i] < 0x20) {
			snprintf(code, sizeof(code), "\\u%04x", (unsigned)(uint8_t)t.s[i]);
			buf_add(out, code, 6);
		} else {
			buf_add_u8(out, (uint8_t)t.s[i]);
		}
	}
	buf_add_u8(out, '"');
}

void records_write(struct buf *out, const struct records *r, enum record_kind kind)
{
	buf_add_u8(out, '{');
	for (size_t i = 0; i < r->count; i++) {
		buf_add(out, i ? ",\n  " : "\n  ", i ? 4 : 3);
		write_text(out, r->list[i].key);
		buf_add(out, ": ", 2);
		if (kind == RECORD_TEXTS)
			write_text(out, r->list[i].value);
		else
			buf_add(out, r->list[i].value.s, r->list[i].value.len);
	}
	if (r->count)
		buf_add_u8(out, '\n');
	buf_add_u8(out, '}');
}
