#include "stored.h"

#include <math.h>
#include <string.h>

#include "json.h"

static void add(struct buf *out, const char *s)
{
	buf_add(out, s, strlen(s));
}

//
// Beat grids: writing
//

// A time in microseconds, when it is exactly that.
static bool micros(double time, int64_t *us)
{
	const double n = round(time * 1e6);

	if (!(n >= 0 && n <= (double)UINT32_MAX * 1000 + 999))
		return false;
	*us = (int64_t)n;
	return n / 1e6 == time;
}

// How long a beat takes, in microseconds.
static bool length_of(const struct stored_beat *b, int64_t *us)
{
	if (b->beat < 1 || b->beat > 4 || !(b->bpm >= 1 && b->bpm <= 655.35))
		return false;
	*us = (int64_t)round(60e6 / b->bpm);
	return true;
}

static bool same(const struct stored_beat *a, const struct stored_beat *b)
{
	return a->time == b->time && a->bpm == b->bpm && a->beat == b->beat;
}

uint64_t stored_parts_key(const struct stored_beat *parts, size_t count)
{
	uint64_t key = 0xcbf29ce484222325;

	for (size_t i = 0; i < count; i++) {
		uint64_t v[3] = { 0, 0, parts[i].beat };

		memcpy(&v[0], &parts[i].time, 8);
		memcpy(&v[1], &parts[i].bpm, 8);
		for (size_t j = 0; j < 3; j++)
			key = (key ^ v[j]) * 0x100000001b3;
	}
	return key ? key : 1;
}

// Writes how much longer each beat is than the tempo says. False when the list is not of one tempo.
static bool write_differences(struct buf *out, const struct stored_grid *g)
{
	int64_t length;
	int64_t last;

	if (g->part_count != 1 || g->beat_count == 0 || g->beats_for != stored_parts_key(g->parts, 1) || !same(&g->beats[0], &g->parts[0])
			|| !length_of(&g->parts[0], &length) || !micros(g->parts[0].time, &last))
		return false;
	for (size_t i = 1; i < g->beat_count; i++) {
		const struct stored_beat *b = &g->beats[i];
		int64_t time;

		if (!micros(b->time, &time) || time <= last || b->bpm != g->parts[0].bpm || b->beat != g->beats[i - 1].beat % 4 + 1
				|| time - last - length > INT32_MAX)
			return false;
		if (i > 1)
			add(out, ",");
		json_write_whole(out, time - last - length);
		last = time;
	}
	return true;
}

static void write_bar_start(struct buf *out, const struct stored_grid *g)
{
	if (g->bar_start < 0)
		return;
	add(out, ",\"bar_origin\":");
	json_write_whole(out, g->bar_start);
}

static void write_key(struct buf *out, uint64_t key)
{
	if (key > INT64_MAX) {
		json_write_whole(out, (int64_t)(key / 10));
		key %= 10;
	}
	json_write_whole(out, (int64_t)key);
}

void stored_write_grid(struct buf *out, const struct stored_grid *g, bool plain)
{
	struct buf differences = { 0 };

	add(out, "{\"anchors\":[");
	for (size_t i = 0; i < g->part_count; i++) {
		add(out, i ? ",{\"time\":" : "{\"time\":");
		json_write_number(out, g->parts[i].time);
		add(out, ",\"bpm\":");
		json_write_number(out, g->parts[i].bpm);
		add(out, ",\"beat\":");
		json_write_whole(out, g->parts[i].beat);
		add(out, "}");
	}
	add(out, "]");
	if (!plain && write_differences(&differences, g)) {
		write_bar_start(out, g);
		add(out, ",\"interval_delta_us\":[");
		buf_add(out, differences.data, differences.len);
		add(out, "]}");
		out->failed = out->failed || differences.failed;
		buf_free(&differences);
		return;
	}
	buf_free(&differences);
	for (size_t i = 0; i < g->beat_count; i++) {
		add(out, i ? ",[" : ",\"listed\":[[");
		json_write_number(out, g->beats[i].time);
		add(out, ",");
		json_write_number(out, g->beats[i].bpm);
		add(out, ",");
		json_write_whole(out, g->beats[i].beat);
		add(out, "]");
	}
	if (g->beat_count)
		add(out, "]");
	if (g->beats_for) {
		add(out, ",\"listed_for\":");
		write_key(out, g->beats_for);
	}
	write_bar_start(out, g);
	add(out, "}");
}

//
// Beat grids: reading
//

struct grid_reader {
	struct buf parts;				// struct stored_beat
	struct buf beats;				// struct stored_beat
	struct buf differences;			// int64_t
	uint64_t beats_for;
	int64_t bar_start;
	bool has_parts;
	bool by_differences;
};

struct part_reader {
	struct stored_beat beat;
	bool time;
	bool bpm;
	bool number;
};

static bool read_beat_number(struct json *in, uint8_t *out)
{
	int64_t n;

	if (!json_whole(in, 0, UINT8_MAX, &n))
		return false;
	*out = (uint8_t)n;
	return true;
}

static bool part_field(void *context, struct text name, struct json *in)
{
	struct part_reader *p = context;

	if (text_equal(name, TEXT("time")))
		return p->time = json_number(in, &p->beat.time);
	if (text_equal(name, TEXT("bpm")))
		return p->bpm = json_number(in, &p->beat.bpm);
	if (text_equal(name, TEXT("beat")))
		return p->number = read_beat_number(in, &p->beat.beat);
	return json_skip(in);
}

static bool read_part(void *context, struct json *in)
{
	struct part_reader p = { 0 };

	if (!json_object(in, part_field, &p) || !p.time || !p.bpm || !p.number)
		return false;
	buf_add(context, &p.beat, sizeof(p.beat));
	return true;
}

static bool read_beat(void *context, struct json *in)
{
	struct stored_beat b = { 0 };

	if (!json_take(in, '[') || !json_number(in, &b.time) || !json_take(in, ',') || !json_number(in, &b.bpm) || !json_take(in, ',')
			|| !read_beat_number(in, &b.beat) || !json_take(in, ']'))
		return false;
	buf_add(context, &b, sizeof(b));
	return true;
}

static bool read_difference(void *context, struct json *in)
{
	int64_t n;

	if (!json_whole(in, INT32_MIN, INT32_MAX, &n))
		return false;
	buf_add(context, &n, sizeof(n));
	return true;
}

// A whole number of up to 64 bits.
static bool read_key(struct json *in, uint64_t *key)
{
	uint64_t n = 0;
	const uint8_t *p = in->at;

	while (p < in->end && *p >= '0' && *p <= '9') {
		const uint64_t digit = (uint64_t)(*p++ - '0');

		if (n > (UINT64_MAX - digit) / 10)
			return false;
		n = n * 10 + digit;
	}
	*key = n;
	return p > in->at && json_skip(in) && in->at == p;
}

static bool grid_field(void *context, struct text name, struct json *in)
{
	struct grid_reader *r = context;

	if (text_equal(name, TEXT("anchors"))) {
		r->parts.len = 0;
		return r->has_parts = json_list(in, read_part, &r->parts);
	}
	if (text_equal(name, TEXT("listed"))) {
		r->beats.len = 0;
		return json_list(in, read_beat, &r->beats);
	}
	if (text_equal(name, TEXT("listed_for")))
		return read_key(in, &r->beats_for);
	if (text_equal(name, TEXT("bar_origin"))) {
		r->bar_start = -1;
		return json_null(in) || json_whole(in, 0, INT64_MAX, &r->bar_start);
	}
	if (text_equal(name, TEXT("interval_delta_us"))) {
		r->differences.len = 0;
		r->by_differences = true;
		return json_list(in, read_difference, &r->differences);
	}
	return json_skip(in);
}

// Makes the list again that write_differences() had.
static bool make_beats(struct grid_reader *r)
{
	const size_t count = r->differences.len / sizeof(int64_t);
	struct stored_beat b;
	int64_t length;
	int64_t time;

	if (r->parts.len != sizeof(b))
		return false;
	memcpy(&b, r->parts.data, sizeof(b));
	if (!length_of(&b, &length) || !micros(b.time, &time))
		return false;
	r->beats.len = 0;
	r->beats_for = stored_parts_key(&b, 1);
	buf_add(&r->beats, &b, sizeof(b));
	for (size_t i = 0; i < count; i++) {
		int64_t more;

		memcpy(&more, r->differences.data + i * sizeof(more), sizeof(more));
		if (length + more <= 0)
			return false;
		time += length + more;
		b.time = (double)time / 1e6;
		b.beat = b.beat % 4 + 1;
		buf_add(&r->beats, &b, sizeof(b));
	}
	if (r->bar_start > (int64_t)count)
		r->bar_start = -1;
	return true;
}

bool stored_read_grid(struct text json, struct stored_grid *g)
{
	struct json in = { (const uint8_t *)json.s, (const uint8_t *)json.s + json.len };
	struct grid_reader r = { .bar_start = -1 };
	bool ok = json.len && json_object(&in, grid_field, &r) && json_end(&in) && r.has_parts && (!r.by_differences || make_beats(&r));

	if (ok) {
		const size_t parts = r.parts.len;

		// Both lists in one piece of memory.
		buf_add(&r.parts, r.beats.data, r.beats.len);
		ok = !r.parts.failed && !r.beats.failed && !r.differences.failed;
		if (ok) {
			g->memory = r.parts;
			r.parts = (struct buf){ 0 };
			g->parts = (const struct stored_beat *)(const void *)g->memory.data;
			g->part_count = parts / sizeof(struct stored_beat);
			g->beats = g->parts ? g->parts + g->part_count : NULL;
			g->beat_count = r.beats.len / sizeof(struct stored_beat);
			g->beats_for = r.beats_for;
			g->bar_start = r.bar_start;
		}
	}
	buf_free(&r.parts);
	buf_free(&r.beats);
	buf_free(&r.differences);
	return ok;
}

void stored_free_grid(struct stored_grid *g)
{
	buf_free(&g->memory);
	*g = (struct stored_grid){ 0 };
}

//
// Rules
//

const char *const stored_fields[STORED_FIELDS] = {
	"Title", "Artist", "Album", "AlbumArtist", "Genre", "Label", "Remixer", "OriginalArtist", "Composer", "Comments", "MixName", "Grouping",
	"FileName", "Key", "Bpm", "Rating", "Color", "Year", "Time", "Bitrate", "SampleRate", "PlayCount", "DateAdded", "ReleaseDate", "MyTag", "FileType",
};

const char *const stored_tests[STORED_TESTS] = {
	"Is", "IsNot", "Contains", "NotContains", "StartsWith", "EndsWith", "Greater", "Less", "InRange", "InLast", "NotInLast",
};

void stored_write_rule(struct buf *out, const struct stored_rule *r)
{
	add(out, "{\"match_all\":");
	json_write_bool(out, r->all);
	add(out, ",\"conditions\":[");
	for (size_t i = 0; i < r->count; i++) {
		const struct stored_condition *c = &r->conditions[i];

		add(out, i ? ",{\"field\":\"" : "{\"field\":\"");
		add(out, stored_fields[c->field]);
		add(out, "\",\"op\":\"");
		add(out, stored_tests[c->test]);
		add(out, "\",\"value\":");
		json_write_text(out, c->value);
		add(out, ",\"value2\":");
		json_write_text(out, c->value2);
		add(out, ",\"months\":");
		json_write_bool(out, c->months);
		add(out, "}");
	}
	add(out, "],\"auto_update\":");
	json_write_bool(out, r->auto_update);
	add(out, "}");
}

struct condition_reader {
	struct stored_condition c;
	struct buf *texts;
	bool field;
	bool test;
	bool value;
	bool value2;
};

// Behind the other texts, for which there is room.
static bool read_text(struct json *in, struct buf *texts, struct text *out)
{
	const size_t from = texts->len;

	if (!json_text(in, texts) || texts->failed)
		return false;
	*out = (struct text){ (const char *)texts->data + from, texts->len - from };
	return true;
}

static bool read_name(struct json *in, struct buf *texts, const char *const *names, size_t count, uint8_t *out)
{
	struct text t;

	if (!read_text(in, texts, &t))
		return false;
	for (size_t i = 0; i < count; i++) {
		if (strlen(names[i]) == t.len && memcmp(names[i], t.s, t.len) == 0) {
			*out = (uint8_t)i;
			return true;
		}
	}
	return false;
}

static bool condition_field(void *context, struct text name, struct json *in)
{
	struct condition_reader *r = context;

	if (text_equal(name, TEXT("field")))
		return r->field = read_name(in, r->texts, stored_fields, STORED_FIELDS, &r->c.field);
	if (text_equal(name, TEXT("op")))
		return r->test = read_name(in, r->texts, stored_tests, STORED_TESTS, &r->c.test);
	if (text_equal(name, TEXT("value")))
		return r->value = read_text(in, r->texts, &r->c.value);
	if (text_equal(name, TEXT("value2")))
		return r->value2 = read_text(in, r->texts, &r->c.value2);
	if (text_equal(name, TEXT("months")))
		return json_bool(in, &r->c.months);
	return json_skip(in);
}

struct rule_reader {
	struct stored_rule *rule;
	bool all;
	bool conditions;
};

static bool read_condition(void *context, struct json *in)
{
	struct stored_rule *rule = context;
	struct condition_reader r = { .texts = &rule->texts };

	if (!json_object(in, condition_field, &r) || !r.field || !r.test || !r.value || !r.value2)
		return false;
	buf_add(&rule->memory, &r.c, sizeof(r.c));
	return true;
}

static bool rule_field(void *context, struct text name, struct json *in)
{
	struct rule_reader *r = context;

	if (text_equal(name, TEXT("match_all")))
		return r->all = json_bool(in, &r->rule->all);
	if (text_equal(name, TEXT("conditions"))) {
		r->rule->memory.len = 0;
		return r->conditions = json_list(in, read_condition, r->rule);
	}
	if (text_equal(name, TEXT("auto_update")))
		return json_bool(in, &r->rule->auto_update);
	return json_skip(in);
}

bool stored_read_rule(struct text json, struct stored_rule *rule)
{
	struct json in = { (const uint8_t *)json.s, (const uint8_t *)json.s + json.len };
	struct rule_reader r = { .rule = rule };

	rule->auto_update = true;
	// The texts are never longer than the JSON: so they stay where they are.
	if (!json.len || !buf_reserve(&rule->texts, json.len) || !json_object(&in, rule_field, &r) || !json_end(&in) || !r.all || !r.conditions || rule->memory.failed)
		return false;
	rule->conditions = (const struct stored_condition *)(const void *)rule->memory.data;
	rule->count = rule->memory.len / sizeof(struct stored_condition);
	return true;
}

void stored_free_rule(struct stored_rule *r)
{
	buf_free(&r->memory);
	buf_free(&r->texts);
	*r = (struct stored_rule){ 0 };
}
