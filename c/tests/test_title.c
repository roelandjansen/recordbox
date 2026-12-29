// The top of the player: its texts, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/title.h"
#include "fake_panel.h"

#define TEXT(s) { s, sizeof(s) - 1 }

// As wide as rekordbox's, so x is that of its grid.
static const struct rect area = { 80, 50, 1300, 258 };

static struct text *text;
static int family;

static uint32_t show(const struct title *t, float x, float y, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t clicked;

	*s = (struct seen){ .click = { x, area.y0 + y } };
	clicked = title_show(&p, area, t);
	check_panel(&p, area, PANEL_LETTERS);
	return clicked;
}

static void test_texts(void)
{
	struct title t = { .loaded = true, .name = TEXT("A song"), .artist = TEXT("Somebody"), .key = TEXT("8A"), .bpm = 127.996,
		.elapsed = 61.29, .remaining = 3599.99 };
	struct seen s;

	show(&t, 0, 0, &s);
	CHECK(strcmp(s.written, "RST|A song|Somebody|-59:59|.9|01:01|.2|8A|128.00|") == 0 && s.controls == 5 && s.tip[0] == '\0');
	t.bpm = 0;
	t.key.length = 0;
	t.elapsed = -3;
	t.remaining = 6000;
	show(&t, 0, 0, &s);
	CHECK(strcmp(s.written, "RST|A song|Somebody|-100:00|.0|00:00|.0|--.--|") == 0);
	t.loaded = false;
	show(&t, 0, 0, &s);
	CHECK(strcmp(s.written, "RST|-00:00|.0|00:00|.0|") == 0 && s.controls == 4);
}

// A long one ends before the next, and is whole in its tip.
static void test_long(void)
{
	struct title t = { .loaded = true, .name = TEXT("A song with a name that goes on and on and on, as those of some remixes do, and then some more words (Extended Mix)"),
		.artist = TEXT("Somebody") };
	struct seen s;

	show(&t, 0, 0, &s);
	CHECK(strstr(s.written, "…|") && !strstr(s.written, "Mix)") && s.controls == 6 && strstr(s.tip, "Mix)"));
}

static void test_clicks(void)
{
	struct title t = { .loaded = true, .tips = true };
	struct seen s;

	CHECK(show(&t, 94, 113, &s) == TITLE_ZOOM_IN && show(&t, 94, 137, &s) == TITLE_ZOOM_RESET && show(&t, 94, 163, &s) == TITLE_ZOOM_OUT);
	CHECK(show(&t, 1050, 10, &s) == TITLE_TIME && show(&t, 1200, 10, &s) == TITLE_NOTHING && show(&t, 600, 40, &s) == TITLE_NOTHING);
	CHECK(show(&t, 120, 30, &s) == TITLE_ARTWORK && strncmp(s.tip, "Artwork:", 8) == 0);
	t.artwork = PANEL_LETTERS + 1;
	t.artwork_size = (struct point){ 0, 0 };
	CHECK(show(&t, 120, 30, &s) == TITLE_ARTWORK);
	t.loaded = false;
	CHECK(show(&t, 120, 30, &s) == TITLE_NOTHING && show(&t, 1050, 10, &s) == TITLE_TIME);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_title: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_long();
	test_clicks();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "title: all ok");
	return failures ? 1 : 0;
}
