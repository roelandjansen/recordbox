#define _GNU_SOURCE

#include "xml.h"

#include <stdio.h>
#include <string.h>

#define MAX_NAME 32					// of a character

static bool is_space(char c)
{
	return c == ' ' || c == '\t' || c == '\n' || c == '\r';
}

//
// Characters
//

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

uint32_t xml_character(struct text name)
{
	if (name.len && name.s[0] == '#')
		return numbered((struct text){ name.s + 1, name.len - 1 });
	return text_equal(name, TEXT("amp")) ? '&' : text_equal(name, TEXT("lt")) ? '<' : text_equal(name, TEXT("gt")) ? '>'
		: text_equal(name, TEXT("quot")) ? '"' : text_equal(name, TEXT("apos")) ? '\'' : 0;
}

static size_t put(char *to, uint32_t cp)
{
	if (cp < 0x80) {
		to[0] = (char)cp;
		return 1;
	}
	if (cp < 0x800) {
		to[0] = (char)(0xc0 | cp >> 6);
		to[1] = (char)(0x80 | (cp & 0x3f));
		return 2;
	}
	if (cp < 0x10000) {
		to[0] = (char)(0xe0 | cp >> 12);
		to[1] = (char)(0x80 | (cp >> 6 & 0x3f));
		to[2] = (char)(0x80 | (cp & 0x3f));
		return 3;
	}
	to[0] = (char)(0xf0 | cp >> 18);
	to[1] = (char)(0x80 | (cp >> 12 & 0x3f));
	to[2] = (char)(0x80 | (cp >> 6 & 0x3f));
	to[3] = (char)(0x80 | (cp & 0x3f));
	return 4;
}

struct text xml_plain(char *s, size_t len, bool *wrong)
{
	const char *const first = len ? memchr(s, '&', len) : NULL;
	size_t to = first ? (size_t)(first - s) : len;

	for (size_t i = to; i < len;) {
		const char *const end = s[i] == '&' ? memchr(s + i, ';', len - i < MAX_NAME ? len - i : MAX_NAME) : NULL;
		const uint32_t cp = end ? xml_character((struct text){ s + i + 1, (size_t)(end - s) - i - 1 }) : 0;

		if (cp) {
			i = (size_t)(end - s) + 1;
			to += put(s + to, cp);
			continue;
		}
		if (s[i] == '&' && wrong)
			*wrong = true;
		s[to++] = s[i++];
	}
	return (struct text){ s, to };
}

//
// Elements
//

bool xml_start(struct xml *x, struct text text)
{
	if (text_starts_with(text, TEXT("\xef\xbb\xbf")))
		text = (struct text){ text.s + 3, text.len - 3 };
	buf_add(&x->memory, text.s, text.len);
	buf_add_u8(&x->memory, 0);
	if (x->memory.failed)
		return false;
	x->memory.len--;
	x->at = (char *)x->memory.data;
	return true;
}

void xml_free(struct xml *x)
{
	buf_free(&x->error);
	buf_free(&x->memory);
	buf_free(&x->list);
	buf_free(&x->names);
	*x = (struct xml){ 0 };
}

static char *end_of(const struct xml *x)
{
	return (char *)x->memory.data + x->memory.len;
}

static enum xml_event wrong(struct xml *x, const char *what, struct text name, const char *more)
{
	char line[40];
	size_t lines = 1;

	for (const char *p = (const char *)x->memory.data; p < x->at && (p = memchr(p, '\n', (size_t)(x->at - p))); p++)
		lines++;
	snprintf(line, sizeof(line), " (line %zu)", lines);
	x->error.len = 0;
	buf_add(&x->error, what, strlen(what));
	buf_add(&x->error, name.s, text_clip(name, 80).len);
	buf_add(&x->error, more, strlen(more));
	buf_add(&x->error, line, strlen(line));
	return XML_WRONG;
}

// The ">" that ends an element; one between quotes does not.
static char *find_close(char *p, char *end)
{
	while (p < end) {
		char *const q = strpbrk(p, ">\"'");

		// (Behind the text is a 0; one within the text ends the search too.)
		if (!q || q >= end)
			return NULL;
		if (*q == '>')
			return q;
		p = memchr(q + 1, *q, (size_t)(end - q) - 1);
		if (!p)
			return NULL;
		p++;
	}
	return NULL;
}

// The end of <!DOCTYPE ...>, in which there can be declarations between [ and ].
static char *find_doctype_end(char *p, char *end)
{
	bool inside = false;

	while (p < end) {
		if (*p == '"' || *p == '\'') {
			p = memchr(p + 1, *p, (size_t)(end - p) - 1);
			if (!p)
				return NULL;
		} else if (end - p >= 4 && memcmp(p, "<!--", 4) == 0) {
			p = memmem(p + 4, (size_t)(end - p) - 4, "-->", 3);
			if (!p)
				return NULL;
		} else if (end - p >= 2 && memcmp(p, "<?", 2) == 0) {
			p = memmem(p + 2, (size_t)(end - p) - 2, "?>", 2);
			if (!p)
				return NULL;
		} else if (*p == '[') {
			inside = true;
		} else if (*p == ']') {
			inside = false;
		} else if (*p == '>' && !inside) {
			return p + 1;
		}
		p++;
	}
	return NULL;
}

// Skips what begins with "<!" or "<?". False when it has no end.
static bool skip_other(struct xml *x)
{
	static const struct { struct text start; struct text end; } kinds[] = {
		{ { "<!--", 4 }, { "-->", 3 } }, { { "<![CDATA[", 9 }, { "]]>", 3 } }, { { "<?", 2 }, { "?>", 2 } },
	};
	const size_t left = (size_t)(end_of(x) - x->at);
	char *next = NULL;

	// "<?" has a name right behind it.
	if (left >= 3 && x->at[1] == '?' && (is_space(x->at[2]) || x->at[2] == '?' || x->at[2] == '>'))
		return false;
	for (size_t i = 0; i < sizeof(kinds) / sizeof(kinds[0]); i++) {
		if (left < kinds[i].start.len || memcmp(x->at, kinds[i].start.s, kinds[i].start.len) != 0)
			continue;
		next = memmem(x->at + kinds[i].start.len, left - kinds[i].start.len, kinds[i].end.s, kinds[i].end.len);
		if (next)
			x->at = next + kinds[i].end.len;
		return next != NULL;
	}
	if (left >= 9 && text_same_letters((struct text){ x->at, 9 }, TEXT("<!DOCTYPE")))
		next = find_doctype_end(x->at + 9, end_of(x));
	if (next)
		x->at = next;
	return next != NULL;
}

static enum xml_event close_element(struct xml *x, char *s, char *close)
{
	struct text open;

	while (close > s && is_space(close[-1]))
		close--;
	x->name = (struct text){ s, (size_t)(close - s) };
	if (!x->depth)
		return wrong(x, "</", x->name, "> closes nothing");
	memcpy(&open, x->names.data + x->names.len - sizeof(open), sizeof(open));
	if (!text_equal(open, x->name))
		return wrong(x, "</", open, "> is missing");
	x->names.len -= sizeof(open);
	x->depth--;
	return XML_CLOSE;
}

enum xml_event xml_next(struct xml *x)
{
	char *const end = end_of(x);
	char *s;
	char *close;
	bool empty;

	x->rest = x->rest_end = NULL;
	x->attribute_count = 0;
	if (x->error.len)
		return XML_WRONG;
	for (;;) {
		s = x->at < end ? memchr(x->at, '<', (size_t)(end - x->at)) : NULL;
		if (!s) {
			x->at = end;
			return XML_END;
		}
		x->at = s;
		if (end - s < 2 || (s[1] != '!' && s[1] != '?'))
			break;
		if (!skip_other(x))
			return wrong(x, "this has no end: ", text_clip((struct text){ s, (size_t)(end - s) }, 20), "");
	}
	// (An element that is closed has no quotes.)
	close = end - s >= 2 && s[1] == '/' ? memchr(s, '>', (size_t)(end - s)) : find_close(s + 1, end);
	if (!close)
		return wrong(x, "this has no end: ", text_clip((struct text){ s, (size_t)(end - s) }, 20), "");
	x->written = (struct text){ s, (size_t)(close - s) + 1 };
	if (s[1] == '/') {
		const enum xml_event e = close_element(x, s + 2, close);

		x->at = close + 1;
		return e;
	}
	x->at = close + 1;
	s++;
	empty = close > s && close[-1] == '/';
	if (empty)
		close--;
	x->rest = s;
	while (x->rest < close && !is_space(*x->rest))
		x->rest++;
	x->rest_end = close;
	x->name = (struct text){ s, (size_t)(x->rest - s) };
	if (empty)
		return XML_EMPTY;
	buf_add(&x->names, &x->name, sizeof(x->name));
	if (x->names.failed)
		return wrong(x, "out of memory", (struct text){ 0 }, "");
	x->depth++;
	return XML_OPEN;
}

static bool is_known(const struct xml *x, struct text name)
{
	const struct xml_attribute *const list = (const struct xml_attribute *)(const void *)x->list.data;

	for (size_t i = 0; i < x->list.len / sizeof(*list); i++) {
		if (text_equal(list[i].name, name))
			return true;
	}
	return false;
}

void xml_read_attributes(struct xml *x)
{
	char *p = x->rest;
	char *const end = x->rest_end;

	x->list.len = 0;
	while (p < end) {
		struct xml_attribute a = { 0 };
		bool bad = false;
		char *s;
		char *close;

		while (p < end && is_space(*p))
			p++;
		if (p == end)
			break;
		s = p;
		while (p < end && *p != '=' && !is_space(*p))
			p++;
		a.name = (struct text){ s, (size_t)(p - s) };
		while (p < end && is_space(*p))
			p++;
		if (p == end || *p != '=') {
			x->wrong++;
			continue;
		}
		p++;
		while (p < end && is_space(*p))
			p++;
		if (p == end || (*p != '"' && *p != '\'')) {
			x->wrong++;
			while (p < end && !is_space(*p))
				p++;
			continue;
		}
		close = memchr(p + 1, *p, (size_t)(end - p) - 1);
		if (!close) {
			x->wrong++;
			break;
		}
		s = p + 1;
		p = close + 1;
		if (is_known(x, a.name)) {
			x->wrong++;
			continue;
		}
		a.value = xml_plain(s, (size_t)(close - s), &bad);
		x->wrong += bad;
		buf_add(&x->list, &a, sizeof(a));
	}
	x->attributes = (const struct xml_attribute *)(const void *)x->list.data;
	x->attribute_count = x->list.len / sizeof(*x->attributes);
	x->rest = x->rest_end = NULL;
	if (x->list.failed) {
		x->attribute_count = 0;
		wrong(x, "out of memory", (struct text){ 0 }, "");
	}
}

bool xml_read_text(struct xml *x, struct text *out)
{
	char *const end = end_of(x);
	char *const start = x->at;
	size_t len = 0;

	for (;;) {
		char *const from = x->at;
		char *const next = from < end ? memchr(from, '<', (size_t)(end - from)) : NULL;
		struct text part;

		x->at = next ? next : end;
		if (!next) {
			wrong(x, "the file ends within an element", (struct text){ 0 }, "");
			return false;
		}
		part = xml_plain(from, (size_t)(next - from), NULL);
		memmove(start + len, part.s, part.len);
		len += part.len;
		if (end - next < 2 || (next[1] != '!' && next[1] != '?'))
			break;
		if (!skip_other(x)) {
			wrong(x, "this has no end: ", text_clip((struct text){ next, (size_t)(end - next) }, 20), "");
			return false;
		}
		if (x->at - next >= 12 && memcmp(next, "<![CDATA[", 9) == 0) {
			const size_t n = (size_t)(x->at - next) - 12;

			memmove(start + len, next + 9, n);
			len += n;
		}
	}
	*out = (struct text){ start, len };
	return xml_next(x) == XML_CLOSE;
}

//
// Writing
//

void xml_write_text(struct buf *out, struct text t)
{
	size_t from = 0;

	for (size_t i = 0; i < t.len; i++) {
		const uint8_t c = (uint8_t)t.s[i];
		const char *with = NULL;
		size_t len = 1;

		// Readers make spaces of line ends and tabs that are written as they are.
		switch (c) {
		case '&':
			with = "&amp;";
			break;
		case '<':
			with = "&lt;";
			break;
		case '>':
			with = "&gt;";
			break;
		case '"':
			with = "&quot;";
			break;
		case '\n':
			with = "&#10;";
			break;
		case '\r':
			with = "&#13;";
			break;
		case '\t':
			with = "&#9;";
			break;
		default:
			if (c < 0x20)
				with = "";
			// U+FFFE and U+FFFF
			if (c == 0xef && t.len - i >= 3 && (uint8_t)t.s[i + 1] == 0xbf && (uint8_t)t.s[i + 2] >= 0xbe) {
				with = "";
				len = 3;
			}
			break;
		}
		if (!with)
			continue;
		buf_add(out, t.s + from, i - from);
		buf_add(out, with, strlen(with));
		i += len - 1;
		from = i + 1;
	}
	if (from < t.len)
		buf_add(out, t.s + from, t.len - from);
}

void xml_write_attribute(struct buf *out, struct text name, struct text value)
{
	buf_add_u8(out, ' ');
	buf_add(out, name.s, name.len);
	buf_add(out, "=\"", 2);
	xml_write_text(out, value);
	buf_add_u8(out, '"');
}
