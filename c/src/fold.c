#include "fold.h"

#include <stddef.h>

#include "fold_table.h"

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))

// Korean syllables are made of two or three letters, which follow from their number.
#define SYLLABLES 0xac00u
#define SYLLABLE_COUNT 11172u

static void fold_syllable(struct buf *out, uint32_t n)
{
	buf_add_codepoint(out, 0x1100 + n / 588);
	buf_add_codepoint(out, 0x1161 + n % 588 / 28);
	if (n % 28)
		buf_add_codepoint(out, 0x11a7 + n % 28);
}

static void fold_character(struct buf *out, uint32_t c)
{
	size_t from = 0;
	size_t to = COUNT(fold_runs);

	if (c - SYLLABLES < SYLLABLE_COUNT) {
		fold_syllable(out, c - SYLLABLES);
		return;
	}
	while (from < to) {
		const size_t i = (from + to) / 2;
		const struct fold_run *const r = &fold_runs[i];

		if (c < r->first) {
			to = i;
		} else if (c > r->last) {
			from = i + 1;
		} else {
			if ((c - r->first) % r->step)
				break;
			if (r->to == FOLD_SEVERAL)
				buf_add(out, fold_texts + r->at, r->len);
			else if (r->to != FOLD_NOTHING)
				buf_add_codepoint(out, r->to + (c - r->first));
			return;
		}
	}
	buf_add_codepoint(out, c);
}

void fold_text(struct buf *out, struct text t)
{
	for (size_t at = 0; at < t.len;) {
		const uint8_t c = (uint8_t)t.s[at];
		uint32_t cp;
		size_t bad;
		size_t n;

		if (c < 0x80) {
			buf_add_u8(out, c >= 'A' && c <= 'Z' ? c | 0x20 : c);
			at++;
			continue;
		}
		n = utf8_decode((const uint8_t *)t.s + at, t.len - at, &cp, &bad);
		if (n)
			fold_character(out, cp);
		else
			buf_add_u8(out, c);
		at += n ? n : 1;
	}
}
