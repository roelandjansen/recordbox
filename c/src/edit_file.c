#include "edit_file.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "json.h"
#include "text_number.h"

// More than this is no track: a day, with a beat in each picture.
#define MS_MAX 86400000.0
#define TEMPO_MAX 3600.0
#define BEATS_MAX (MS_MAX / 60000 * TEMPO_MAX)

//
// Reading
//

enum { SECTIONS, CUES, CENSORS, PARAMETERS, BEATS, PALETTES, WORK };

struct reader {
	struct xml *x;
	struct buf *lists;
	bool wrong;
};

// An element of which the start was read
struct element {
	size_t depth;
	bool open;					// it can have something in it
};

// What is in an element and not in another one in there. Goes past what was not read of the one before it.
static bool next_child(struct reader *r, const struct element *in, struct element *out)
{
	while (in->open && !r->wrong) {
		switch (xml_next(r->x)) {
		case XML_OPEN:
			if (r->x->depth != in->depth + 1)
				continue;
			*out = (struct element){ r->x->depth, true };
			xml_read_attributes(r->x);
			return true;
		case XML_EMPTY:
			if (r->x->depth != in->depth)
				continue;
			*out = (struct element){ in->depth + 1, false };
			xml_read_attributes(r->x);
			return true;
		case XML_CLOSE:
			if (r->x->depth < in->depth)
				return false;
			continue;
		case XML_END:
			r->wrong = r->x->depth > 0;
			return false;
		case XML_WRONG:
			break;
		}
		r->wrong = true;
	}
	return false;
}

static bool is(const struct reader *r, struct text name)
{
	return text_equal(r->x->name, name);
}

// The same for the first one of that name only
static bool is_first(const struct reader *r, struct text name, bool *seen)
{
	const bool first = !*seen && is(r, name);

	*seen = *seen || first;
	return first;
}

static struct text value_of(const struct reader *r, struct text name)
{
	for (size_t i = 0; i < r->x->attribute_count; i++) {
		if (text_equal(r->x->attributes[i].name, name))
			return r->x->attributes[i].value;
	}
	return (struct text){ 0 };
}

static double number(const struct reader *r, struct text name, double otherwise)
{
	double n;

	return text_read_number(value_of(r, name), &n) ? n : otherwise;
}

static int64_t whole(const struct reader *r, struct text name, int64_t otherwise)
{
	double n;

	if (!text_read_number(value_of(r, name), &n))
		return otherwise;
	return n >= 9.2e18 ? INT64_MAX : n <= -9.2e18 ? INT64_MIN : (int64_t)n;
}

static struct text text_in(struct reader *r, struct element e)
{
	struct text t = { 0 };

	if (e.open && !xml_read_text(r->x, &t))
		r->wrong = true;
	return text_trim(t);
}

// Reads the items of "<data>" in an element, and gives the part of the list that they are.
static struct edit_part read_list(struct reader *r, struct element in, int list, size_t size, void (*read)(struct reader *r, struct element e))
{
	struct edit_part part = { .first = r->lists[list].len / size };
	struct element data;
	struct element e;
	bool seen = false;

	while (next_child(r, &in, &data)) {
		if (!is_first(r, TEXT("data"), &seen))
			continue;
		while (next_child(r, &data, &e))
			read(r, e);
	}
	part.count = r->lists[list].len / size - part.first;
	return part;
}

static void check_place(struct reader *r, double start, double end)
{
	if (!(start >= -BEATS_MAX && end <= BEATS_MAX))
		r->wrong = true;
}

static void read_section(struct reader *r, struct element e)
{
	struct edit_section s = { .start = number(r, TEXT("start"), EDIT_NO_LOOP) };

	(void)e;
	s.end = fmax(number(r, TEXT("end"), EDIT_NO_LOOP), s.start);
	check_place(r, s.start, s.end);
	buf_add(&r->lists[SECTIONS], &s, sizeof(s));
}

static struct edit_section *last_section(struct reader *r)
{
	struct buf *const b = &r->lists[SECTIONS];

	return b->failed ? NULL : (struct edit_section *)(void *)(b->data + b->len) - 1;
}

static void read_position(struct reader *r, struct element e)
{
	struct edit_section *s;

	read_section(r, e);
	s = last_section(r);
	if (!s)
		return;
	s->value = number(r, TEXT("songstart"), EDIT_NO_LOOP);
	s->value_end = fmax(number(r, TEXT("songend"), EDIT_NO_LOOP), s->value);
	check_place(r, s->value, s->value_end);
}

static void read_volume(struct reader *r, struct element e)
{
	struct edit_section *s;

	read_section(r, e);
	s = last_section(r);
	if (s)
		s->value = number(r, TEXT("vol"), 1) < 1 ? 0 : 1;
}

static void read_tempo(struct reader *r, struct element e)
{
	struct edit_section *s;

	read_section(r, e);
	s = last_section(r);
	if (s)
		s->value = number(r, TEXT("bpm"), -1);
}

static void read_cue(struct reader *r, struct element e)
{
	struct edit_cue c = { .id = (int32_t)whole(r, TEXT("cueid"), 0), .start = number(r, TEXT("in"), EDIT_NO_LOOP), .end = EDIT_NO_LOOP };
	struct element more;
	bool seen = false;

	if (!is(r, TEXT("element")))
		return;
	// (rekordbox takes the end only when "loop" is set.)
	if (whole(r, TEXT("loop"), 0))
		c.end = number(r, TEXT("out"), EDIT_NO_LOOP);
	while (next_child(r, &e, &more)) {
		struct element in;
		bool comment = false;

		if (!is_first(r, TEXT("appended"), &seen))
			continue;
		c.library_id = whole(r, TEXT("cueid"), 0);
		c.status = (int32_t)whole(r, TEXT("status"), 0);
		c.color = (uint8_t)whole(r, TEXT("color"), 0);
		c.color_table = (uint8_t)whole(r, TEXT("colortable"), 0);
		c.loop_numerator = (int32_t)whole(r, TEXT("looplennumer"), 0);
		c.loop_denominator = (int32_t)whole(r, TEXT("looplendenom"), 0);
		while (next_child(r, &more, &in)) {
			if (is_first(r, TEXT("comment"), &comment))
				c.comment = text_in(r, in);
		}
	}
	buf_add(&r->lists[CUES], &c, sizeof(c));
}

struct parameter {
	int64_t place;
	int32_t value;
};

static int compare_parameters(const void *a, const void *b)
{
	const struct parameter *const x = a;
	const struct parameter *const y = b;

	return x->place != y->place ? (x->place < y->place ? -1 : 1) : (x->value > y->value) - (x->value < y->value);
}

// <effectparams 0="1" 1="20"/>, in any order
static struct edit_part read_parameters(struct reader *r)
{
	struct buf *const work = &r->lists[WORK];
	struct edit_part part = { .first = r->lists[PARAMETERS].len / sizeof(int32_t) };

	work->len = 0;
	for (size_t i = 0; i < r->x->attribute_count; i++) {
		struct parameter p = { 0 };
		int64_t v;

		if (!text_whole(r->x->attributes[i].name, &p.place) || p.place < 0 || !text_whole(r->x->attributes[i].value, &v) || v < INT32_MIN || v > INT32_MAX)
			continue;
		p.value = (int32_t)v;
		buf_add(work, &p, sizeof(p));
	}
	if (work->failed || !work->len)
		return part;
	part.count = work->len / sizeof(struct parameter);
	qsort(work->data, part.count, sizeof(struct parameter), compare_parameters);
	for (size_t i = 0; i < part.count; i++)
		buf_add(&r->lists[PARAMETERS], &((const struct parameter *)(const void *)work->data)[i].value, sizeof(int32_t));
	return part;
}

static void read_censor(struct reader *r, struct element e)
{
	struct edit_censor c = { .start = number(r, TEXT("in"), EDIT_NO_LOOP), .end = number(r, TEXT("out"), EDIT_NO_LOOP) };
	struct element more;
	bool seen = false;

	if (!is(r, TEXT("element")))
		return;
	while (next_child(r, &e, &more)) {
		struct element in;
		bool parameters = false;

		if (!is_first(r, TEXT("appended"), &seen))
			continue;
		c.id = (int32_t)whole(r, TEXT("acid"), 0);
		c.effect = (uint8_t)whole(r, TEXT("effect"), 0);
		c.on = whole(r, TEXT("on"), 0) != 0;
		while (next_child(r, &more, &in)) {
			if (is_first(r, TEXT("effectparams"), &parameters))
				c.parameters = read_parameters(r);
		}
	}
	buf_add(&r->lists[CENSORS], &c, sizeof(c));
}

static void read_beat(struct reader *r, struct element e)
{
	const struct edit_beat b = { .tempo = number(r, TEXT("bpm"), -1), .ms = number(r, TEXT("position"), EDIT_NO_LOOP) };

	(void)e;
	if (!is(r, TEXT("beat")))
		return;
	if (!(fabs(b.ms) <= MS_MAX))
		r->wrong = true;
	buf_add(&r->lists[BEATS], &b, sizeof(b));
}

static void read_score(struct reader *r, struct element in, struct edit_score *s)
{
	struct element e;
	bool seen[4] = { false };

	while (next_child(r, &in, &e)) {
		if (is_first(r, TEXT("position"), &seen[0])) {
			s->position = read_list(r, e, SECTIONS, sizeof(struct edit_section), read_position);
		} else if (is_first(r, TEXT("volume"), &seen[1])) {
			s->volume = read_list(r, e, SECTIONS, sizeof(struct edit_section), read_volume);
		} else if (is_first(r, TEXT("bpm"), &seen[2])) {
			s->tempo = read_list(r, e, SECTIONS, sizeof(struct edit_section), read_tempo);
		} else if (is_first(r, TEXT("prepared"), &seen[3])) {
			struct element list;
			bool had[3] = { false };

			while (next_child(r, &e, &list)) {
				if (is_first(r, TEXT("hotcue"), &had[0]))
					s->hot_cues = read_list(r, list, CUES, sizeof(struct edit_cue), read_cue);
				else if (is_first(r, TEXT("memorycue"), &had[1]))
					s->memory_cues = read_list(r, list, CUES, sizeof(struct edit_cue), read_cue);
				else if (is_first(r, TEXT("activecensor"), &had[2]))
					s->censors = read_list(r, list, CENSORS, sizeof(struct edit_censor), read_censor);
			}
		}
	}
	if (!s->tempo.count)
		r->wrong = true;
}

static void read_song(struct reader *r, struct element in, struct edit_file *f)
{
	struct element e;
	bool seen[4] = { false };

	f->track = whole(r, TEXT("id"), 0);
	f->uuid = value_of(r, TEXT("uuid"));
	while (next_child(r, &in, &e)) {
		if (is_first(r, TEXT("title"), &seen[0]))
			f->title = text_in(r, e);
		else if (is_first(r, TEXT("artist"), &seen[1]))
			f->artist = text_in(r, e);
		else if (is_first(r, TEXT("album"), &seen[2]))
			f->album = text_in(r, e);
		else if (is_first(r, TEXT("filepath"), &seen[3]))
			f->path = text_in(r, e);
	}
}

static void read_track(struct reader *r, struct element in, struct edit_file *f)
{
	struct element e;
	bool seen[3] = { false };

	while (next_child(r, &in, &e)) {
		if (is_first(r, TEXT("song"), &seen[0])) {
			read_song(r, e, f);
		} else if (is_first(r, TEXT("edit"), &seen[1])) {
			read_score(r, e, &f->score);
		} else if (is_first(r, TEXT("songgrid"), &seen[2])) {
			struct element beats;
			bool had = false;

			f->length_ms = number(r, TEXT("length"), 0);
			f->tempo = number(r, TEXT("bpm"), -1);
			while (next_child(r, &e, &beats)) {
				if (!is_first(r, TEXT("orggrid"), &had))
					continue;
				f->first_bar = (int32_t)whole(r, TEXT("indexoffset"), 0);
				read_list(r, beats, BEATS, sizeof(struct edit_beat), read_beat);
			}
		}
	}
	if (!seen[1] || !f->track || !r->lists[BEATS].len || !(f->tempo > 0 && f->tempo <= TEMPO_MAX) || !(f->length_ms <= MS_MAX))
		r->wrong = true;
}

struct ranked {
	int64_t order;
	size_t number;
	struct edit_palette palette;
};

static int compare_ranked(const void *a, const void *b)
{
	const struct ranked *const x = a;
	const struct ranked *const y = b;

	if (x->order != y->order)
		return x->order < y->order ? -1 : 1;
	return x->number < y->number ? -1 : x->number > y->number;
}

static void read_palettes(struct reader *r, struct element in, struct buf *ranked)
{
	struct element e;

	while (next_child(r, &in, &e)) {
		struct ranked one = { .order = whole(r, TEXT("order"), -1), .number = ranked->len };
		const int64_t id = whole(r, TEXT("paletteid"), 0);
		struct element part;
		bool seen[3] = { false };

		if (!is(r, TEXT("palette")))
			continue;
		one.palette.id = id < 0 ? 0 : (uint32_t)id;
		while (next_child(r, &e, &part)) {
			if (is_first(r, TEXT("name"), &seen[0]))
				one.palette.name = text_in(r, part);
			else if (is_first(r, TEXT("edit"), &seen[1]))
				read_score(r, part, &one.palette.score);
			else if (is_first(r, TEXT("mastergrid"), &seen[2]))
				one.palette.score.bar_offset = (int32_t)whole(r, TEXT("indexoffset"), 0);
		}
		// (rekordbox does not take a file with one that has no order.)
		if (one.order < 0 || !seen[1])
			r->wrong = true;
		buf_add(ranked, &one, sizeof(one));
	}
}

static void read_project(struct reader *r, struct element in, struct edit_file *f, struct buf *ranked)
{
	struct element e;
	struct element part;
	bool seen[5] = { false };
	bool version = false;
	bool track = false;

	while (next_child(r, &in, &e)) {
		if (is_first(r, TEXT("info"), &seen[0])) {
			while (next_child(r, &e, &part)) {
				if (is_first(r, TEXT("version"), &version) && !text_read_number(text_in(r, part), &f->version))
					r->wrong = true;
			}
		} else if (is_first(r, TEXT("tracks"), &seen[1])) {
			while (next_child(r, &e, &part)) {
				if (is_first(r, TEXT("track"), &track))
					read_track(r, part, f);
			}
		} else if (is_first(r, TEXT("mastergrid"), &seen[2])) {
			f->score.bar_offset = (int32_t)whole(r, TEXT("indexoffset"), 0);
		} else if (is_first(r, TEXT("palettes"), &seen[3])) {
			read_palettes(r, e, ranked);
		} else if (is_first(r, TEXT("settings"), &seen[4])) {
			f->quantize = (int32_t)whole(r, TEXT("quantizebeat"), 0);
		}
	}
	if (!version || !track)
		r->wrong = true;
}

bool edit_file_read(struct text xml, struct edit_reading *out)
{
	struct reader r = { .x = &out->xml, .lists = out->memory };
	const struct element top = { .open = true };
	struct edit_file *const f = &out->file;
	struct buf ranked = { 0 };
	struct element e;
	bool found = false;
	bool seen = false;

	if (!xml_start(&out->xml, xml))
		return false;
	while (next_child(&r, &top, &e)) {
		if (!seen && is(&r, TEXT("project"))) {
			read_project(&r, e, f, &ranked);
			found = true;
		}
		seen = true;
	}
	if (ranked.len && !ranked.failed) {
		struct ranked *const list = (struct ranked *)(void *)ranked.data;
		const size_t count = ranked.len / sizeof(*list);

		qsort(list, count, sizeof(*list), compare_ranked);
		for (size_t i = 0; i < count; i++)
			buf_add(&r.lists[PALETTES], &list[i].palette, sizeof(list[i].palette));
	}
	if (ranked.failed)
		r.wrong = true;
	buf_free(&ranked);
	for (int i = 0; i <= WORK; i++)
		r.wrong = r.wrong || r.lists[i].failed;
	f->sections = (const struct edit_section *)(const void *)r.lists[SECTIONS].data;
	f->cues = (const struct edit_cue *)(const void *)r.lists[CUES].data;
	f->censors = (const struct edit_censor *)(const void *)r.lists[CENSORS].data;
	f->parameters = (const int32_t *)(const void *)r.lists[PARAMETERS].data;
	f->beats = (const struct edit_beat *)(const void *)r.lists[BEATS].data;
	f->beat_count = r.lists[BEATS].len / sizeof(struct edit_beat);
	f->palettes = (const struct edit_palette *)(const void *)r.lists[PALETTES].data;
	f->palette_count = r.lists[PALETTES].len / sizeof(struct edit_palette);
	return found && !r.wrong;
}

void edit_file_free(struct edit_reading *r)
{
	xml_free(&r->xml);
	for (int i = 0; i <= WORK; i++)
		buf_free(&r->memory[i]);
	*r = (struct edit_reading){ 0 };
}

//
// Writing
//

static void say(struct buf *out, const char *s)
{
	buf_add(out, s, strlen(s));
}

// As few digits as give the number again, without an exponent
static void say_number(struct buf *out, double n)
{
	struct buf text = { 0 };
	size_t digits;
	size_t point = 0;
	long power;
	char *s;
	char *e;

	// (As rekordbox has it.)
	if (n <= EDIT_NO_LOOP) {
		say(out, "-1.7976931348623157e308");
		return;
	}
	json_write_number(&text, n);
	buf_add_u8(&text, 0);
	if (text.failed) {
		out->failed = true;
		return;
	}
	s = (char *)text.data;
	e = strchr(s, 'e');
	if (!e) {
		const size_t len = strlen(s);

		buf_add(out, s, len > 2 && strcmp(s + len - 2, ".0") == 0 ? len - 2 : len);
		buf_free(&text);
		return;
	}
	power = strtol(e + 1, NULL, 10);
	*e = 0;
	if (*s == '-') {
		say(out, "-");
		s++;
	}
	// "1.25" becomes "125"; there is one digit before the point.
	digits = strlen(s);
	if (digits > 1) {
		memmove(s + 1, s + 2, digits - 1);
		digits--;
	}
	if (power < 0) {
		say(out, "0.");
		for (long i = -1; i > power; i--)
			say(out, "0");
	} else {
		point = (size_t)power + 1;
	}
	for (size_t i = 0; i < digits || i < point; i++) {
		if (i && i == point)
			say(out, ".");
		buf_add_u8(out, i < digits ? (uint8_t)s[i] : '0');
	}
	buf_free(&text);
}

static void say_whole(struct buf *out, int64_t n)
{
	char s[24];

	snprintf(s, sizeof(s), "%" PRId64, n);
	say(out, s);
}

static void put_number(struct buf *out, const char *name, double n)
{
	say(out, " ");
	say(out, name);
	say(out, "=\"");
	say_number(out, n);
	say(out, "\"");
}

static void put_whole(struct buf *out, const char *name, int64_t n)
{
	say(out, " ");
	say(out, name);
	say(out, "=\"");
	say_whole(out, n);
	say(out, "\"");
}

static void put_text(struct buf *out, const char *in, const char *name, struct text t)
{
	say(out, in);
	say(out, "<");
	say(out, name);
	say(out, ">");
	xml_write_text(out, t);
	say(out, "</");
	say(out, name);
	say(out, ">\n");
}

static void write_sections(struct buf *out, const char *in, const char *name, const struct edit_file *f, struct edit_part part, const char *value, const char *value_end)
{
	say(out, in);
	say(out, "  <");
	say(out, name);
	say(out, "><data>\n");
	for (size_t i = 0; i < part.count; i++) {
		const struct edit_section *const s = &f->sections[part.first + i];

		say(out, in);
		say(out, "    <section");
		put_number(out, "start", s->start);
		put_number(out, "end", s->end);
		put_number(out, value, s->value);
		if (value_end)
			put_number(out, value_end, s->value_end);
		say(out, "/>\n");
	}
	say(out, in);
	say(out, "  </data></");
	say(out, name);
	say(out, ">\n");
}

static void write_cues(struct buf *out, const char *in, const char *name, const struct edit_file *f, struct edit_part part)
{
	say(out, in);
	say(out, "    <");
	say(out, name);
	say(out, "><data>\n");
	for (size_t i = 0; i < part.count; i++) {
		const struct edit_cue *const c = &f->cues[part.first + i];
		const bool loop = c->end > c->start;

		say(out, in);
		say(out, "      <element");
		put_whole(out, "cueid", c->id);
		put_whole(out, "loop", loop);
		put_number(out, "in", c->start);
		put_number(out, "out", loop ? c->end : EDIT_NO_LOOP);
		say(out, ">\n");
		say(out, in);
		say(out, "        <appended");
		put_whole(out, "cueid", c->library_id);
		put_whole(out, "status", c->status);
		put_whole(out, "color", c->color);
		put_whole(out, "looplennumer", c->loop_numerator);
		put_whole(out, "looplendenom", c->loop_denominator);
		put_whole(out, "colortable", c->color_table);
		say(out, ">\n");
		say(out, in);
		put_text(out, "          ", "comment", c->comment);
		say(out, in);
		say(out, "        </appended>\n");
		say(out, in);
		say(out, "      </element>\n");
	}
	say(out, in);
	say(out, "    </data></");
	say(out, name);
	say(out, ">\n");
}

static void write_censors(struct buf *out, const char *in, const struct edit_file *f, struct edit_part part)
{
	say(out, in);
	say(out, "    <activecensor><data>\n");
	for (size_t i = 0; i < part.count; i++) {
		const struct edit_censor *const c = &f->censors[part.first + i];

		say(out, in);
		say(out, "      <element");
		put_number(out, "in", c->start);
		put_number(out, "out", c->end);
		say(out, ">\n");
		say(out, in);
		say(out, "        <appended");
		put_whole(out, "acid", c->id);
		put_whole(out, "effect", c->effect);
		put_whole(out, "on", c->on);
		say(out, "><effectparams");
		for (size_t k = 0; k < c->parameters.count; k++) {
			char name[24];

			snprintf(name, sizeof(name), "%zu", k);
			put_whole(out, name, f->parameters[c->parameters.first + k]);
		}
		say(out, "/></appended>\n");
		say(out, in);
		say(out, "      </element>\n");
	}
	say(out, in);
	say(out, "    </data></activecensor>\n");
}

static void write_score(struct buf *out, const char *in, const struct edit_file *f, const struct edit_score *s)
{
	say(out, in);
	say(out, "<edit>\n");
	write_sections(out, in, "position", f, s->position, "songstart", "songend");
	write_sections(out, in, "volume", f, s->volume, "vol", NULL);
	write_sections(out, in, "bpm", f, s->tempo, "bpm", NULL);
	say(out, in);
	say(out, "  <prepared>\n");
	write_cues(out, in, "hotcue", f, s->hot_cues);
	write_cues(out, in, "memorycue", f, s->memory_cues);
	write_censors(out, in, f, s->censors);
	say(out, in);
	say(out, "  </prepared>\n");
	say(out, in);
	say(out, "</edit>\n");
}

static void write_beat(struct buf *out, const char *in, size_t number, double tempo, double ms)
{
	say(out, in);
	say(out, "<beat");
	put_whole(out, "index", (int64_t)number);
	put_number(out, "bpm", tempo);
	put_number(out, "position", ms);
	say(out, "/>\n");
}

// A beat for each one of the score, at its tempo
static void write_grid(struct buf *out, const char *in, const struct edit_file *f, const struct edit_score *s)
{
	const double tempo = s->tempo.count ? f->sections[s->tempo.first].value : 0;
	const double beats = s->beats > 0 ? round(s->beats) : 0;

	say(out, in);
	say(out, "<mastergrid");
	put_whole(out, "indexoffset", s->bar_offset);
	say(out, ">\n");
	say(out, in);
	say(out, "  <data>\n");
	for (size_t i = 0; tempo > 0 && (double)i <= beats && !out->failed; i++) {
		say(out, in);
		write_beat(out, "    ", i, tempo, (double)i * (60000 / tempo));
	}
	say(out, in);
	say(out, "  </data>\n");
	say(out, in);
	say(out, "</mastergrid>\n");
}

void edit_file_write(struct buf *out, const struct edit_file *f)
{
	say(out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\n<project>\n  <info>\n    <app>rekordbox</app>\n    <version>");
	say_number(out, f->version);
	say(out, "</version>\n  </info>\n  <tracks>\n    <track trackid=\"1\">\n      <song");
	put_whole(out, "id", f->track);
	xml_write_attribute(out, TEXT("uuid"), f->uuid);
	say(out, ">\n");
	put_text(out, "        ", "title", f->title);
	put_text(out, "        ", "artist", f->artist);
	put_text(out, "        ", "album", f->album);
	put_text(out, "        ", "filepath", f->path);
	say(out, "      </song>\n");
	write_score(out, "      ", f, &f->score);
	say(out, "      <songgrid");
	put_whole(out, "length", (int64_t)round(f->length_ms));
	put_number(out, "bpm", f->tempo);
	put_whole(out, "indexoffset", f->bar_offset);
	say(out, ">\n        <orggrid");
	put_whole(out, "indexoffset", f->first_bar);
	say(out, ">\n          <data>\n");
	for (size_t i = 0; i < f->beat_count; i++)
		write_beat(out, "            ", i, f->beats[i].tempo, f->beats[i].ms);
	say(out, "          </data>\n        </orggrid>\n      </songgrid>\n    </track>\n  </tracks>\n");
	write_grid(out, "  ", f, &f->score);
	say(out, "  <palettes>\n");
	for (size_t i = 0; i < f->palette_count; i++) {
		const struct edit_palette *const p = &f->palettes[i];

		say(out, "    <palette trackid=\"1\"");
		put_whole(out, "paletteid", p->id);
		put_whole(out, "order", (int64_t)i);
		say(out, ">\n");
		put_text(out, "      ", "name", p->name);
		write_score(out, "      ", f, &p->score);
		write_grid(out, "      ", f, &p->score);
		say(out, "    </palette>\n");
	}
	say(out, "  </palettes>\n  <settings");
	put_whole(out, "quantizebeat", f->quantize);
	say(out, "/>\n</project>\n");
}
