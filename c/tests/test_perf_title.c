// The top of a deck in PERFORMANCE: its texts, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/perf_title.h"
#include "fake_panel.h"

#define TEXT(s) { s, sizeof(s) - 1 }

static const struct rect area = { 100, 50, 803, 104 };
static const struct perf_title plain = { .track = { .loaded = true, .name = TEXT("A song"), .artist = TEXT("Somebody"), .key = TEXT("8A"),
	.bpm = 127.996, .elapsed = 61.29, .remaining = 3599.99, .tips = true }, .number = 2, .shift = TEXT("+1"), .beats = true };

static struct text *text;
static int family;

static uint32_t show(const struct perf_title *t, float x, float y, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t clicked;

	*s = (struct seen){ .click = { x, area.y0 + y } };
	clicked = perf_title_show(&p, area, t);
	check_panel(&p, area, PANEL_LETTERS);
	return clicked;
}

static uint32_t left(const struct perf_title *t, float x, float y, struct seen *s)
{
	return show(t, area.x0 + x, y, s);
}

static uint32_t right(const struct perf_title *t, float x, float y, struct seen *s)
{
	return show(t, area.x1 - x, y, s);
}

static void test_texts(void)
{
	struct perf_title t = plain;
	struct seen s;

	left(&t, 0, 0, &s);
	CHECK(strcmp(s.written, "2|A song|Somebody|128.00|8A|01:01.2|-59:59.9|KEY SYNC|8A|+1|BEAT|SYNC|MASTER|") == 0 && s.controls == 9);
	t.layout = PERF_TITLE_BROWSE;
	t.percent = -2.5;
	t.beats = false;
	t.rate = (struct title_text)TEXT("x1/2");
	left(&t, 0, 0, &s);
	CHECK(strcmp(s.written, "2|A song|Somebody|128.00|8A|01:01.2|-59:59.9|128.00|-2.5%|KEY SYNC|8A|+1|BPM|SYNC|x1/2|MASTER|") == 0 && s.controls == 10);
	t = plain;
	t.hidden = true;
	left(&t, 0, 0, &s);
	CHECK(strcmp(s.written, "2|128.00|8A|01:01.2|-59:59.9|KEY SYNC|8A|+1|BEAT|SYNC|MASTER|") == 0 && s.controls == 8);
	t.track.loaded = false;
	left(&t, 0, 0, &s);
	CHECK(strcmp(s.written, "2|Not Loaded.|00:00.0|-00:00.0|KEY SYNC|BEAT|SYNC|MASTER|") == 0 && s.controls == 6);
}

// Those that are too long end before what is beside them, in every layout.
static void test_long(void)
{
	static const struct title_text name = TEXT("A song with a name that goes on and on and on, as those of some remixes do, and then some more words (Extended Mix)");
	struct perf_title t = plain;
	struct seen s;

	t.track.name = t.track.artist = name;
	for (t.layout = 0; t.layout < PERF_TITLE_LAYOUTS; t.layout++) {
		left(&t, 300, 20, &s);
		CHECK(strstr(s.written, "…|") && !strstr(s.written, "Mix)") && s.controls == 11);
	}
}

static void test_clicks(void)
{
	struct perf_title t = plain;
	struct seen s;

	CHECK(left(&t, 40, 25, &s) == PERF_TITLE_LOAD);
	CHECK(left(&t, 100, 20, &s) == PERF_TITLE_LOAD && left(&t, 380, 40, &s) == PERF_TITLE_LOAD);
	t.rate = (struct title_text)TEXT("x1");
	for (t.layout = 0; t.layout < PERF_TITLE_LAYOUTS; t.layout++) {
		const float top = perf_title_buttons(t.layout);

		CHECK(right(&t, 130, top + 10, &s) == PERF_TITLE_KEY_SYNC && right(&t, 127, top + 32, &s) == PERF_TITLE_KEY_RESET);
		CHECK(right(&t, 157, top + 32, &s) == PERF_TITLE_KEY_LOWER && right(&t, 97, top + 32, &s) == PERF_TITLE_KEY_HIGHER);
		CHECK(right(&t, 56, top + 10, &s) == PERF_TITLE_SYNC && right(&t, 90, top + 18, &s) == PERF_TITLE_RATE);
		CHECK(right(&t, 43, top + 32, &s) == PERF_TITLE_MASTER && strcmp(s.tip, "MASTER") == 0);
	}
	t = plain;
	CHECK(right(&t, 90, 26, &s) == PERF_TITLE_NOTHING);
	t.track.loaded = false;
	CHECK(right(&t, 127, 40, &s) == PERF_TITLE_NOTHING && left(&t, 100, 20, &s) == PERF_TITLE_LOAD);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_perf_title: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_long();
	test_clicks();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "perf title: all ok");
	return failures ? 1 : 0;
}
