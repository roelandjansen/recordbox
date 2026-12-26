#include "text.h"

#include <string.h>

#include "buf.h"

bool text_equal(struct text a, struct text b)
{
	return a.len == b.len && (a.len == 0 || memcmp(a.s, b.s, a.len) == 0);
}

// The small letter of a capital, for letters whose two forms have the same length in UTF-8.
static uint32_t small_letter(uint32_t c)
{
	if ((c >= 'A' && c <= 'Z') || (c >= 0xc0 && c <= 0xde && c != 0xd7))
		return c + 0x20;
	if (c == 0x178)
		return 0xff;
	// Pairs of a capital and its small letter; the capital has the even number, or the odd one.
	if ((c >= 0x100 && c <= 0x137 && c != 0x130 && c != 0x131) || (c >= 0x14a && c <= 0x177) || (c >= 0x218 && c <= 0x21b) ||
	    (c >= 0x460 && c <= 0x481) || (c >= 0x48a && c <= 0x4bf) || (c >= 0x4d0 && c <= 0x52f) || (c >= 0x1e00 && c <= 0x1e95) || (c >= 0x1ea0 && c <= 0x1eff))
		return c | 1;
	if ((c >= 0x139 && c <= 0x148) || (c >= 0x179 && c <= 0x17e))
		return c + (c & 1);
	if ((c >= 0x391 && c <= 0x3ab && c != 0x3a2) || (c >= 0x410 && c <= 0x42f))
		return c + 0x20;
	if (c >= 0x400 && c <= 0x40f)
		return c + 0x50;
	return c;
}

bool text_same_letters(struct text a, struct text b)
{
	if (a.len != b.len)
		return false;
	for (size_t at = 0; at < a.len;) {
		uint32_t x;
		uint32_t y;
		size_t bad;
		const size_t n = utf8_decode((const uint8_t *)a.s + at, a.len - at, &x, &bad);
		const size_t m = utf8_decode((const uint8_t *)b.s + at, b.len - at, &y, &bad);

		if (n != m || (n ? small_letter(x) != small_letter(y) : a.s[at] != b.s[at]))
			return false;
		at += n ? n : 1;
	}
	return true;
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

bool text_starts_with(struct text t, struct text start)
{
	return t.len >= start.len && memcmp(t.s, start.s, start.len) == 0;
}

bool text_ends_with(struct text t, struct text end)
{
	return t.len >= end.len && memcmp(t.s + t.len - end.len, end.s, end.len) == 0;
}

struct text text_extension(struct text name)
{
	for (size_t i = name.len; i-- > 1;) {
		if (name.s[i] == '.')
			return (struct text){ name.s + i + 1, name.len - i - 1 };
	}
	return (struct text){ 0 };
}

void text_fold(struct buf *out, struct text t)
{
	for (size_t at = 0; at < t.len;) {
		uint32_t cp;
		size_t bad;
		const size_t n = utf8_decode((const uint8_t *)t.s + at, t.len - at, &cp, &bad);

		if (n)
			buf_add_codepoint(out, small_letter(cp));
		else
			buf_add_u8(out, (uint8_t)t.s[at]);
		at += n ? n : 1;
	}
}
