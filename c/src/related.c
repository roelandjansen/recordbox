#include "related.h"

#include <math.h>
#include <string.h>

#include "fold.h"
#include "text_number.h"

//
// Names
//

enum { TITLE, LABEL, ALBUM, GENRE };

// Appends a text ready to be compared, with one space for brackets and for several spaces.
static void add_plain(struct buf *out, struct text t)
{
	const size_t start = out->len;
	size_t to = start;

	fold_text(out, t);
	if (out->failed)
		return;
	for (size_t i = start; i < out->len; i++) {
		const uint8_t c = out->data[i];
		const bool space = c <= ' ' || strchr("()[]", c);

		if (!space)
			out->data[to++] = c;
		else if (to > start && out->data[to - 1] != ' ')
			out->data[to++] = ' ';
	}
	out->len = to;
}

static struct text all_of(const struct buf *b)
{
	return (struct text){ (const char *)b->data, b->len };
}

// The length of what is between two artists, when that is at the start of this text.
static size_t between(struct text t)
{
	static const struct text signs[] = {
		{ ",", 1 }, { ";", 1 }, { "/", 1 }, { "\n", 1 }, { " feat. ", 7 }, { " feat ", 6 }, { " ft. ", 5 }, { " ft ", 4 }, { " featuring ", 11 }, { " vs. ", 5 }, { " vs ", 4 }, { " x ", 3 }, { " & ", 3 }, { " and ", 5 },
	};

	for (size_t i = 0; i < sizeof(signs) / sizeof(signs[0]); i++) {
		if (text_starts_with(t, signs[i]))
			return signs[i].len;
	}
	return 0;
}

static size_t name_count(const struct related_names *n)
{
	return n->list.len / sizeof(struct text);
}

static struct text name_at(const struct related_names *n, size_t i)
{
	return ((const struct text *)(const void *)n->list.data)[i];
}

static bool has_name(const struct related_names *n, struct text name)
{
	for (size_t i = 0; i < name_count(n); i++) {
		if (text_equal(name_at(n, i), name))
			return true;
	}
	return false;
}

static void read_names(struct related_names *n, const struct related_track *t)
{
	const struct text texts[] = { t->artist, t->remixer, t->original_artist };
	struct text all;
	size_t start = 0;

	n->text.len = 0;
	n->list.len = 0;
	for (size_t i = 0; i < 3; i++) {
		struct buf one = { 0 };

		add_plain(&one, texts[i]);
		buf_add(&n->text, one.data, one.len);
		buf_add_u8(&n->text, '\n');
		n->text.failed = n->text.failed || one.failed;
		buf_free(&one);
	}
	if (n->text.failed)
		return;
	all = all_of(&n->text);
	for (size_t i = 0; i < all.len;) {
		const size_t step = between((struct text){ all.s + i, all.len - i });

		if (step) {
			const struct text name = text_trim((struct text){ all.s + start, i - start });

			if (name.len && !n->list.failed && !has_name(n, name))
				buf_add(&n->list, &name, sizeof(name));
			start = i + step;
		}
		i += step ? step : 1;
	}
}

static bool in_word(char c)
{
	return (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || (uint8_t)c >= 0x80;
}

// Whether a name is in a title, as whole words.
static bool names_it(struct text title, struct text name)
{
	for (size_t i = 0; i + name.len <= title.len; i++) {
		if (memcmp(title.s + i, name.s, name.len) == 0 && (i == 0 || !in_word(title.s[i - 1]) || !in_word(name.s[0])) && (i + name.len == title.len || !in_word(title.s[i + name.len]) || !in_word(name.s[name.len - 1])))
			return true;
	}
	return false;
}

static bool has_one(const struct related_names *n, struct text title)
{
	for (size_t i = 0; i < name_count(n); i++) {
		if (name_at(n, i).len > 2 && names_it(title, name_at(n, i)))
			return true;
	}
	return false;
}

// Whether a text is the same as one of the source, which is not empty.
static bool is_same(struct related *r, struct text own, struct text other)
{
	r->scratch.len = 0;
	fold_text(&r->scratch, text_trim(other));
	return own.len && text_equal(own, all_of(&r->scratch));
}

static double association(struct related *r, const struct related_track *t)
{
	size_t shared = 0;
	double s = 0;

	read_names(&r->other, t);
	for (size_t i = 0; i < name_count(&r->names); i++)
		shared += has_name(&r->other, name_at(&r->names, i));
	if (shared) {
		s += 0.5 + 0.1 * (double)((shared < 3 ? shared : 3) - 1);
	} else {
		r->scratch.len = 0;
		add_plain(&r->scratch, t->title);
		if (has_one(&r->names, all_of(&r->scratch)) || has_one(&r->other, r->texts[TITLE]))
			s += 0.35;
	}
	if (is_same(r, r->texts[LABEL], t->label))
		s += 0.3;
	if (is_same(r, r->texts[ALBUM], t->album))
		s += 0.15;
	if (is_same(r, r->texts[GENRE], t->genre))
		s += 0.1;
	return fmin(s, 1);
}

//
// Numbers
//

struct mean {
	double sum;
	double weight;
};

static void add_part(struct mean *m, double score, double weight)
{
	m->sum += score * weight;
	m->weight += weight;
}

static int32_t year_of(const struct related_track *t)
{
	int64_t year = 0;

	if (t->year > 1900)
		return t->year;
	return t->release_date.len >= 4 && text_whole((struct text){ t->release_date.s, 4 }, &year) && year > 1900 ? (int32_t)year : 0;
}

static bool is_key(int32_t key)
{
	return key >= 0 && key < 24;
}

// The difference in percent, also when one has half the tempo of the other. Negative when one has none.
static double tempo_gap(double a, double b)
{
	double least;

	if (!(a > 0) || !(b > 0))
		return -1;
	least = fabs((b - a) / a * 100);
	least = fmin(least, fabs((b * 2 - a) / a * 100));
	return fmin(least, fabs((b / 2 - a) / a * 100));
}

static double square(double x)
{
	return x * x;
}

static struct mean mood(const struct related *r, const struct related_track *t, double gap)
{
	struct mean m = { 0 };
	size_t shared = 0;

	if (is_key(r->key) && is_key(t->key))
		add_part(&m, r->key / 12 == t->key / 12, 0.25);
	if (r->has_sound && t->has_sound) {
		const double d = sqrt(square(r->sound[0] - t->sound[0]) + square(r->sound[1] - t->sound[1]) + square(r->sound[2] - t->sound[2])) / 0.25 + fabs(r->sound[3] - t->sound[3]) / 0.5;

		add_part(&m, fmax(1 - d, 0), 0.45);
	}
	if (gap >= 0)
		add_part(&m, fmax(1 - gap / 12, 0), 0.15);
	if (r->tag_count && t->tag_count) {
		for (size_t i = 0; i < r->tag_count; i++) {
			for (size_t k = 0; k < t->tag_count; k++)
				shared += r->tags[i] == t->tags[k];
		}
		add_part(&m, (double)shared / (double)(r->tag_count + t->tag_count) * 2, 0.15);
	}
	return m;
}

// How well they mix: a tempo within 8 percent, and keys that are close on the key wheel.
static struct mean mix(const struct related *r, const struct related_track *t, double gap)
{
	struct mean m = { 0 };

	if (gap >= 0)
		add_part(&m, fmax(1 - gap / 8, 0), 0.55);
	if (is_key(r->key) && is_key(t->key)) {
		const int32_t d = (r->key % 12 - t->key % 12 + 12) % 12;

		add_part(&m, fmax(1 - (double)((d < 6 ? d : 12 - d) + (r->key / 12 != t->key / 12)) / 3, 0), 0.45);
	}
	return m;
}

bool related_start(struct related *r, const struct related_track *source)
{
	const struct text texts[] = { source->title, source->label, source->album, source->genre };
	size_t ends[4];
	size_t start = 0;

	r->bpm = source->bpm;
	r->key = source->key;
	r->year = year_of(source);
	r->tags = source->tags;
	r->tag_count = source->tag_count;
	r->has_sound = source->has_sound;
	memcpy(r->sound, source->sound, sizeof(r->sound));
	read_names(&r->names, source);
	// (Only the title is searched for names.)
	add_plain(&r->memory, texts[TITLE]);
	ends[TITLE] = r->memory.len;
	for (size_t i = LABEL; i <= GENRE; i++) {
		fold_text(&r->memory, text_trim(texts[i]));
		ends[i] = r->memory.len;
	}
	for (size_t i = TITLE; i <= GENRE; i++) {
		r->texts[i] = (struct text){ (const char *)r->memory.data + start, ends[i] - start };
		start = ends[i];
	}
	return !r->memory.failed && !r->names.text.failed && !r->names.list.failed;
}

struct related_scores related_compare(struct related *r, const struct related_track *t)
{
	const double gap = tempo_gap(r->bpm, t->bpm);
	const int32_t year = year_of(t);
	const struct mean own_mood = mood(r, t, gap);
	const struct mean own_mix = mix(r, t, gap);
	struct related_scores s = { .association = association(r, t) };
	struct mean all = { 0 };

	// (Something that is not known has no part in the rank.)
	add_part(&all, s.association, 0.2);
	if (own_mix.weight > 0)
		add_part(&all, own_mix.sum / own_mix.weight, 0.45);
	if (own_mood.weight > 0) {
		s.mood = own_mood.sum / own_mood.weight;
		add_part(&all, s.mood, 0.2);
	}
	if (r->year && year) {
		s.era = fmax(1 - fabs((double)r->year - year) / 10, 0);
		add_part(&all, s.era, 0.15);
	}
	s.rank = all.sum / all.weight + (t->matched ? 1 : 0);
	return s;
}

static void free_names(struct related_names *n)
{
	buf_free(&n->text);
	buf_free(&n->list);
}

void related_free(struct related *r)
{
	free_names(&r->names);
	free_names(&r->other);
	buf_free(&r->memory);
	buf_free(&r->scratch);
}

bool related_sound(const uint8_t *levels, size_t columns, double sound[4])
{
	double total[4] = { 0 };
	double squares = 0;
	double sum;

	if (!columns)
		return false;
	for (size_t i = 0; i < columns; i++) {
		for (size_t k = 0; k < 4; k++)
			total[k] += levels[i * 8 + 4 + k];
		squares += square(levels[i * 8 + 4]);
	}
	for (size_t k = 0; k < 4; k++)
		total[k] /= (double)columns;
	sum = total[1] + total[2] + total[3];
	if (total[0] <= 0.5 || sum <= 0.5)
		return false;
	for (size_t k = 0; k < 3; k++)
		sound[k] = total[k + 1] / sum;
	sound[3] = fmin(sqrt(fmax(squares / (double)columns - square(total[0]), 0)) / total[0], 1);
	return true;
}
