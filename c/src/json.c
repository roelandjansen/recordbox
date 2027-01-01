#include "json.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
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

#define NUMBER_MAX 400

// The text of a number without its point: that differs between countries for strtod().
static bool take_number(struct json *in, char out[NUMBER_MAX + 20])
{
	const uint8_t *p;
	long exponent = 0;
	size_t n = 0;

	skip_space(in);
	p = in->at;
	if (!skip_number(in) || in->at - p > NUMBER_MAX)
		return false;
	for (bool fraction = false; p < in->at && (*p | 0x20) != 'e'; p++) {
		if (*p == '.') {
			fraction = true;
		} else {
			out[n++] = (char)*p;
			exponent -= fraction;
		}
	}
	if (p < in->at) {
		char digits[8] = "";
		size_t count = 0;
		const bool minus = *++p == '-';
		long given;

		p += *p == '-' || *p == '+';
		while (p < in->at && *p == '0')
			p++;
		// (No number has so large an exponent that more digits matter.)
		while (p < in->at && count < 6)
			digits[count++] = (char)*p++;
		given = strtol(digits, NULL, 10);
		exponent += minus ? -given : given;
	}
	snprintf(out + n, 20, "e%ld", exponent);
	return true;
}

bool json_number(struct json *in, double *out)
{
	char text[NUMBER_MAX + 20];

	if (!take_number(in, text))
		return false;
	*out = strtod(text, NULL);
	return isfinite(*out);
}

bool json_float(struct json *in, float *out)
{
	char text[NUMBER_MAX + 20];

	if (!take_number(in, text))
		return false;
	*out = strtof(text, NULL);
	return isfinite(*out);
}

bool json_null(struct json *in)
{
	return take_word(in, "null");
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

bool json_list(struct json *in, bool (*item)(void *context, struct json *in), void *context)
{
	bool ok = json_take(in, '[');
	bool more = ok && !json_take(in, ']');

	while (more) {
		ok = item(context, in);
		more = ok && json_take(in, ',');
		if (ok && !more)
			ok = json_take(in, ']');
	}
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

static void write_string(struct buf *out, const char *s)
{
	buf_add(out, s, strlen(s));
}

void json_write_whole(struct buf *out, int64_t n)
{
	char text[24];

	snprintf(text, sizeof(text), "%" PRId64, n);
	write_string(out, text);
}

void json_write_bool(struct buf *out, bool on)
{
	write_string(out, on ? "true" : "false");
}

// The digits of a number without a sign, and the power of ten of the first one.
static size_t digits_of(double n, int precision, char out[20], int *power)
{
	char text[40];
	size_t count = 0;
	const char *p = text;

	snprintf(text, sizeof(text), "%.*e", precision - 1, n);
	for (; *p && *p != 'e'; p++) {
		if (*p >= '0' && *p <= '9')
			out[count++] = *p;
	}
	*power = *p ? (int)strtol(p + 1, NULL, 10) : 0;
	while (count > 1 && out[count - 1] == '0')
		count--;
	out[count] = 0;
	return count;
}

static void write_digits(struct buf *out, const char *digits, size_t count, int power, int least, int most)
{
	if (power < least || power > most) {
		char text[8];

		buf_add(out, digits, 1);
		if (count > 1)
			write_string(out, ".");
		buf_add(out, digits + 1, count - 1);
		snprintf(text, sizeof(text), "e%+d", power);
		write_string(out, text);
		return;
	}
	if (power < 0) {
		write_string(out, "0.");
		for (int i = -1; i > power; i--)
			buf_add_u8(out, '0');
		buf_add(out, digits, count);
		return;
	}
	for (int i = 0; i <= power || (size_t)i < count; i++) {
		if (i == power + 1)
			buf_add_u8(out, '.');
		buf_add_u8(out, (size_t)i < count ? (uint8_t)digits[i] : '0');
	}
	if (count <= (size_t)power + 1)
		write_string(out, ".0");
}

// Whether these digits give the number again.
static bool gives(const char *digits, size_t count, int power, double n, bool single)
{
	char text[40];

	snprintf(text, sizeof(text), "%se%d", digits, power - (int)count + 1);
	return single ? strtof(text, NULL) == (float)n : strtod(text, NULL) == n;
}

// From `sure` digits on, which each number keeps, up to `enough`, which are always enough.
static void write_number(struct buf *out, double n, bool single, int sure, int enough)
{
	char digits[20];
	size_t count;
	int power;

	if (!isfinite(n)) {
		write_string(out, "null");
		return;
	}
	if (signbit(n))
		buf_add_u8(out, '-');
	n = fabs(n);
	// (Those close to 0 have fewer digits.)
	if (n < (single ? 1e-37 : 1e-307))
		sure = 1;
	do {
		count = digits_of(n, sure, digits, &power);
	} while (sure++ < enough && !gives(digits, count, power, n, single));
	write_digits(out, digits, count, power, single ? -6 : -5, single ? 12 : 15);
}

void json_write_number(struct buf *out, double n)
{
	write_number(out, n, false, 15, 17);
}

void json_write_float(struct buf *out, float n)
{
	write_number(out, (double)n, true, 6, 9);
}
