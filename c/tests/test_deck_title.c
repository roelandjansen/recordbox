// The top of one of two decks: its texts, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/deck_title.h"
#include "fake_panel.h"

#define TEXT(s) { s, sizeof(s) - 1 }

static const struct rect area = { 100, 50, 1300, 88 };
static const struct deck_title plain = { .track = { .loaded = true, .name = TEXT("A song"), .artist = TEXT("Somebody"), .key = TEXT("8A"),
	.bpm = 127.996, .elapsed = 61.29, .remaining = 3599.99, .tips = true }, .shift = TEXT("+1") };

static struct text *text;
static int family;

// `x` is from the right.
static uint32_t show(const struct deck_title *t, float x, float y, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t clicked;

	s->click = (struct point){ area.x1 - x, area.y0 + y };
	clicked = deck_title_show(&p, area, t);
	check_panel(&p, area, PANEL_LETTERS);
	return clicked;
}

static void test_texts(void)
{
	struct deck_title t = plain;
	struct seen s = { 0 };

	show(&t, 0, 0, &s);
	CHECK(strcmp(s.written, "A song|Somebody|-59:59.9|01:01.2|8A|128.00|BEAT SYNC|MASTER|") == 0 && s.controls == 4);
	t.dual = true;
	s = (struct seen){ 0 };
	show(&t, 0, 0, &s);
	CHECK(strcmp(s.written, "A song|Somebody|-59:59.9|01:01.2|8A|128.00|BEAT SYNC|MASTER|KEY SYNC|8A|+1|") == 0 && s.controls == 8);
	t.track.loaded = false;
	s = (struct seen){ 0 };
	show(&t, 0, 0, &s);
	CHECK(strcmp(s.written, "-00:00.0|00:00.0|BEAT SYNC|MASTER|KEY SYNC|") == 0 && s.controls == 6);
}

// A long one ends before the times, and is whole in its tip.
static void test_long(void)
{
	struct deck_title t = plain;
	struct seen s = { 0 };

	t.track.name = (struct title_text)TEXT("A song with a name that goes on and on and on, as those of some remixes do, and then some more words, and even more of them (Extended Mix)");
	show(&t, 0, 0, &s);
	CHECK(strstr(s.written, "…|") && !strstr(s.written, "Mix)") && s.controls == 5);
}

static void test_clicks(void)
{
	struct deck_title t = plain;
	struct seen s = { 0 };

	CHECK(show(&t, 1175, 18, &s) == DECK_TITLE_ARTWORK && show(&t, 300, 28, &s) == DECK_TITLE_TIME);
	CHECK(show(&t, 40, 8, &s) == DECK_TITLE_SYNC && show(&t, 40, 28, &s) == DECK_TITLE_MASTER);
	CHECK(show(&t, 124, 8, &s) == DECK_TITLE_NOTHING && show(&t, 154, 28, &s) == DECK_TITLE_NOTHING);
	t.dual = true;
	CHECK(show(&t, 124, 8, &s) == DECK_TITLE_KEY_SYNC && show(&t, 384, 28, &s) == DECK_TITLE_TIME);
	CHECK(show(&t, 154, 28, &s) == DECK_TITLE_KEY_LOWER && show(&t, 94, 28, &s) == DECK_TITLE_KEY_HIGHER);
	// Once is not enough.
	CHECK(show(&t, 123, 28, &s) == DECK_TITLE_NOTHING);
	s.use = &(struct panel_use){ .double_clicked = true };
	CHECK(show(&t, 123, 28, &s) == DECK_TITLE_KEY_RESET);
	t.track.loaded = false;
	CHECK(show(&t, 123, 28, &s) == DECK_TITLE_NOTHING && show(&t, 1175, 18, &s) == DECK_TITLE_NOTHING);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_deck_title: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_long();
	test_clicks();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "deck title: all ok");
	return failures ? 1 : 0;
}
