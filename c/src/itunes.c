#include "itunes.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "collection.h"
#include "text_number.h"

//
// Property lists: a value is a text, a number, a dictionary or a list, each an element of its own
//

enum kind {
	NOTHING,
	TEXTS,						// also numbers
	YES,
	NO,
	DICTIONARY,
	LIST,
};

struct value {
	enum kind kind;
	struct text text;
	size_t depth;				// how many elements are open within a dictionary or a list
};

static bool say(struct buf *error, const char *text)
{
	buf_add(error, text, strlen(text));
	return false;
}

// Tells what the reader found wrong, or else `text`.
static bool fail(const struct xml *x, struct buf *error, const char *text)
{
	if (x->error.len) {
		buf_add(error, x->error.data, x->error.len);
		return false;
	}
	return say(error, text);
}

static bool read_value(struct xml *x, enum xml_event e, struct value *v, struct buf *error)
{
	static const struct { struct text name; enum kind kind; } kinds[] = {
		{ { "string", 6 }, TEXTS }, { { "integer", 7 }, TEXTS }, { { "real", 4 }, TEXTS }, { { "date", 4 }, TEXTS }, { { "data", 4 }, TEXTS },
		{ { "true", 4 }, YES }, { { "false", 5 }, NO }, { { "dict", 4 }, DICTIONARY }, { { "array", 5 }, LIST },
	};

	*v = (struct value){ 0 };
	for (size_t i = 0; i < sizeof(kinds) / sizeof(kinds[0]); i++) {
		if (text_equal(x->name, kinds[i].name))
			v->kind = kinds[i].kind;
	}
	if (e == XML_EMPTY && v->kind != NOTHING)
		return true;
	if (e != XML_OPEN || v->kind == NOTHING)
		return fail(x, error, "there is something in it that is no value");
	v->depth = x->depth;
	if (v->kind == DICTIONARY || v->kind == LIST)
		return true;
	return xml_read_text(x, &v->text) || fail(x, error, "there is an element within a text");
}

// Goes on to what is behind a dictionary or a list.
static bool skip(struct xml *x, const struct value *v, struct buf *error)
{
	while (v->depth && x->depth >= v->depth && v->kind >= DICTIONARY) {
		const enum xml_event e = xml_next(x);

		if (e == XML_WRONG || e == XML_END)
			return fail(x, error, "the file is not complete");
	}
	return true;
}

// Calls `item` for each value of a dictionary or a list, which can leave out what is in it. The name is empty in a list.
typedef bool item_function(void *context, struct xml *x, struct text name, const struct value *v, struct buf *error);

static bool each(struct xml *x, const struct value *of, item_function *item, void *context, struct buf *error)
{
	while (of->depth) {
		struct text name = { 0 };
		struct value v;
		enum xml_event e = xml_next(x);

		if (e == XML_CLOSE)
			return true;
		if (of->kind == DICTIONARY && e == XML_OPEN) {
			if (!text_equal(x->name, TEXT("key")))
				return say(error, "a value has no name");
			if (!xml_read_text(x, &name))
				return fail(x, error, "there is an element within a name");
			e = xml_next(x);
		}
		if (e == XML_WRONG || e == XML_END)
			return fail(x, error, "the file is not complete");
		if (!read_value(x, e, &v, error) || !item(context, x, name, &v, error) || !skip(x, &v, error))
			return false;
	}
	return true;
}

//
// Tracks
//

struct number {
	int64_t id;
	size_t track;
};

struct reader {
	struct itunes *l;
	struct buf numbers;			// of the tracks, in their order
	bool has_tracks;
};

struct track_reader {
	struct itunes_track t;
	int64_t id;
	int64_t rating;
	struct text location;
	struct text kind;
	bool remote;				// a radio station or the like
	bool other;					// no music
};

static bool has_word(struct text t, struct text word)
{
	for (size_t i = 0; i + word.len <= t.len; i++) {
		if (text_same_letters((struct text){ t.s + i, word.len }, word))
			return true;
	}
	return false;
}

// A whole number; also the one before the point.
static int64_t whole(struct text t)
{
	int64_t n;
	double d;

	if (text_whole(t, &n))
		return n;
	d = text_number(t);
	return d > -1e15 && d < 1e15 ? (int64_t)d : 0;
}

static bool track_field(void *context, struct xml *x, struct text name, const struct value *v, struct buf *error)
{
	struct track_reader *const r = context;
	struct itunes_track *const t = &r->t;
	const struct { struct text name; struct text *to; } texts[] = {
		{ TEXT("Name"), &t->title }, { TEXT("Artist"), &t->artist }, { TEXT("Album"), &t->album }, { TEXT("Genre"), &t->genre }, { TEXT("Composer"), &t->composer },
		{ TEXT("Grouping"), &t->grouping }, { TEXT("Comments"), &t->comments }, { TEXT("Location"), &r->location }, { TEXT("Kind"), &r->kind },
	};
	const struct { struct text name; int64_t *to; } numbers[] = {
		{ TEXT("Track ID"), &r->id }, { TEXT("BPM"), &t->bpm }, { TEXT("Total Time"), &t->ms }, { TEXT("Year"), &t->year }, { TEXT("Rating"), &r->rating },
	};

	(void)x;
	(void)error;
	if (v->kind == YES && (text_equal(name, TEXT("Has Video")) || text_equal(name, TEXT("Podcast"))))
		r->other = true;
	if (v->kind != TEXTS)
		return true;
	if (text_equal(name, TEXT("Track Type")))
		r->remote = text_equal(v->text, TEXT("URL"));
	for (size_t i = 0; i < sizeof(texts) / sizeof(texts[0]); i++) {
		if (text_equal(name, texts[i].name))
			*texts[i].to = v->text;
	}
	for (size_t i = 0; i < sizeof(numbers) / sizeof(numbers[0]); i++) {
		if (text_equal(name, numbers[i].name))
			*numbers[i].to = whole(v->text);
	}
	return true;
}

static bool read_track(void *context, struct xml *x, struct text name, const struct value *v, struct buf *error)
{
	struct reader *const r = context;
	struct track_reader t = { 0 };
	struct number number;
	struct buf path = { 0 };

	(void)name;
	if (v->kind != DICTIONARY)
		return true;
	if (!each(x, v, track_field, &t, error))
		return false;
	if (t.remote || t.other || has_word(t.kind, TEXT("video")) || has_word(t.kind, TEXT("book")))
		return true;
	if (text_starts_with(t.location, TEXT("file://")))
		collection_read_location(&path, t.location);
	else if (text_starts_with(t.location, TEXT("/")))
		buf_add(&path, t.location.s, t.location.len);
	if (path.len) {
		t.t.rating = (uint8_t)(t.rating <= 0 ? 0 : t.rating >= 100 ? 5 : t.rating / 20);
		// (Its text gets its place when all of them are there.)
		t.t.path = (struct text){ NULL, path.len };
		buf_add(&r->l->memory[1], path.data, path.len);
		number = (struct number){ t.id, r->l->memory[0].len / sizeof(t.t) };
		buf_add(&r->numbers, &number, sizeof(number));
		buf_add(&r->l->memory[0], &t.t, sizeof(t.t));
	}
	r->numbers.failed = r->numbers.failed || path.failed;
	buf_free(&path);
	return true;
}

//
// Playlists
//

// What is known of a list until all of them are read
struct list_reader {
	struct reader *r;
	struct itunes_list l;
	struct text id;
	struct text parent;
	bool own;					// of the program itself
	size_t from;				// its tracks in their list, by their numbers in the file
};

static int compare_numbers(const void *a, const void *b)
{
	const struct number *const x = a;
	const struct number *const y = b;

	return x->id != y->id ? (x->id < y->id ? -1 : 1) : x->track < y->track ? -1 : x->track > y->track;
}

static bool read_item_field(void *context, struct xml *x, struct text name, const struct value *v, struct buf *error)
{
	struct list_reader *const r = context;
	struct buf *const tracks = &r->r->l->memory[2];
	struct buf *const numbers = &r->r->numbers;
	const struct number key = { whole(v->text), 0 };
	const struct number *const list = (const struct number *)(const void *)numbers->data;
	size_t from = 0;
	size_t to = numbers->len / sizeof(key);

	(void)x;
	(void)error;
	if (v->kind != TEXTS || !text_equal(name, TEXT("Track ID")))
		return true;
	// The last one with this number
	while (from < to) {
		const size_t i = (from + to) / 2;

		if (list[i].id <= key.id)
			from = i + 1;
		else
			to = i;
	}
	if (from && list[from - 1].id == key.id)
		buf_add(tracks, &list[from - 1].track, sizeof(size_t));
	return true;
}

static bool read_item(void *context, struct xml *x, struct text name, const struct value *v, struct buf *error)
{
	(void)name;
	return v->kind != DICTIONARY || each(x, v, read_item_field, context, error);
}

static bool list_field(void *context, struct xml *x, struct text name, const struct value *v, struct buf *error)
{
	struct list_reader *const r = context;

	if (text_equal(name, TEXT("Master")))
		r->own = r->own || v->kind == YES;
	else if (text_equal(name, TEXT("Visible")))
		r->own = r->own || v->kind == NO;
	else if (text_equal(name, TEXT("Distinguished Kind")))
		r->own = true;
	else if (text_equal(name, TEXT("Folder")))
		r->l.folder = v->kind == YES;
	else if (text_equal(name, TEXT("Name")))
		r->l.name = v->text;
	else if (text_equal(name, TEXT("Playlist Persistent ID")))
		r->id = v->text;
	else if (text_equal(name, TEXT("Parent Persistent ID")))
		r->parent = v->text;
	else if (text_equal(name, TEXT("Playlist Items")) && v->kind == LIST)
		return each(x, v, read_item, r, error);
	return true;
}

static bool read_list(void *context, struct xml *x, struct text name, const struct value *v, struct buf *error)
{
	struct reader *const r = context;
	struct list_reader l = { .r = r, .from = r->l->memory[2].len };

	(void)name;
	if (v->kind != DICTIONARY)
		return true;
	if (!each(x, v, list_field, &l, error))
		return false;
	if (l.own || l.l.folder)
		r->l->memory[2].len = l.from;
	if (l.own)
		return true;
	l.l.count = (r->l->memory[2].len - l.from) / sizeof(size_t);
	buf_add(&r->l->memory[3], &l, sizeof(l));
	return true;
}

static bool read_part(void *context, struct xml *x, struct text name, const struct value *v, struct buf *error)
{
	struct reader *const r = context;

	// (The tracks come first in the file, and nothing else has them.)
	if (text_equal(name, TEXT("Tracks")) && v->kind == DICTIONARY && !r->has_tracks) {
		r->has_tracks = true;
		if (!each(x, v, read_track, r, error))
			return false;
		if (r->numbers.len && !r->numbers.failed)
			qsort(r->numbers.data, r->numbers.len / sizeof(struct number), sizeof(struct number), compare_numbers);
	} else if (text_equal(name, TEXT("Playlists")) && v->kind == LIST) {
		return each(x, v, read_list, r, error);
	}
	return true;
}

static bool read_all(struct reader *r, struct buf *error)
{
	struct xml *const x = &r->l->xml;
	struct value root;

	if (xml_next(x) != XML_OPEN || !text_equal(x->name, TEXT("plist")))
		return fail(x, error, "this is no property list");
	if (!read_value(x, xml_next(x), &root, error) || !each(x, &root, read_part, r, error))
		return false;
	return r->has_tracks || say(error, "there are no tracks in it");
}

static bool give_places(struct itunes *l)
{
	struct itunes_track *const tracks = (struct itunes_track *)(void *)l->memory[0].data;
	struct list_reader *const from = (struct list_reader *)(void *)l->memory[3].data;
	const size_t count = l->memory[3].len / sizeof(*from);
	struct buf lists = { 0 };
	const char *path = (const char *)l->memory[1].data;

	l->tracks = tracks;
	l->track_count = l->memory[0].len / sizeof(*tracks);
	for (size_t i = 0; i < l->track_count; i++) {
		tracks[i].path.s = path;
		path += tracks[i].path.len;
	}
	for (size_t i = 0; i < count; i++) {
		from[i].l.parent = -1;
		from[i].l.tracks = from[i].l.count ? (const size_t *)(const void *)(l->memory[2].data + from[i].from) : NULL;
		// One whose folder is not in the file is at the top.
		for (size_t k = 0; k < count && from[i].parent.len; k++) {
			if (k != i && from[k].l.folder && text_equal(from[k].id, from[i].parent)) {
				from[i].l.parent = (int64_t)k;
				break;
			}
		}
		buf_add(&lists, &from[i].l, sizeof(from[i].l));
	}
	buf_free(&l->memory[3]);
	l->memory[3] = lists;
	l->lists = (const struct itunes_list *)(const void *)lists.data;
	l->list_count = count;
	return !lists.failed;
}

bool itunes_read(struct text xml, struct itunes *l, struct buf *error)
{
	struct reader r = { .l = l };
	bool done;

	if (!xml_start(&l->xml, xml))
		return say(error, "out of memory");
	done = read_all(&r, error);
	if (done && (r.numbers.failed || l->memory[0].failed || l->memory[1].failed || l->memory[2].failed || l->memory[3].failed || !give_places(l)))
		done = say(error, "out of memory");
	buf_free(&r.numbers);
	return done;
}

void itunes_free(struct itunes *l)
{
	xml_free(&l->xml);
	for (size_t i = 0; i < 4; i++)
		buf_free(&l->memory[i]);
	*l = (struct itunes){ 0 };
}
