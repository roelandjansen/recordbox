// The spelling of letters with accents. The app's tests compare every character with another program.

#include <stdio.h>
#include <string.h>

#include "../src/spell.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static bool gives(void (*f)(struct buf *out, struct text t), struct text from, struct text want)
{
	struct buf b = { 0 };
	bool ok;

	f(&b, from);
	ok = !b.failed && text_equal(buf_text(&b), want);
	buf_free(&b);
	return ok;
}

static bool same(struct text a, struct text b)
{
	bool failed = false;
	const bool is = spell_same_path(a, b, &failed);

	CHECK(!failed && is == spell_same_path(b, a, &failed));
	return is;
}

static void check_composed(void)
{
	CHECK(gives(spell_composed, TEXT(""), TEXT("")));
	CHECK(gives(spell_composed, TEXT("Plain"), TEXT("Plain")));
	CHECK(gives(spell_composed, TEXT("Cafe\u0301"), TEXT("Café")));
	// Korean
	CHECK(gives(spell_composed, TEXT("\u1112\u1161\u11ab\u1100\u1173\u11af"), TEXT("한글")));
	// Two accents, in any order; of one kind in the order given
	CHECK(gives(spell_composed, TEXT("s\u0307\u0323"), TEXT("\u1e69")) && gives(spell_composed, TEXT("s\u0323\u0307"), TEXT("\u1e69")));
	CHECK(gives(spell_composed, TEXT("a\u0315\u0300\u05ae\u0300b"), TEXT("à\u05ae\u0300\u0315b")));
	// A letter with the other name of a unit, and one that is not put together again
	CHECK(gives(spell_composed, TEXT("\u212b"), TEXT("Å")) && gives(spell_composed, TEXT("\u0958"), TEXT("\u0915\u093c")));
	// An accent without a letter, and bytes that are no text
	CHECK(gives(spell_composed, TEXT("\u0301e"), TEXT("\u0301e")));
	CHECK(gives(spell_composed, TEXT("\xff" "e\u0301\xc3"), TEXT("\xff" "é\xc3")) && gives(spell_composed, TEXT("e\xff\u0301"), TEXT("e\xff\u0301")));
}

static void check_many_accents(void)
{
	struct buf from = { 0 };
	struct buf want = { 0 };

	buf_add_u8(&from, 'q');
	buf_add_u8(&want, 'q');
	for (int i = 0; i < 50000; i++) {
		buf_add_codepoint(&from, 0x301);
		buf_add_codepoint(&from, 0x323);
	}
	for (int i = 0; i < 100000; i++)
		buf_add_codepoint(&want, i < 50000 ? 0x323 : 0x301);
	CHECK(gives(spell_composed, buf_text(&from), buf_text(&want)));
	buf_free(&from);
	buf_free(&want);
}

int main(void)
{
	check_composed();
	check_many_accents();

	CHECK(gives(spell_apart, TEXT("/Café/한.mp3"), TEXT("/Cafe\u0301/\u1112\u1161\u11ab.mp3")));
	// (HFS+ leaves these as they are)
	CHECK(gives(spell_apart, TEXT("\u212b\uf900"), TEXT("\u212b\uf900")));
	CHECK(gives(spell_apart, TEXT("\xe9t\xe9"), TEXT("\xe9t\xe9")));

	CHECK(same(TEXT("/Contents/A.mp3"), TEXT("/CONTENTS/a.MP3")) && !same(TEXT("/a"), TEXT("/b")));
	CHECK(same(TEXT("/CAFÉ"), TEXT("/cafe\u0301")) && !same(TEXT("/café"), TEXT("/cafe")));
	CHECK(same(TEXT("/ΟΔΟΣ"), TEXT("/οδος")) && same(TEXT("/Żółw"), TEXT("/żÓŁW")) && same(TEXT("/İ"), TEXT("/i\u0307")));
	CHECK(!same(TEXT("/\xff"), TEXT("/\xfe")) && same(TEXT("/A\xff"), TEXT("/a\xff")));

	printf("%s (spelling)\n", failures ? "failed" : "ok");
	return failures != 0;
}
