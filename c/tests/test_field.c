// What the app's tests cannot compare with egui, as it is different here. They play random events to egui's fields and to these.

#include <stdio.h>
#include <string.h>

#include "../ui/field.h"
#include "../ui/number.h"

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

static bool begin(struct field *f, const char *s)
{
	return field_begin(f, s, strlen(s), 0);
}

static bool type(struct field *f, const char *s)
{
	return field_type(f, s, strlen(s));
}

static bool compose(struct field *f, const char *s)
{
	return field_compose(f, s, strlen(s));
}

static bool shows(const struct field *f, const char *s)
{
	size_t length;
	const char *text = field_text(f, &length);

	return length == strlen(s) && (length == 0 || memcmp(text, s, length) == 0);
}

static bool selected(struct field *f, const char *s)
{
	size_t length;
	const char *text = field_selected(f, &length);

	return length == strlen(s) && (length == 0 || memcmp(text, s, length) == 0);
}

static void words(struct field *f)
{
	CHECK(begin(f, "Beyoncé - Déjà vu"));
	field_open(f, 1);
	CHECK(field_key(f, FIELD_BACKSPACE, true, false) && shows(f, "Beyoncé - Déjà "));
	CHECK(field_key(f, FIELD_BACK_WORD, false, false) && shows(f, "Beyoncé - "));
	field_key(f, FIELD_START, false, false);
	field_key(f, FIELD_RIGHT, true, true);
	CHECK(selected(f, "Beyoncé"));
	CHECK(field_key(f, FIELD_CUT, false, false) && shows(f, " - "));
	CHECK(!field_key(f, FIELD_CUT, false, false));
	field_leave(f);
}

static void pasted(struct field *f)
{
	CHECK(begin(f, ""));
	field_open(f, 1);
	CHECK(type(f, "one\r\ntwo\nthree\n\n") && shows(f, "one two three"));
	CHECK(!type(f, "\n"));
	field_leave(f);

	// What cannot be typed stays when the app gives it.
	CHECK(begin(f, "a\nb") && shows(f, "a\nb"));

	// No more letters than the limit, but they may be longer ones.
	CHECK(field_begin(f, "ab", 2, 4));
	field_open(f, 1);
	field_key(f, FIELD_END, false, false);
	CHECK(type(f, "éöü") && shows(f, "abéö"));
	CHECK(!type(f, "x") && shows(f, "abéö"));
	field_leave(f);

	// No UTF-8.
	CHECK(begin(f, ""));
	field_open(f, 1);
	CHECK(type(f, "\xc3") && shows(f, "\xef\xbf\xbd"));
	field_leave(f);
}

static void undone(struct field *f)
{
	CHECK(begin(f, "one"));
	field_open(f, 10);
	field_key(f, FIELD_END, false, false);
	field_end(f, 10);
	CHECK(type(f, " two"));
	field_end(f, 10.1);
	field_open(f, 12);
	field_end(f, 12);
	CHECK(field_key(f, FIELD_UNDO, false, false) && shows(f, "one"));
	CHECK(!field_key(f, FIELD_UNDO, false, false) && shows(f, "one"));
	CHECK(field_key(f, FIELD_REDO, false, false) && shows(f, "one two"));
	field_end(f, 12);
	field_leave(f);

	// Another text comes into the field: the old one does not come back.
	CHECK(begin(f, "other"));
	field_open(f, 20);
	field_key(f, FIELD_UNDO, false, false);
	CHECK(shows(f, "other"));
	field_leave(f);
}

static void composed(struct field *f)
{
	CHECK(begin(f, "ab"));
	field_open(f, 1);
	field_select(f, 1, 1);
	CHECK(compose(f, "に") && shows(f, "aにb") && selected(f, "に"));
	CHECK(compose(f, "にほ") && shows(f, "aにほb") && selected(f, "にほ"));
	// The keys are for the input method.
	CHECK(!field_key(f, FIELD_BACKSPACE, false, false) && shows(f, "aにほb"));
	CHECK(type(f, "日本") && shows(f, "a日本b") && selected(f, ""));
	CHECK(field_key(f, FIELD_BACKSPACE, false, false) && shows(f, "a日b"));

	// Given up: nothing of it stays, and the keys work again.
	CHECK(compose(f, "ほ") && compose(f, "") && shows(f, "a日b"));
	CHECK(field_key(f, FIELD_BACKSPACE, false, false) && shows(f, "ab"));

	// In place of what was selected, from right to left as well.
	field_select(f, 2, 0);
	CHECK(compose(f, "ほ") && shows(f, "ほ"));
	CHECK(type(f, "本") && shows(f, "本"));
	field_leave(f);
}

static bool reads(const struct number *n, const char *s, double value)
{
	double v = -1;

	return number_read(n, s, strlen(s), &v) && v == value;
}

static bool writes(const struct number *n, double value, const char *s)
{
	char text[NUMBER_TEXT];

	return number_text(n, value, text) == strlen(s) && strcmp(text, s) == 0;
}

static void numbers(void)
{
	const struct number year = number_whole(0, 9999, 1);
	const struct number tempo = number_with(0, 499, 0.25, 2, 1);
	const struct number percent = number_with(1, 50, 0.5, -1, 1);
	double exact = 124;
	double v = 0;

	CHECK(writes(&year, 1999, "1999") && writes(&tempo, 124, "124.00") && writes(&percent, 6, "6.0") && writes(&percent, 6.25, "6.25"));
	CHECK(reads(&tempo, "124.5", 124.5) && reads(&tempo, "124,5", 124.5) && reads(&tempo, " 1 24 ", 124) && reads(&tempo, ".5", 0.5));
	CHECK(reads(&tempo, "500", 499) && reads(&percent, "-3", 1));
	CHECK(!number_read(&tempo, "", 0, &v) && !number_read(&tempo, ".", 1, &v) && !number_read(&tempo, "1.2.3", 5, &v));
	CHECK(!number_read(&tempo, "1e9", 3, &v) && !number_read(&tempo, "nan", 3, &v) && !number_read(&tempo, "0x9", 3, &v));

	// The arrow keys: whole numbers change by one, and no number leaves its limits.
	CHECK(number_step(&year, 1999, 1) == 2000 && number_step(&year, 1999, -1) == 1998);
	CHECK(number_step(&tempo, 124, 1) == 124.25 && number_step(&percent, 50, 1) == 50 && number_step(&year, 0, -1) == 0);

	CHECK(number_drag(&tempo, &exact, 4) == 125 && exact == 125);
	CHECK(number_drag(&tempo, &exact, -1000) == 0);
}

int main(void)
{
	struct field *f = field_new();

	if (!f)
		return 1;
	words(f);
	pasted(f);
	undone(f);
	composed(f);
	numbers();
	field_free(f);
	field_free(NULL);
	if (failures == 0)
		printf("fields: ok\n");
	return failures != 0;
}
