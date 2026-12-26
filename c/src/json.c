#include "json.h"

#include <stdio.h>
#include <string.h>

// Values in values.
#define MAX_DEPTH 100

static void skip_space(struct json *in)
{
	while (in->at < in->end && (*in->at == ' ' || *in->at == '\t' || *in->at == '\n' || *in->at == '\r'))
		in->at++;
}

// Skips one character, and the white space around it.
bool json_take(struct json *in, char c)
{
	skip_space(in);
	if (in->at == in->end || *in->at != (uint8_t)c)
		return false;
	in->at++;
	skip_space(in);
	return true;
}

static bool read_hex4(struct json *in, uint32_t *out)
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

// The part of an escape behind the backslash. Without `out` it is skipped, and half a pair of
// surrogates does not matter.
static bool read_escape(struct json *in, struct buf *out)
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
		if (out)
			buf_add_u8(out, (uint8_t)values[name - names]);
		in->at++;
		return true;
	}
	in->at++;
	if (!read_hex4(in, &c))
		return false;
	if (!out)
		return true;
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

bool json_end(struct json *in)
{
	skip_space(in);
	return in->at == in->end;
}

bool json_text(struct json *in, struct buf *out)
{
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
			ok = read_escape(in, out);
		} else if (ok) {
			if (out)
				buf_add(out, in->at, n);
			in->at += n;
		}
	}
	ok = ok && in->at < in->end;
	if (ok)
		in->at++;
	return ok;
}

static bool take_word(struct json *in, const char *word)
{
	const size_t len = strlen(word);

	skip_space(in);
	if ((size_t)(in->end - in->at) < len || memcmp(in->at, word, len) != 0)
		return false;
	in->at += len;
	return true;
}

bool json_bool(struct json *in, bool *out)
{
	*out = take_word(in, "true");
	return *out || take_word(in, "false");
}

// Skips digits, and returns how many there were.
static size_t skip_digits(struct json *in)
{
	const uint8_t *from = in->at;

	while (in->at < in->end && *in->at >= '0' && *in->at <= '9')
		in->at++;
	return (size_t)(in->at - from);
}

// Skips the part of a number before a fraction. Only 0 itself begins with a 0.
static bool skip_whole(struct json *in)
{
	skip_space(in);
	if (in->at < in->end && *in->at == '-')
		in->at++;

	const uint8_t *from = in->at;
	const size_t n = skip_digits(in);
	return n && (n == 1 || *from != '0');
}

bool json_whole(struct json *in, int64_t min, int64_t max, int64_t *out)
{
	uint64_t n = 0;

	skip_space(in);
	const uint8_t *p = in->at;
	const bool minus = p < in->end && *p == '-';
	const uint64_t limit = (uint64_t)INT64_MAX + minus;

	if (!skip_whole(in) || (in->at < in->end && (*in->at == '.' || *in->at == 'e' || *in->at == 'E')))
		return false;
	for (p += minus; p < in->at; p++) {
		const uint64_t digit = (uint64_t)(*p - '0');

		if (n > (limit - digit) / 10)
			return false;
		n = n * 10 + digit;
	}
	// Minus 0 is a number with a fraction to others.
	if (minus && !n)
		return false;
	*out = minus ? -(int64_t)(n - 1) - 1 : (int64_t)n;
	return *out >= min && *out <= max;
}

static bool skip_number(struct json *in)
{
	if (!skip_whole(in))
		return false;
	if (in->at < in->end && *in->at == '.') {
		in->at++;
		if (!skip_digits(in))
			return false;
	}
	if (in->at < in->end && (*in->at | 0x20) == 'e') {
		in->at++;
		if (in->at < in->end && (*in->at == '+' || *in->at == '-'))
			in->at++;
		if (!skip_digits(in))
			return false;
	}
	return true;
}

static bool skip(struct json *in, unsigned depth)
{
	bool object;
	bool more;

	skip_space(in);
	if (in->at == in->end || depth > MAX_DEPTH)
		return false;
	switch (*in->at) {
	case '"':
		return json_text(in, NULL);
	case 't':
		return take_word(in, "true");
	case 'f':
		return take_word(in, "false");
	case 'n':
		return take_word(in, "null");
	case '{':
	case '[':
		object = *in->at == '{';
		in->at++;
		more = !json_take(in, object ? '}' : ']');
		while (more) {
			if (object && (!json_text(in, NULL) || !json_take(in, ':')))
				return false;
			if (!skip(in, depth + 1))
				return false;
			more = json_take(in, ',');
			if (!more && !json_take(in, object ? '}' : ']'))
				return false;
		}
		return true;
	default:
		return skip_number(in);
	}
}

bool json_skip(struct json *in)
{
	return skip(in, 0);
}

bool json_object(struct json *in, bool (*field)(void *context, struct text name, struct json *in), void *context)
{
	struct buf name = { 0 };
	bool ok = json_take(in, '{');
	bool more = ok && !json_take(in, '}');

	while (more) {
		name.len = 0;
		ok = json_text(in, &name) && !name.failed && json_take(in, ':') && field(context, (struct text){ (const char *)name.data, name.len }, in);
		more = ok && json_take(in, ',');
		if (ok && !more)
			ok = json_take(in, '}');
	}
	buf_free(&name);
	return ok;
}

void json_write_text(struct buf *out, struct text t)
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
