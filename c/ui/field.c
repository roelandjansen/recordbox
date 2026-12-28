#include "field.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#define UNDOS 100
#define STABLE_SECONDS 1.0f		// a text that stays this long can be gone back to
#define SAVE_SECONDS 30.0f		// also one that keeps changing

// Code points.
struct string {
	uint32_t *codes;
	size_t count;
	size_t room;
};

struct state {
	struct string text;
	size_t cursor;
	size_t other;			// the other end of what is selected
};

struct field {
	struct state now;
	size_t limit;
	bool placed;			// the cursor was put somewhere
	bool open;
	bool composing;
	float offset;			// how far the text is to the left of its place

	char *utf8;
	size_t utf8_count;
	size_t utf8_room;
	char *part;			// for field_selected
	char *shown;			// the text as it is drawn, for the measured letters
	size_t shown_count;
	struct text_column *columns;	// one for each code point
	size_t column_room;
	size_t measured;

	//
	// Undo
	//
	struct state undos[UNDOS + 1];
	size_t undo_count;
	struct state redos[UNDOS + 1];
	size_t redo_count;
	bool changing;
	double change_start;
	double change_last;
	struct state change;
};

//
// Strings
//

static bool make_room(struct string *s, size_t count)
{
	size_t room = s->room ? s->room : 32;
	uint32_t *more;

	if (count <= s->room)
		return true;
	while (room < count)
		room *= 2;
	more = realloc(s->codes, room * sizeof(*more));
	if (!more)
		return false;
	s->codes = more;
	s->room = room;
	return true;
}

static bool same_text(const struct string *a, const struct string *b)
{
	return a->count == b->count && (a->count == 0 || memcmp(a->codes, b->codes, a->count * sizeof(*a->codes)) == 0);
}

static bool copy_state(struct state *to, const struct state *from)
{
	if (!make_room(&to->text, from->text.count))
		return false;
	if (from->text.count > 0)
		memcpy(to->text.codes, from->text.codes, from->text.count * sizeof(*to->text.codes));
	to->text.count = from->text.count;
	to->cursor = from->cursor;
	to->other = from->other;
	return true;
}

static bool same_state(const struct state *a, const struct state *b)
{
	return a->cursor == b->cursor && a->other == b->other && same_text(&a->text, &b->text);
}

// The next code point of UTF-8; U+FFFD for what is none.
static uint32_t read_code(const char *s, size_t length, size_t *at)
{
	const uint8_t first = (uint8_t)s[(*at)++];
	const int more = first < 0x80 ? 0 : first >= 0xf0 && first < 0xf8 ? 3 : first >= 0xe0 && first < 0xf0 ? 2 : first >= 0xc0 && first < 0xe0 ? 1 : -1;
	uint32_t code = more == 0 ? first : first & (0x3fu >> (more < 0 ? 0 : more));

	if (more < 0)
		return 0xfffd;
	for (int i = 0; i < more; i++) {
		if (*at >= length || ((uint8_t)s[*at] & 0xc0) != 0x80)
			return 0xfffd;
		code = code << 6 | ((uint8_t)s[(*at)++] & 0x3f);
	}
	return code > 0x10ffff || (code >= 0xd800 && code < 0xe000) ? 0xfffd : code;
}

static size_t write_code(char *to, uint32_t c)
{
	if (c < 0x80) {
		to[0] = (char)c;
		return 1;
	}
	if (c < 0x800) {
		to[0] = (char)(0xc0 | c >> 6);
		to[1] = (char)(0x80 | (c & 0x3f));
		return 2;
	}
	if (c < 0x10000) {
		to[0] = (char)(0xe0 | c >> 12);
		to[1] = (char)(0x80 | (c >> 6 & 0x3f));
		to[2] = (char)(0x80 | (c & 0x3f));
		return 3;
	}
	to[0] = (char)(0xf0 | c >> 18);
	to[1] = (char)(0x80 | (c >> 12 & 0x3f));
	to[2] = (char)(0x80 | (c >> 6 & 0x3f));
	to[3] = (char)(0x80 | (c & 0x3f));
	return 4;
}

static bool read_text(struct string *to, const char *s, size_t length)
{
	if (!make_room(to, length))
		return false;
	to->count = 0;
	for (size_t i = 0; i < length;)
		to->codes[to->count++] = read_code(s, length, &i);
	return true;
}

// Keeps the UTF-8 the same as the code points.
static void write_text(struct field *f)
{
	const size_t most = 4 * f->now.text.count + 1;

	if (most > f->utf8_room) {
		char *more = realloc(f->utf8, 2 * most);

		if (!more)
			return;
		f->utf8 = more;
		f->utf8_room = 2 * most;
	}
	f->utf8_count = 0;
	for (size_t i = 0; i < f->now.text.count; i++)
		f->utf8_count += write_code(f->utf8 + f->utf8_count, f->now.text.codes[i]);
}

struct field *field_new(void)
{
	return calloc(1, sizeof(struct field));
}

static void forget_undo(struct field *f)
{
	f->undo_count = 0;
	f->redo_count = 0;
	f->changing = false;
}

void field_free(struct field *f)
{
	if (!f)
		return;
	for (size_t i = 0; i <= UNDOS; i++) {
		free(f->undos[i].text.codes);
		free(f->redos[i].text.codes);
	}
	free(f->change.text.codes);
	free(f->now.text.codes);
	free(f->utf8);
	free(f->part);
	free(f->shown);
	free(f->columns);
	free(f);
}

static size_t least(size_t a, size_t b)
{
	return a < b ? a : b;
}

bool field_begin(struct field *f, const char *s, size_t length, size_t limit)
{
	f->limit = limit;
	if (length == f->utf8_count && (length == 0 || memcmp(s, f->utf8, length) == 0))
		return true;
	if (!read_text(&f->now.text, s, length))
		return false;
	write_text(f);
	f->composing = false;
	if (!f->open)
		forget_undo(f);
	return true;
}

const char *field_text(const struct field *f, size_t *length)
{
	*length = f->utf8_count;
	return f->utf8 ? f->utf8 : "";
}

// Within the text, which may have become shorter.
static void stay_inside(struct field *f)
{
	f->now.cursor = least(f->now.cursor, f->now.text.count);
	f->now.other = least(f->now.other, f->now.text.count);
}

static size_t first(const struct field *f)
{
	return least(f->now.cursor, f->now.other);
}

static size_t last(const struct field *f)
{
	return f->now.cursor > f->now.other ? f->now.cursor : f->now.other;
}

const char *field_selected(struct field *f, size_t *length)
{
	char *part;

	*length = 0;
	stay_inside(f);
	part = realloc(f->part, 4 * (last(f) - first(f)) + 1);
	if (!part)
		return "";
	f->part = part;
	for (size_t i = first(f); i < last(f); i++)
		*length += write_code(part + *length, f->now.text.codes[i]);
	return part;
}

void field_select(struct field *f, size_t from, size_t to)
{
	f->now.other = from;
	f->now.cursor = to;
	f->placed = true;
	stay_inside(f);
}

//
// Words
//

static bool in_word(uint32_t c)
{
	if (c < 0x80)
		return (c >= '0' && c <= '9') || (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || c == '_';
	// Signs and spaces of Latin, general punctuation up to the arrows and pictures, and those of Chinese and Japanese.
	return c >= 0xaa && c != 0xab && !(c >= 0xac && c <= 0xb4) && !(c >= 0xb6 && c <= 0xb9) && !(c >= 0xbb && c <= 0xbf) && c != 0xd7 && c != 0xf7 &&
		c != 0x1680 && !(c >= 0x2000 && c <= 0x2bff) && !(c >= 0x3000 && c <= 0x3004) && !(c >= 0x3008 && c <= 0x3020) && c != 0x3030 &&
		!(c >= 0xe000 && c <= 0xf8ff) && !(c >= 0xfe00 && c <= 0xfe0f) && !(c >= 0xff01 && c <= 0xff0f) && c != 0xfffd &&
		!(c >= 0x1f000 && c <= 0x1faff);
}

// From `at` over one letter, and then over all of the same kind as the next one.
static size_t word_right(const struct string *s, size_t at)
{
	const size_t second = at + 1;

	if (second >= s->count)
		return least(second, s->count);
	at = second + 1;
	while (at < s->count && in_word(s->codes[at]) == in_word(s->codes[second]))
		at++;
	return at;
}

static size_t word_left(const struct string *s, size_t at)
{
	size_t second;

	if (at < 2)
		return 0;
	second = at - 2;
	at = second;
	while (at > 0 && in_word(s->codes[at - 1]) == in_word(s->codes[second]))
		at--;
	return at;
}

static void select_word(struct field *f, size_t at)
{
	const struct string *s = &f->now.text;
	size_t from = at;
	size_t to = at;

	if (at > 0 && at >= s->count) {
		from = word_left(s, at);
	} else if (at > 0 && in_word(s->codes[at - 1])) {
		from = word_left(s, in_word(s->codes[at]) ? at + 1 : at);
		to = word_right(s, from);
	} else {
		if (at > 0 && !in_word(s->codes[at]))
			from = word_left(s, at);
		to = word_right(s, at);
	}
	field_select(f, from, to);
}

//
// Mouse
//

void field_point(struct field *f, float x, enum field_press how)
{
	size_t at = 0;

	stay_inside(f);
	f->composing = false;
	x += f->offset;
	while (at < f->measured && at < f->now.text.count && x >= f->columns[at].x + 0.5f * f->columns[at].width)
		at++;
	switch (how) {
	case FIELD_WORD:
		select_word(f, at);
		return;
	case FIELD_ALL:
		field_select(f, 0, f->now.text.count);
		return;
	case FIELD_EXTEND:
	case FIELD_DRAG:
		if (f->placed) {
			f->now.cursor = at;
			return;
		}
		if (how == FIELD_DRAG)
			return;
		break;
	case FIELD_PRESS:
		break;
	}
	field_select(f, at, at);
}

//
// Undo
//

static void drop_first(struct state *list, size_t *count)
{
	const struct state old = list[0];

	memmove(list, list + 1, (*count - 1) * sizeof(*list));
	list[--*count] = old;		// its memory is used again
}

static void push(struct state *list, size_t *count, const struct state *s)
{
	if (copy_state(&list[*count], s))
		++*count;
	if (*count > UNDOS)
		drop_first(list, count);
}

static bool is_last_undo(const struct field *f)
{
	return f->undo_count > 0 && same_state(&f->undos[f->undo_count - 1], &f->now);
}

static void add_undo(struct field *f)
{
	if (!is_last_undo(f))
		push(f->undos, &f->undo_count, &f->now);
	f->changing = false;
}

// Keeps the state when it is time to.
static void note_state(struct field *f, double time)
{
	if (f->undo_count == 0) {
		add_undo(f);
		return;
	}
	if (is_last_undo(f)) {
		f->changing = false;
		return;
	}
	f->redo_count = 0;
	if (f->changing && same_state(&f->change, &f->now)) {
		if ((float)(time - f->change_last) >= STABLE_SECONDS)
			add_undo(f);
		return;
	}
	if (f->changing && (float)(time - f->change_start) >= SAVE_SECONDS) {
		add_undo(f);
		return;
	}
	if (!f->changing)
		f->change_start = time;
	f->change_last = time;
	f->changing = copy_state(&f->change, &f->now);
}

// False when only the cursor is elsewhere.
static bool go_to(struct field *f, const struct state *s)
{
	const bool other = !same_text(&f->now.text, &s->text);

	return copy_state(&f->now, s) && other;
}

static bool undo(struct field *f)
{
	if (f->undo_count == 0 || (f->undo_count == 1 && is_last_undo(f)))
		return false;
	f->changing = false;
	push(f->redos, &f->redo_count, &f->now);
	if (is_last_undo(f))
		f->undo_count--;
	return go_to(f, &f->undos[f->undo_count - 1]);
}

static bool redo(struct field *f)
{
	if (f->undo_count > 0 && !is_last_undo(f)) {
		f->redo_count = 0;
		return false;
	}
	if (f->redo_count == 0)
		return false;
	f->redo_count--;
	push(f->undos, &f->undo_count, &f->redos[f->redo_count]);
	return go_to(f, &f->redos[f->redo_count]);
}

//
// Keyboard
//

void field_open(struct field *f, double time)
{
	if (!f->placed)
		field_select(f, f->now.text.count, f->now.text.count);
	stay_inside(f);
	f->open = true;
	note_state(f, time);
}

void field_leave(struct field *f)
{
	if (f->composing)
		f->now.other = f->now.cursor;
	f->composing = false;
	f->open = false;
}

void field_end(struct field *f, double time)
{
	note_state(f, time);
}

// Without the UTF-8. The cursor is then where it was.
static bool erase(struct field *f, size_t from, size_t to)
{
	struct string *s = &f->now.text;

	if (to > from)
		memmove(s->codes + from, s->codes + to, (s->count - to) * sizeof(*s->codes));
	s->count -= to - from;
	f->now.cursor = from;
	f->now.other = from;
	return to > from;
}

bool field_key(struct field *f, enum field_key key, bool word, bool shift)
{
	const struct string *s = &f->now.text;
	const bool selected = f->now.cursor != f->now.other;
	const size_t at = f->now.cursor;
	bool changed = false;

	// Those are for the input method.
	if (f->composing)
		return false;
	switch (key) {
	case FIELD_LEFT:
		f->now.cursor = selected && !word && !shift ? first(f) : word ? word_left(s, at) : at - (at > 0);
		break;
	case FIELD_RIGHT:
		f->now.cursor = selected && !word && !shift ? last(f) : word ? word_right(s, at) : least(at + 1, s->count);
		break;
	case FIELD_START:
		f->now.cursor = 0;
		break;
	case FIELD_END:
		f->now.cursor = s->count;
		break;
	case FIELD_SELECT_ALL:
		field_select(f, 0, s->count);
		return false;
	case FIELD_BACKSPACE:
		changed = selected ? erase(f, first(f), last(f)) : erase(f, word ? word_left(s, at) : at - (at > 0), at);
		break;
	case FIELD_DELETE:
		changed = selected ? erase(f, first(f), last(f)) : erase(f, at, word ? word_right(s, at) : least(at + 1, s->count));
		break;
	case FIELD_CUT:
		changed = selected && erase(f, first(f), last(f));
		break;
	case FIELD_BACK_LETTER:
		changed = erase(f, at - (at > 0), at);
		break;
	case FIELD_BACK_WORD:
		changed = selected ? erase(f, first(f), last(f)) : erase(f, word_left(s, at), at);
		break;
	case FIELD_TO_START:
		changed = erase(f, 0, last(f));
		break;
	case FIELD_TO_END:
		changed = erase(f, first(f), s->count);
		break;
	case FIELD_UNDO:
		changed = undo(f);
		break;
	case FIELD_REDO:
		changed = redo(f);
		break;
	}
	if (key <= FIELD_END && !shift)
		f->now.other = f->now.cursor;
	if (changed)
		write_text(f);
	return changed;
}

// The next letter of what is typed; a line break is a space.
static uint32_t read_typed(const char *s, size_t length, size_t *at)
{
	const uint32_t c = read_code(s, length, at);

	if (c == '\r' && *at < length && s[*at] == '\n')
		++*at;
	return c == '\n' || c == '\r' ? ' ' : c;
}

// Puts it in place of what is selected.
static bool insert(struct field *f, const char *s, size_t length)
{
	struct string *to = &f->now.text;
	const bool erased = erase(f, first(f), last(f));
	const size_t room = f->limit == 0 ? SIZE_MAX : f->limit > to->count ? f->limit - to->count : 0;
	const size_t at = f->now.cursor;
	size_t count = 0;

	while (length > 0 && (s[length - 1] == '\n' || s[length - 1] == '\r'))
		length--;
	for (size_t i = 0; i < length && count < room; count++)
		read_typed(s, length, &i);
	if (count > 0 && make_room(to, to->count + count)) {
		memmove(to->codes + at + count, to->codes + at, (to->count - at) * sizeof(*to->codes));
		for (size_t i = 0, n = 0; n < count; n++)
			to->codes[at + n] = read_typed(s, length, &i);
		to->count += count;
		f->now.cursor += count;
	}
	write_text(f);
	return erased || count > 0;
}

bool field_type(struct field *f, const char *s, size_t length)
{
	bool changed;

	f->composing = false;
	changed = insert(f, s, length);
	f->now.other = f->now.cursor;
	return changed;
}

bool field_compose(struct field *f, const char *s, size_t length)
{
	bool changed;

	if (length == 0 && !f->composing)
		return false;
	changed = insert(f, s, length);
	f->composing = length > 0;
	return changed;
}

//
// Looks
//

struct point field_measure(struct field *f, struct text *t, float scale, const struct text_style *style)
{
	const size_t count = f->now.text.count;
	size_t length = 0;

	f->measured = 0;
	f->shown_count = 0;
	if (count > f->column_room) {
		struct text_column *columns = realloc(f->columns, 2 * count * sizeof(*columns));
		char *shown;

		if (!columns)
			return (struct point){ 0, 0 };
		f->columns = columns;
		shown = realloc(f->shown, 8 * count);
		if (!shown)
			return (struct point){ 0, 0 };
		f->shown = shown;
		f->column_room = 2 * count;
	}
	// A text of the app can have line breaks, which a field has no room for.
	for (size_t i = 0; i < count; i++) {
		const uint32_t c = f->now.text.codes[i];

		length += write_code(f->shown + length, c == '\n' ? ' ' : c);
	}
	f->shown_count = length;
	f->measured = count;
	return text_columns(t, scale, style, f->shown, length, f->columns);
}

void field_draw(const struct field *f, struct text *t, const struct paint *p, const struct text_style *style, struct point at)
{
	text_draw(t, p, style, at, f->shown, f->shown_count);
}

// The left of this letter, or the end of the text.
static float place_of(const struct field *f, size_t letter)
{
	if (f->measured == 0)
		return 0;
	if (letter >= f->measured)
		return f->columns[f->measured - 1].x + f->columns[f->measured - 1].width;
	return f->columns[letter].x;
}

static float align(enum field_align how, float from, float to, float size)
{
	const float at = how == FIELD_MIN ? from : how == FIELD_CENTER ? 0.5f * (from + to) - 0.5f * size : to - size;

	return fmaxf(at, from);
}

struct field_view field_place(struct field *f, const struct field_look *look)
{
	const struct rect r = look->room;
	const float width = r.x1 - r.x0;
	struct field_view v = {
		.at = { align(look->across, r.x0, r.x1, look->size.x), align(look->down, r.y0, r.y1, look->size.y) },
	};

	stay_inside(f);
	if (!look->grows && v.at.x == r.x0) {
		// The part that shows moves no more than is needed to see the cursor.
		const float cursor = look->open ? place_of(f, f->now.cursor) : 0;

		f->offset = fmaxf(f->offset, 0);
		if (cursor < f->offset)
			f->offset = cursor;
		else if (cursor > f->offset + width)
			f->offset = cursor - width;
		f->offset = fmaxf(fminf(f->offset, look->size.x - width), 0);
		v.at.x -= f->offset;
	} else {
		f->offset = r.x0 - v.at.x;
	}
	v.cursor = v.at.x + place_of(f, f->now.cursor);
	v.from = v.at.x + place_of(f, first(f));
	v.to = v.at.x + place_of(f, last(f));
	return v;
}

struct field_span field_span(const struct field *f)
{
	return (struct field_span){ f->now.cursor, f->now.other };
}
