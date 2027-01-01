#include "rekordbox_rule.h"

#include <inttypes.h>
#include <stdio.h>
#include <string.h>

#include "json.h"
#include "xml.h"

// The tests in the order of their numbers in rekordbox, from 1
enum {
	IS = 1,
	IS_NOT,
	GREATER,
	LESS,
	IN_RANGE,
	IN_LAST,
	NOT_IN_LAST,
	CONTAINS,
	NOT_CONTAINS,
	STARTS_WITH,
	ENDS_WITH,
};

#define BIT(test) (1u << (test))
#define SAME (BIT(IS) | BIT(IS_NOT))
#define NUMBERS (SAME | BIT(GREATER) | BIT(LESS) | BIT(IN_RANGE))
#define DATES (NUMBERS | BIT(IN_LAST) | BIT(NOT_IN_LAST))
#define TAGS (BIT(CONTAINS) | BIT(NOT_CONTAINS))
#define TEXTS (SAME | TAGS | BIT(STARTS_WITH) | BIT(ENDS_WITH))

static const char *const tests[] = {
	NULL, "Is", "IsNot", "Greater", "Less", "InRange", "InLast", "NotInLast", "Contains", "NotContains", "StartsWith", "EndsWith",
};

static const struct property {
	const char *name;			// in rekordbox
	const char *field;			// in stored_fields
	unsigned tests;				// that it can have
} properties[] = {
	{ "artist", "Artist", TEXTS }, { "album", "Album", TEXTS }, { "albumArtist", "AlbumArtist", TEXTS }, { "originalArtist", "OriginalArtist", TEXTS },
	{ "bpm", "Bpm", NUMBERS },
	// This is the color of the track, and not its grouping.
	{ "grouping", "Color", SAME },
	{ "comments", "Comments", TEXTS }, { "producer", "Composer", TEXTS }, { "stockDate", "DateAdded", DATES }, { "counter", "PlayCount", NUMBERS },
	{ "fileName", "FileName", TEXTS }, { "genre", "Genre", TEXTS }, { "key", "Key", SAME }, { "label", "Label", TEXTS }, { "mixName", "MixName", TEXTS },
	{ "myTag", "MyTag", TAGS }, { "rating", "Rating", NUMBERS }, { "dateReleased", "ReleaseDate", DATES }, { "remixedBy", "Remixer", TEXTS },
	{ "duration", "Time", NUMBERS }, { "name", "Title", TEXTS }, { "year", "Year", NUMBERS },
};

static struct text text_of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

static struct text value_of(const struct xml *x, struct text name)
{
	for (size_t i = 0; i < x->attribute_count; i++) {
		if (text_equal(x->attributes[i].name, name))
			return x->attributes[i].value;
	}
	return (struct text){ 0 };
}

static uint8_t place_of(const char *name, const char *const *list, uint8_t count)
{
	for (uint8_t i = 0; i < count; i++) {
		if (strcmp(list[i], name) == 0)
			return i;
	}
	return 0;
}

static bool read_whole(struct text t, int64_t *out)
{
	bool minus;
	int64_t n = 0;

	t = text_trim(t);
	minus = t.len && t.s[0] == '-';
	if (t.len && (minus || t.s[0] == '+')) {
		t.s++;
		t.len--;
	}
	if (t.len == 0 || t.len > 18)
		return false;
	for (size_t i = 0; i < t.len; i++) {
		if (t.s[i] < '0' || t.s[i] > '9')
			return false;
		n = n * 10 + (t.s[i] - '0');
	}
	*out = minus ? -n : n;
	return true;
}

// "Am", "F#", "8A" or "1m"
static bool is_key(struct text t)
{
	size_t digits = 0;
	int n = 0;

	t = text_trim(t);
	while (digits < t.len && t.s[digits] >= '0' && t.s[digits] <= '9') {
		n = n < 100 ? n * 10 + (t.s[digits] - '0') : n;
		digits++;
	}
	if (digits)
		return n >= 1 && n <= 12 && t.len == digits + 1 && t.s[digits] && strchr("ABMDabmd", t.s[digits]);
	return t.len && (t.s[0] | 0x20) >= 'a' && (t.s[0] | 0x20) <= 'g';
}

// Each of these adds the value as ours has it. False when there is no such value.

static bool add_tag(struct buf *out, struct text value, const struct rb_rule_names *names)
{
	char id[24];
	int64_t n;

	if (!read_whole(value, &n))
		return false;
	// Numbers above 2^31 are written as negative ones.
	snprintf(id, sizeof(id), "%" PRId64, n < 0 ? n + (INT64_C(1) << 32) : n);
	for (size_t i = 0; i < names->tag_count; i++) {
		const struct rb_rule_tag *const t = &names->tags[i];

		if (!text_equal(t->id, text_of(id)))
			continue;
		buf_add_u8(out, 1);
		buf_add(out, t->category.s, t->category.len);
		buf_add_u8(out, 0x1f);
		buf_add(out, t->name.s, t->name.len);
		return true;
	}
	return false;
}

static bool add_key(struct buf *out, struct text value, const struct rb_rule_names *names)
{
	const struct text id = text_trim(value);

	for (size_t i = 0; i < names->key_count; i++) {
		if (text_equal(names->keys[i].id, id)) {
			value = names->keys[i].name;
			break;
		}
	}
	buf_add(out, value.s, value.len);
	return is_key(value);
}

// It can be 100 times as large, as in the table of tracks.
static void add_bpm(struct buf *out, struct text value)
{
	const struct text t = text_trim(value);
	struct json in = { (const uint8_t *)t.s, (const uint8_t *)t.s + t.len };
	double bpm;

	if (t.len && json_number(&in, &bpm) && json_end(&in) && bpm > 1000) {
		json_write_number(out, bpm / 100);
		if (out->len >= 2 && memcmp(out->data + out->len - 2, ".0", 2) == 0)
			out->len -= 2;
		return;
	}
	buf_add(out, value.s, value.len);
}

// The texts get their place when all are there: until then only their lengths are known.
static bool read_condition(const struct xml *x, const struct rb_rule_names *names, struct stored_rule *r)
{
	const struct text name = value_of(x, TEXT("PropertyName"));
	const struct text left = value_of(x, TEXT("ValueLeft"));
	const struct text right = value_of(x, TEXT("ValueRight"));
	const struct property *p = NULL;
	struct stored_condition c = { .months = text_equal(value_of(x, TEXT("ValueUnit")), TEXT("month")) };
	const size_t start = r->texts.len;
	int64_t test;
	bool known = true;

	for (size_t i = 0; i < sizeof(properties) / sizeof(properties[0]); i++) {
		if (text_equal(name, text_of(properties[i].name)))
			p = &properties[i];
	}
	if (!p || !read_whole(value_of(x, TEXT("Operator")), &test) || test < IS || test > ENDS_WITH || !(p->tests & BIT(test)))
		return false;
	c.field = place_of(p->field, stored_fields, STORED_FIELDS);
	c.test = place_of(tests[test], stored_tests, STORED_TESTS);
	if (strcmp(p->name, "myTag") == 0)
		known = add_tag(&r->texts, left, names);
	else if (strcmp(p->name, "key") == 0)
		known = add_key(&r->texts, left, names);
	else if (strcmp(p->name, "bpm") == 0)
		add_bpm(&r->texts, left);
	else
		buf_add(&r->texts, left.s, left.len);
	c.value.len = r->texts.len - start;
	if (strcmp(p->name, "bpm") == 0)
		add_bpm(&r->texts, right);
	else
		buf_add(&r->texts, right.s, right.len);
	c.value2.len = r->texts.len - start - c.value.len;
	buf_add(&r->memory, &c, sizeof(c));
	return known;
}

static bool read_rule(struct xml *x, const struct rb_rule_names *names, struct stored_rule *r)
{
	bool found = false;

	for (;;) {
		switch (xml_next(x)) {
		case XML_WRONG:
			return false;
		case XML_END:
			return found && x->depth == 0;
		case XML_CLOSE:
			break;
		default:
			xml_read_attributes(x);
			if (text_equal(x->name, TEXT("NODE"))) {
				// Ours have no conditions within conditions.
				if (found)
					return false;
				found = true;
				r->all = !text_equal(value_of(x, TEXT("LogicalOperator")), TEXT("2"));
				r->auto_update = !text_equal(value_of(x, TEXT("AutomaticUpdate")), TEXT("0"));
			} else if (text_equal(x->name, TEXT("CONDITION")) && !read_condition(x, names, r)) {
				return false;
			}
		}
	}
}

bool rb_read_rule(struct text xml, const struct rb_rule_names *names, struct stored_rule *r)
{
	struct xml x = { 0 };
	const bool done = xml_start(&x, xml) && read_rule(&x, names, r);
	struct stored_condition *c;
	const char *s;

	xml_free(&x);
	if (!done || r->memory.failed || r->texts.failed || r->memory.len == 0)
		return false;
	c = (struct stored_condition *)(void *)r->memory.data;
	s = r->texts.data ? (const char *)r->texts.data : "";
	r->conditions = c;
	r->count = r->memory.len / sizeof(*c);
	for (size_t i = 0; i < r->count; i++) {
		c[i].value.s = s;
		s += c[i].value.len;
		c[i].value2.s = s;
		s += c[i].value2.len;
	}
	return true;
}
