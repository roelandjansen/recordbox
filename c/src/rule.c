#define _GNU_SOURCE

#include "rule.h"

#include <math.h>
#include <string.h>

#include "fold.h"
#include "json.h"
#include "key_name.h"

// In the order of stored_fields
enum {
	TITLE,
	ARTIST,
	ALBUM,
	ALBUM_ARTIST,
	GENRE,
	LABEL,
	REMIXER,
	ORIGINAL_ARTIST,
	COMPOSER,
	COMMENTS,
	MIX_NAME,
	GROUPING,
	FILE_NAME,
	KEY,
	BPM,
	RATING,
	COLOR,
	YEAR,
	TIME,
	BITRATE,
	SAMPLE_RATE,
	PLAY_COUNT,
	DATE_ADDED,
	RELEASE_DATE,
	MY_TAG,
	FILE_TYPE,
};

// In the order of stored_tests
enum {
	IS,
	IS_NOT,
	CONTAINS,
	NOT_CONTAINS,
	STARTS_WITH,
	ENDS_WITH,
	GREATER,
	LESS,
	IN_RANGE,
	IN_LAST,
	NOT_IN_LAST,
};

struct condition {
	uint8_t field;
	uint8_t test;
	bool has_day[2];
	size_t at;						// its text
	size_t len;
	double number[2];
	int64_t day[2];
	int64_t whole;					// a key, a color or a tag
};

//
// Values
//

static bool read_whole(struct text t, int64_t *out)
{
	struct json in;

	t = text_trim(t);
	while (t.len > 1 && (t.s[0] == '+' || t.s[0] == '0')) {
		t.s++;
		t.len--;
	}
	in = (struct json){ (const uint8_t *)t.s, (const uint8_t *)t.s + t.len };
	return t.len && json_whole(&in, INT64_MIN, INT64_MAX, out) && json_end(&in);
}

// 0 when it is no number. The sign between a number and its fraction can be a comma.
static double number_of(struct text t)
{
	char s[64];
	size_t len = 0;
	struct json in = { (const uint8_t *)s, NULL };
	double n;

	t = text_trim(t);
	if (t.len && t.s[0] == '+')
		t = (struct text){ t.s + 1, t.len - 1 };
	if (!t.len || t.len > sizeof(s) - 2)
		return 0;
	if (t.s[0] == '.' || t.s[0] == ',')
		s[len++] = '0';
	for (size_t i = 0; i < t.len; i++) {
		// (JSON knows no zeros before a number.)
		if (len == 1 && s[0] == '0' && t.s[i] >= '0' && t.s[i] <= '9')
			len = 0;
		s[len++] = t.s[i] == ',' ? '.' : t.s[i];
	}
	if (s[len - 1] == '.')
		len--;
	in.end = (const uint8_t *)s + len;
	return json_number(&in, &n) && json_end(&in) ? n : 0;
}

// "5:30", "1:02:03" or seconds
static double time_of(struct text t)
{
	double s = 0;

	for (size_t i = 0; i < t.len; i++) {
		if (t.s[i] != ':')
			continue;
		s = (s + number_of((struct text){ t.s, i })) * 60;
		t = (struct text){ t.s + i + 1, t.len - i - 1 };
		i = (size_t)-1;
	}
	return s + number_of(t);
}

static size_t digits(struct text t, size_t at, size_t max, int64_t *n)
{
	const size_t from = at;

	*n = 0;
	while (at < t.len && at - from < max && t.s[at] >= '0' && t.s[at] <= '9')
		*n = *n * 10 + (t.s[at++] - '0');
	return at - from;
}

bool rule_day(struct text t, int64_t *day)
{
	static const int before[] = { 0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334 };
	static const int lengths[] = { 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31 };
	int64_t y;
	int64_t m;
	int64_t d;
	size_t at;
	size_t n;
	bool leap;

	t = text_trim(t);
	at = digits(t, 0, 4, &y);
	if (at != 4 || at == t.len || t.s[at] != '-')
		return false;
	n = digits(t, ++at, 2, &m);
	at += n;
	if (!n || at == t.len || t.s[at] != '-' || m < 1 || m > 12)
		return false;
	n = digits(t, ++at, 2, &d);
	leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
	if (!n || d < 1 || d > lengths[m - 1] + (leap && m == 2))
		return false;
	// (Written so that the year 0, with y = -1, is right too.)
	y--;
	*day = y * 365 + (y + 4) / 4 - 1 - (y + 100) / 100 + 1 + (y + 400) / 400 - 1 + before[m - 1] + (leap && m > 2) + d;
	return true;
}

//
// A rule
//

static bool is_date(uint8_t field)
{
	return field == DATE_ADDED || field == RELEASE_DATE;
}

static bool is_number(uint8_t field)
{
	return field == BPM || field == RATING || field == YEAR || field == TIME || field == BITRATE || field == SAMPLE_RATE || field == PLAY_COUNT;
}

bool rule_start(struct rule *r, const struct stored_rule *s, int64_t today)
{
	r->all = s->all;
	for (size_t i = 0; i < s->count; i++) {
		const struct stored_condition *const from = &s->conditions[i];
		struct condition c = { .field = from->field, .test = from->test, .at = r->texts.len };

		if (is_date(c.field) && (c.test == IN_LAST || c.test == NOT_IN_LAST)) {
			// The days from `day[0]` to today
			int64_t n = 0;

			if (!read_whole(from->value, &n) || n < -1000000 || n > 1000000)
				n = n > 0 ? 1000000 : 0;
			c.day[0] = today - (from->months ? n * 30 : n);
			c.day[1] = today;
		} else if (is_date(c.field)) {
			c.has_day[0] = rule_day(from->value, &c.day[0]);
			c.has_day[1] = rule_day(from->value2, &c.day[1]);
		} else if (is_number(c.field)) {
			c.number[0] = c.field == TIME ? time_of(from->value) : number_of(from->value);
			c.number[1] = c.field == TIME ? time_of(from->value2) : number_of(from->value2);
		} else if (c.field == KEY) {
			c.whole = key_from_name(from->value);
		} else if (c.field == COLOR || c.field == MY_TAG) {
			if (!read_whole(from->value, &c.whole) || (c.field == COLOR && (c.whole < 0 || c.whole > 255)))
				c.whole = c.field == COLOR ? 0 : -1;
		} else {
			fold_text(&r->texts, text_trim(from->value));
		}
		c.len = r->texts.len - c.at;
		buf_add(&r->conditions, &c, sizeof(c));
	}
	return !r->conditions.failed && !r->texts.failed;
}

void rule_free(struct rule *r)
{
	buf_free(&r->conditions);
	buf_free(&r->texts);
	buf_free(&r->scratch);
	*r = (struct rule){ 0 };
}

//
// Tracks
//

static struct text text_of(const struct rule_track *t, uint8_t field)
{
	switch (field) {
	case TITLE:
		if (text_blank(t->title)) {
			const struct text name = text_file_name(t->path);
			const struct text extension = text_extension(name);

			return (struct text){ name.s, extension.s ? name.len - extension.len - 1 : name.len };
		}
		return t->title;
	case ARTIST:
		return t->artist;
	case ALBUM:
		return t->album;
	case ALBUM_ARTIST:
		return t->album_artist;
	case GENRE:
		return t->genre;
	case LABEL:
		return t->label;
	case REMIXER:
		return t->remixer;
	case ORIGINAL_ARTIST:
		return t->original_artist;
	case COMPOSER:
		return t->composer;
	case COMMENTS:
		return t->comments;
	case MIX_NAME:
		return t->mix_name;
	case GROUPING:
		return t->grouping;
	case FILE_NAME:
		return text_file_name(t->path);
	case FILE_TYPE:
		return t->file_type;
	default:
		return (struct text){ 0 };
	}
}

static bool text_passes(struct rule *r, const struct condition *c, struct text value)
{
	const struct text wanted = { c->len ? (const char *)r->texts.data + c->at : "", c->len };
	struct text t;
	bool has;

	r->scratch.len = 0;
	fold_text(&r->scratch, value);
	t = (struct text){ r->scratch.len ? (const char *)r->scratch.data : "", r->scratch.len };
	switch (c->test) {
	case IS:
		return text_equal(t, wanted);
	case IS_NOT:
		return !text_equal(t, wanted);
	case CONTAINS:
	case NOT_CONTAINS:
		has = memmem(t.s, t.len, wanted.s, wanted.len) != NULL;
		return has == (c->test == CONTAINS);
	case STARTS_WITH:
		return text_starts_with(t, wanted);
	case ENDS_WITH:
		return text_ends_with(t, wanted);
	default:
		return false;
	}
}

static double number_in(const struct rule_track *t, uint8_t field)
{
	return field == BPM ? t->bpm : field == RATING ? t->rating : field == YEAR ? t->year : field == TIME ? t->duration
		: field == BITRATE ? t->bitrate : field == SAMPLE_RATE ? t->sample_rate : t->play_count;
}

static bool number_passes(const struct condition *c, double v)
{
	const double near = c->field == BPM ? 0.005 : 0.5;
	const double a = c->number[0];
	const double b = c->number[1];

	switch (c->test) {
	case IS:
		return fabs(v - a) < near;
	case IS_NOT:
		return !(fabs(v - a) < near);
	case GREATER:
		return v > a;
	case LESS:
		return v < a;
	case IN_RANGE:
		return v >= fmin(a, b) && v <= fmax(a, b);
	default:
		return false;
	}
}

static bool date_passes(const struct condition *c, struct text date)
{
	const int64_t a = c->day[0];
	const int64_t b = c->day[1];
	int64_t v;

	if (!rule_day(date, &v))
		return c->test == IS_NOT || c->test == NOT_IN_LAST;
	switch (c->test) {
	case IS:
		return c->has_day[0] && v == a;
	case IS_NOT:
		return !c->has_day[0] || v != a;
	case GREATER:
		return c->has_day[0] && v > a;
	case LESS:
		return c->has_day[0] && v < a;
	case IN_RANGE:
		return c->has_day[0] && c->has_day[1] && ((v >= a && v <= b) || (v >= b && v <= a));
	case IN_LAST:
		return v >= a && v <= b;
	case NOT_IN_LAST:
		return v < a || v > b;
	default:
		return false;
	}
}

static bool tag_passes(const struct condition *c, const struct rule_track *t)
{
	bool has = false;

	for (size_t i = 0; i < t->tag_count; i++)
		has = has || t->tags[i] == c->whole;
	return c->test == CONTAINS ? has : c->test == NOT_CONTAINS && !has;
}

static bool passes(struct rule *r, const struct condition *c, const struct rule_track *t)
{
	if (is_number(c->field))
		return number_passes(c, number_in(t, c->field));
	if (is_date(c->field))
		return date_passes(c, c->field == DATE_ADDED ? t->date_added : t->release_date);
	switch (c->field) {
	case KEY:
		return c->test == IS ? t->key == c->whole && c->whole >= 0 : c->test == IS_NOT && t->key != c->whole;
	case COLOR:
		return c->test == IS ? t->color == c->whole : c->test == IS_NOT && t->color != c->whole;
	case MY_TAG:
		return tag_passes(c, t);
	default:
		return text_passes(r, c, text_of(t, c->field));
	}
}

bool rule_has(struct rule *r, const struct rule_track *t)
{
	const struct condition *const c = (const struct condition *)(const void *)r->conditions.data;
	const size_t count = r->conditions.len / sizeof(*c);

	// One that is not as the others have to be settles it.
	for (size_t i = 0; i < count; i++) {
		if (passes(r, &c[i], t) != r->all)
			return !r->all;
	}
	return count && r->all;
}
