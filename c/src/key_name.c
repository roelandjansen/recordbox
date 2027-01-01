#include "key_name.h"

#include <stdbool.h>
#include <string.h>

static bool is_digit(char c)
{
	return c >= '0' && c <= '9';
}

static bool is_letter(char c)
{
	return (c | 0x20) >= 'a' && (c | 0x20) <= 'z';
}

static int from_number(struct text t)
{
	size_t digits = 0;
	int n = 0;

	while (digits < t.len && is_digit(t.s[digits])) {
		n = n < 100 ? n * 10 + (t.s[digits] - '0') : n;
		digits++;
	}
	if (n < 1 || n > 12 || t.len != digits + 1)
		return -1;
	switch (t.s[digits] | 0x20) {
	case 'a':
		return n - 1;
	case 'b':
		return n + 11;
	// Open Key begins with A minor and C major.
	case 'm':
		return (n + 6) % 12;
	case 'd':
		return (n + 6) % 12 + 12;
	default:
		return -1;
	}
}

// What is behind the note: 1 for minor, 0 for major, -1 when it is another word.
static int read_mode(struct text t)
{
	static const struct { struct text word; int minor; } words[] = {
		{ { "", 0 }, 0 }, { { "maj", 3 }, 0 }, { { "major", 5 }, 0 }, { { "dur", 3 }, 0 },
		{ { "m", 1 }, 1 }, { { "min", 3 }, 1 }, { { "minor", 5 }, 1 }, { { "moll", 4 }, 1 },
	};
	size_t len = 0;

	t = text_trim(t);
	while (t.len && (t.s[0] == '-' || t.s[0] == '_')) {
		t.s++;
		t.len--;
	}
	t = text_trim(t);
	while (len < t.len && (is_letter(t.s[len]) || (t.s[len] & 0x80)))
		len++;
	for (size_t i = 0; i < sizeof(words) / sizeof(words[0]); i++) {
		if (text_same_letters((struct text){ t.s, len }, words[i].word))
			return words[i].minor;
	}
	return -1;
}

int key_from_name(struct text name)
{
	static const int notes[] = { 9, 11, 0, 2, 4, 5, 7 };	// A to G, in half tones from C
	static const struct { struct text sign; int add; } signs[] = { { { "#", 1 }, 1 }, { { "\xe2\x99\xaf", 3 }, 1 }, { { "b", 1 }, 11 }, { { "\xe2\x99\xad", 3 }, 11 } };
	struct text t = text_trim(name);
	int note;
	int minor;

	if (!t.len)
		return -1;
	if (is_digit(t.s[0]))
		return from_number(t);
	if (!is_letter(t.s[0]) || (t.s[0] | 0x20) > 'g')
		return -1;
	note = notes[(t.s[0] | 0x20) - 'a'];
	t = (struct text){ t.s + 1, t.len - 1 };
	for (size_t i = 0; i < sizeof(signs) / sizeof(signs[0]); i++) {
		if (text_starts_with(t, signs[i].sign)) {
			note += signs[i].add;
			t = (struct text){ t.s + signs[i].sign.len, t.len - signs[i].sign.len };
			break;
		}
	}
	minor = read_mode(t);
	if (minor < 0)
		return -1;
	// In the circle of fifths, where C is 8B and A minor is 8A
	return minor ? (note * 7 + 4) % 12 : (note * 7 + 7) % 12 + 12;
}
