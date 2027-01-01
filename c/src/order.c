#include "order.h"

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "fold.h"

//
// Searching
//

bool search_start(struct search *s, struct text typed)
{
	const char *t;

	fold_text(&s->memory, typed);
	t = (const char *)s->memory.data;
	for (size_t i = 0; i < s->memory.len;) {
		size_t n = 0;

		while (i + n < s->memory.len && !text_blank((struct text){ t + i + n, 1 }))
			n++;
		if (n) {
			buf_add(&s->words, &n, sizeof(n));
			buf_add(&s->words, t + i, n);
		}
		i += n + 1;
	}
	return !s->memory.failed && !s->words.failed;
}

static bool contains(struct text t, struct text word)
{
	while (t.len >= word.len) {
		const char *const at = memchr(t.s, word.s[0], t.len - word.len + 1);

		if (!at)
			return false;
		if (memcmp(at, word.s, word.len) == 0)
			return true;
		t.len -= (size_t)(at - t.s) + 1;
		t.s = at + 1;
	}
	return false;
}

bool search_has(struct search *s, const struct text *texts, size_t count)
{
	if (!s->words.len)
		return true;
	// (No word has a line end in it, so none is found across two texts.)
	s->memory.len = 0;
	for (size_t i = 0; i < count; i++) {
		fold_text(&s->memory, texts[i]);
		buf_add_u8(&s->memory, '\n');
	}
	for (size_t i = 0; i < s->words.len;) {
		struct text word = { (const char *)s->words.data + i + sizeof(size_t), 0 };

		memcpy(&word.len, s->words.data + i, sizeof(size_t));
		if (!contains((struct text){ (const char *)s->memory.data, s->memory.len }, word))
			return false;
		i += sizeof(size_t) + word.len;
	}
	return true;
}

void search_free(struct search *s)
{
	buf_free(&s->words);
	buf_free(&s->memory);
}

//
// Order
//

static int compare_places(const struct order_row *a, const struct order_row *b)
{
	return a->place < b->place ? -1 : a->place > b->place;
}

static int compare_bytes(struct text a, struct text b)
{
	const size_t n = a.len < b.len ? a.len : b.len;
	const int c = n ? memcmp(a.s, b.s, n) : 0;

	return c ? c : a.len < b.len ? -1 : a.len > b.len;
}

// Something that is no number counts as 0, as there must be one order.
static int compare_numbers(double a, double b)
{
	a = a == a ? a : 0;
	b = b == b ? b : 0;
	return a < b ? -1 : a > b;
}

static int compare_rows(const struct order_row *a, const struct order_row *b, bool text)
{
	const int c = text ? compare_bytes(a->text, b->text) : compare_numbers(a->number, b->number);

	return c ? c : compare_numbers(a->second, b->second);
}

static int numbers_up(const void *a, const void *b)
{
	const int c = compare_rows(a, b, false);

	return c ? c : compare_places(a, b);
}

static int numbers_down(const void *a, const void *b)
{
	const int c = compare_rows(b, a, false);

	return c ? c : compare_places(a, b);
}

static int texts_up(const void *a, const void *b)
{
	const int c = compare_rows(a, b, true);

	return c ? c : compare_places(a, b);
}

static int texts_down(const void *a, const void *b)
{
	const int c = compare_rows(b, a, true);

	return c ? c : compare_places(a, b);
}

// Gives the rows their texts as fold_text makes them, which are in `memory`.
static bool fold_rows(struct order_row *rows, size_t count, struct buf *memory)
{
	struct buf lengths = { 0 };
	const char *s;
	bool done;

	for (size_t i = 0; i < count; i++) {
		const size_t start = memory->len;
		size_t n;

		fold_text(memory, rows[i].text);
		n = memory->len - start;
		buf_add(&lengths, &n, sizeof(n));
	}
	done = !lengths.failed && !memory->failed;
	s = (const char *)memory->data;
	for (size_t i = 0; i < count && done; i++) {
		rows[i].text = (struct text){ s, ((const size_t *)(const void *)lengths.data)[i] };
		s += rows[i].text.len;
	}
	buf_free(&lengths);
	return done;
}

static bool sort_folded(struct order_row *rows, size_t count, int (*compare)(const void *, const void *))
{
	struct buf memory = { 0 };
	const bool done = fold_rows(rows, count, &memory);

	if (done && count)
		qsort(rows, count, sizeof(*rows), compare);
	// (These texts are gone now.)
	for (size_t i = 0; i < count && done; i++)
		rows[i].text = (struct text){ 0 };
	buf_free(&memory);
	return done;
}

bool order_rows(struct order_row *rows, size_t count, enum order_by by, bool down)
{
	if (by == ORDER_LETTERS)
		return sort_folded(rows, count, down ? texts_down : texts_up);
	if (count)
		qsort(rows, count, sizeof(*rows), by == ORDER_BYTES ? (down ? texts_down : texts_up) : (down ? numbers_down : numbers_up));
	return true;
}

//
// Names
//

static bool is_digit(char c)
{
	return c >= '0' && c <= '9';
}

// Takes the next part: digits or other signs.
static struct text take_part(struct text *t)
{
	struct text part = { t->s, 0 };

	while (part.len < t->len && is_digit(t->s[part.len]) == is_digit(t->s[0]))
		part.len++;
	*t = (struct text){ t->s + part.len, t->len - part.len };
	return part;
}

static int compare_names(const void *a, const void *b)
{
	struct text x = ((const struct order_row *)a)->text;
	struct text y = ((const struct order_row *)b)->text;

	while (x.len && y.len) {
		struct text p = take_part(&x);
		struct text q = take_part(&y);
		const bool digits = is_digit(p.s[0]);
		int c;

		if (digits != is_digit(q.s[0]))
			return digits ? -1 : 1;
		while (digits && p.len && p.s[0] == '0')
			p = (struct text){ p.s + 1, p.len - 1 };
		while (digits && q.len && q.s[0] == '0')
			q = (struct text){ q.s + 1, q.len - 1 };
		c = digits && p.len != q.len ? (p.len < q.len ? -1 : 1) : compare_bytes(p, q);
		if (c)
			return c;
	}
	return x.len ? 1 : y.len ? -1 : compare_places(a, b);
}

bool order_names(struct order_row *rows, size_t count)
{
	return sort_folded(rows, count, compare_names);
}

//
// Different values
//

struct value {
	struct text folded;
	struct text text;
};

static int compare_values(const void *a, const void *b)
{
	const struct value *const x = a;
	const struct value *const y = b;
	int c;

	if (!x->text.len || !y->text.len)
		return (y->text.len != 0) - (x->text.len != 0) ? (x->text.len ? -1 : 1) : 0;
	c = compare_bytes(x->folded, y->folded);
	return c ? c : compare_bytes(x->text, y->text);
}

bool order_values(struct buf *out, const struct text *texts, size_t count)
{
	struct buf memory = { 0 };
	struct buf found = { 0 };
	struct value *list;
	const char *s;
	bool done;

	for (size_t i = 0; i < count; i++) {
		const size_t start = memory.len;
		struct value v = { .text = text_trim(texts[i]) };

		fold_text(&memory, v.text);
		v.folded.len = memory.len - start;
		buf_add(&found, &v, sizeof(v));
	}
	done = !memory.failed && !found.failed;
	list = (struct value *)(void *)found.data;
	s = (const char *)memory.data;
	for (size_t i = 0; i < count && done; i++) {
		list[i].folded.s = s;
		s += list[i].folded.len;
	}
	if (count && done)
		qsort(list, count, sizeof(*list), compare_values);
	for (size_t i = 0; i < count && done;) {
		struct order_value v = { list[i].text, 0 };

		for (; i < count && text_equal(list[i].text, v.text); i++)
			v.count++;
		buf_add(out, &v, sizeof(v));
	}
	buf_free(&memory);
	buf_free(&found);
	return done && !out->failed;
}
