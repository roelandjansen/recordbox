// The simple player: the texts, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/simple.h"
#include "fake_panel.h"

static const struct rect area = { 10, 50, 1522, 109 };

static struct text *text;
static int family;

#define TEXT(s) { s, sizeof(s) - 1 }

static uint32_t show(const struct simple *t, float x, float y, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t done;

	*s = (struct seen){ .click = { area.x0 + x, area.y0 + y } };
	done = simple_show(&p, area, t);
	check_panel(&p, area, 7);
	return done;
}

static void test_texts(void)
{
	struct simple t = { .track = { .tips = true } };
	struct seen s;

	show(&t, 300, 50, &s);
	CHECK(strcmp(s.written, "-00:00|.0|00:00|.0|") == 0 && s.controls == 2);
	t = (struct simple){
		.track = { .loaded = true, .name = TEXT("Name"), .artist = TEXT("Somebody"), .key = TEXT("8A"), .elapsed = 61.27, .remaining = 3600, .tips = true },
		.playing = true,
	};
	show(&t, 300, 50, &s);
	CHECK(strcmp(s.written, "Name|Somebody|-60:00|.0|01:01|.2|8A|--.--|") == 0 && s.controls == 3);
	t.track.bpm = 128;
	t.track.artwork = 7;
	t.track.artwork_size = (struct point){ 300, 200 };
	show(&t, 300, 50, &s);
	CHECK(strstr(s.written, "|128.00|"));
}

static void test_clicks(void)
{
	struct simple t = { .playing = false };
	struct seen s;

	CHECK(show(&t, 29, 30, &s) == SIMPLE_PLAY && show(&t, 1090, 16, &s) == SIMPLE_TIME);
	CHECK(show(&t, 90, 30, &s) == SIMPLE_NOTHING && show(&t, 1200, 16, &s) == SIMPLE_NOTHING);
	t.track.loaded = true;
	CHECK(show(&t, 90, 30, &s) == SIMPLE_ARTWORK && show(&t, 29, 30, &s) == SIMPLE_PLAY);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_simple: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_clicks();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "simple: all ok");
	return failures ? 1 : 0;
}
