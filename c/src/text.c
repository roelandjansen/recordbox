#include "text.h"

#include <string.h>

#include "buf.h"

bool text_equal(struct text a, struct text b)
{
	return a.len == b.len && (a.len == 0 || memcmp(a.s, b.s, a.len) == 0);
}

// Unicode's White_Space property.
static bool is_space(uint32_t c)
{
	return (c >= 0x09 && c <= 0x0d) || c == 0x20 || c == 0x85 || c == 0xa0 || c == 0x1680 || (c >= 0x2000 && c <= 0x200a) || c == 0x2028 || c == 0x2029 ||
	       c == 0x202f || c == 0x205f || c == 0x3000;
}

bool text_blank(struct text t)
{
	for (size_t at = 0; at < t.len;) {
		uint32_t cp;
		size_t bad;
		size_t n = utf8_decode((const uint8_t *)t.s + at, t.len - at, &cp, &bad);

		if (!n || !is_space(cp))
			return false;
		at += n;
	}
	return true;
}

static bool starts_char(char c)
{
	return ((uint8_t)c & 0xc0) != 0x80;
}

size_t text_chars(struct text t)
{
	size_t n = 0;

	for (size_t i = 0; i < t.len; i++)
		n += starts_char(t.s[i]);
	return n;
}

struct text text_clip(struct text t, size_t max)
{
	size_t n = 0;

	for (size_t i = 0; i < t.len; i++) {
		if (starts_char(t.s[i]) && n++ == max)
			return (struct text){ t.s, i };
	}
	return t;
}

struct text text_file_name(struct text path)
{
	size_t end = path.len;

	for (;;) {
		while (end && path.s[end - 1] == '/')
			end--;

		size_t start = end;
		while (start && path.s[start - 1] != '/')
			start--;

		struct text name = { path.s + start, end - start };
		if (name.len == 0 || text_equal(name, TEXT("..")))
			return (struct text){ 0 };
		if (!text_equal(name, TEXT(".")))
			return name;
		// "a/." is "a".
		end = start;
	}
}

uint32_t text_hash(struct text t)
{
	uint32_t h = 2166136261u;

	for (size_t i = 0; i < t.len; i++)
		h = (h ^ (uint8_t)t.s[i]) * 16777619u;
	return h;
}

struct text text_trim(struct text t)
{
	size_t from = 0;
	size_t to = 0;

	for (size_t at = 0; at < t.len;) {
		uint32_t cp;
		size_t bad;
		size_t n = utf8_decode((const uint8_t *)t.s + at, t.len - at, &cp, &bad);
		bool space = n && is_space(cp);

		at += n ? n : bad;
		if (!space)
			to = at;
		else if (to == 0)
			from = at;
	}
	return to ? (struct text){ t.s + from, to - from } : (struct text){ 0 };
}
