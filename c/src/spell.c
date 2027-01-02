#include "spell.h"

#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include "spell_table.h"

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))

// Korean syllables are made of two or three letters, which follow from their number.
#define SYLLABLES 0xac00u
#define SYLLABLE_COUNT 11172u
#define LEADS 0x1100u
#define LEAD_COUNT 19u
#define VOWELS 0x1161u
#define VOWEL_COUNT 21u
#define TAILS 0x11a7u			// the one before the first
#define TAIL_COUNT 28u

// A byte that is not UTF-8, among the characters
#define RAW 0x800000u

// No character before this one changes, or is an accent.
#define FIRST_ACCENT 0x300u

// The characters of a text, each with the order among accents of its kind in the top byte
#define CLASS_SHIFT 24
#define CHARACTER 0x1fffffu

static size_t next(struct text t, size_t at, uint32_t *c)
{
	size_t bad;
	size_t n;

	if ((uint8_t)t.s[at] < 0x80) {
		*c = (uint8_t)t.s[at];
		return 1;
	}
	n = utf8_decode((const uint8_t *)t.s + at, t.len - at, c, &bad);
	if (!n)
		*c = RAW | (uint8_t)t.s[at];
	return n ? n : 1;
}

static void add(struct buf *out, uint32_t c)
{
	if (c & RAW)
		buf_add_u8(out, (uint8_t)c);
	else
		buf_add_codepoint(out, c);
}

// How a character is taken apart; 0 when it is not.
static size_t parts(uint32_t c, uint32_t part[SPELL_PARTS])
{
	size_t from = 0;
	size_t to = COUNT(spell_wholes);

	if (c - SYLLABLES < SYLLABLE_COUNT) {
		const uint32_t n = c - SYLLABLES;

		part[0] = LEADS + n / (VOWEL_COUNT * TAIL_COUNT);
		part[1] = VOWELS + n / TAIL_COUNT % VOWEL_COUNT;
		part[2] = TAILS + n % TAIL_COUNT;
		return n % TAIL_COUNT ? 3 : 2;
	}
	while (from < to) {
		const size_t i = (from + to) / 2;
		const struct spell_whole *const w = &spell_wholes[i];

		if (c < w->c) {
			to = i;
		} else if (c > w->c) {
			from = i + 1;
		} else {
			for (size_t k = 0; k < w->count; k++)
				part[k] = spell_parts[w->at + k];
			return w->count;
		}
	}
	return 0;
}

static uint32_t accent_class(uint32_t c)
{
	size_t from = 0;
	size_t to = COUNT(spell_accents);

	while (from < to) {
		const size_t i = (from + to) / 2;

		if (c < spell_accents[i].first)
			to = i;
		else if (c > spell_accents[i].last)
			from = i + 1;
		else
			return spell_accents[i].class;
	}
	return 0;
}

// The character that two make together; 0 when they stay two.
static uint32_t together(uint32_t a, uint32_t b)
{
	size_t from = 0;
	size_t to = COUNT(spell_pairs);

	if (a - LEADS < LEAD_COUNT && b - VOWELS < VOWEL_COUNT)
		return SYLLABLES + ((a - LEADS) * VOWEL_COUNT + b - VOWELS) * TAIL_COUNT;
	if (a - SYLLABLES < SYLLABLE_COUNT && (a - SYLLABLES) % TAIL_COUNT == 0 && b > TAILS && b < TAILS + TAIL_COUNT)
		return a + b - TAILS;
	while (from < to) {
		const size_t i = (from + to) / 2;
		const struct spell_pair *const p = &spell_pairs[i];

		if (a < p->first || (a == p->first && b < p->second))
			to = i;
		else if (a > p->first || b > p->second)
			from = i + 1;
		else
			return p->c;
	}
	return 0;
}

static uint32_t class_of(uint32_t c)
{
	return c & RAW ? 0 : c >> CLASS_SHIFT;
}

// Puts accents that do not touch each other in their fixed order; those of one kind stay as they are.
static bool sort_accents(uint32_t *list, size_t count)
{
	struct buf sorted = { 0 };
	size_t start[256] = { 0 };
	size_t sum = 0;

	if (count < 32) {
		for (size_t i = 1; i < count; i++) {
			const uint32_t c = list[i];
			size_t k = i;

			for (; k && class_of(list[k - 1]) > class_of(c); k--)
				list[k] = list[k - 1];
			list[k] = c;
		}
		return true;
	}
	if (!buf_reserve(&sorted, count * sizeof(*list)))
		return false;
	for (size_t i = 0; i < count; i++)
		start[class_of(list[i])]++;
	for (size_t i = 0; i < COUNT(start); i++) {
		const size_t n = start[i];

		start[i] = sum;
		sum += n;
	}
	for (size_t i = 0; i < count; i++)
		memcpy(sorted.data + start[class_of(list[i])]++ * sizeof(*list), &list[i], sizeof(*list));
	memcpy(list, sorted.data, count * sizeof(*list));
	buf_free(&sorted);
	return true;
}

static size_t compose(uint32_t *list, size_t count)
{
	size_t kept = 0;
	size_t base = SIZE_MAX;		// the letter that accents go to
	uint32_t last = 0;		// the class of the last one kept after it

	for (size_t i = 0; i < count; i++) {
		const uint32_t class = class_of(list[i]);

		// An accent behind another of its kind, or a letter behind an accent, does not reach the letter.
		if (base != SIZE_MAX && !(list[i] & RAW) && (kept == base + 1 || (last && last < class))) {
			const uint32_t c = together(list[base], list[i] & CHARACTER);

			if (c) {
				list[base] = c;
				continue;
			}
		}
		if (!class)
			base = list[i] & RAW ? SIZE_MAX : kept;
		last = class;
		list[kept++] = list[i];
	}
	return kept;
}

static bool simple(struct text t)
{
	for (size_t at = 0; at < t.len;) {
		uint32_t c;

		at += next(t, at, &c);
		if (!(c & RAW) && c >= FIRST_ACCENT)
			return false;
	}
	return true;
}

void spell_composed(struct buf *out, struct text t)
{
	struct buf b = { 0 };
	uint32_t *list;
	size_t count;

	if (simple(t)) {
		buf_add(out, t.s, t.len);
		return;
	}
	for (size_t at = 0; at < t.len;) {
		uint32_t part[SPELL_PARTS];
		size_t n;

		at += next(t, at, &part[0]);
		n = part[0] & RAW ? 0 : parts(part[0], part);
		for (size_t i = 0; i < (n ? n : 1); i++) {
			if (!(part[i] & RAW))
				part[i] |= accent_class(part[i]) << CLASS_SHIFT;
			buf_add(&b, &part[i], sizeof(part[i]));
		}
	}
	list = (uint32_t *)(void *)b.data;
	count = b.len / sizeof(*list);
	for (size_t i = 0, n; !b.failed && i < count; i += n + 1) {
		for (n = 0; i + n < count && class_of(list[i + n]); n++)
			;
		if (n > 1 && !sort_accents(list + i, n))
			b.failed = true;
	}
	if (b.failed) {
		out->failed = true;
	} else {
		count = compose(list, count);
		for (size_t i = 0; i < count; i++)
			add(out, list[i] & RAW ? list[i] : list[i] & CHARACTER);
	}
	buf_free(&b);
}

void spell_apart(struct buf *out, struct text t)
{
	for (size_t at = 0; at < t.len;) {
		uint32_t part[SPELL_PARTS];
		uint32_t c;
		size_t n = 0;

		at += next(t, at, &c);
		if (!(c & RAW) && !(c >= 0x2000 && c <= 0x2fff) && !(c >= 0xf900 && c <= 0xfaff) && !(c >= 0x2f800 && c <= 0x2faff))
			n = parts(c, part);
		for (size_t i = 0; i < n; i++)
			add(out, part[i]);
		if (!n)
			add(out, c);
	}
}

static void add_small(struct buf *out, uint32_t c)
{
	size_t from = 0;
	size_t to = COUNT(spell_capitals);

	while (from < to) {
		const size_t i = (from + to) / 2;
		const struct spell_capital *const r = &spell_capitals[i];

		if (c < r->first) {
			to = i;
		} else if (c > r->last) {
			from = i + 1;
		} else {
			if ((c - r->first) % r->step == 0)
				c += r->to - r->first;
			break;
		}
	}
	buf_add_codepoint(out, c);
}

void spell_path_key(struct buf *out, struct text path)
{
	struct buf b = { 0 };
	struct text t;

	spell_composed(&b, path);
	t = buf_text(&b);
	for (size_t at = 0; at < t.len;) {
		uint32_t c;

		at += next(t, at, &c);
		if (c & RAW) {
			buf_add_u8(out, (uint8_t)c);
		} else if (c < 0x80) {
			buf_add_u8(out, (uint8_t)(c >= 'A' && c <= 'Z' ? c | 0x20 : c));
		} else if (c == 0x130) {
			// (The only one that becomes two: the dot of the Turkish capital i)
			buf_add_u8(out, 'i');
			buf_add_codepoint(out, 0x307);
		} else {
			add_small(out, c);
		}
	}
	if (b.failed)
		out->failed = true;
	buf_free(&b);
}

static bool ascii(struct text t)
{
	for (size_t i = 0; i < t.len; i++) {
		if ((uint8_t)t.s[i] >= 0x80)
			return false;
	}
	return true;
}

bool spell_same_path(struct text a, struct text b, bool *failed)
{
	struct buf x = { 0 };
	struct buf y = { 0 };
	bool same;

	if (ascii(a) && ascii(b))
		return text_same_letters(a, b);
	spell_path_key(&x, a);
	spell_path_key(&y, b);
	if (x.failed || y.failed)
		*failed = true;
	same = !x.failed && !y.failed && x.len == y.len && memcmp(x.data, y.data, x.len) == 0;
	buf_free(&x);
	buf_free(&y);
	return same;
}
