// What STEMS shows in the strip below the waveform: its texts and controls, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/strip_stems.h"
#include "fake_panel.h"

#define SET(field, s) .field = (s), .field##_length = sizeof(s) - 1

// As wide as rekordbox's, so x is that of its grid.
static const struct rect area = { 80, 236, 1300, 284 };
static const struct point nowhere = { -1, -1 };

static struct text *text;
static int family;

static uint32_t show(const struct strip_stems *g, struct point mouse, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t clicked;

	*s = (struct seen){ .click = mouse };
	clicked = strip_stems_show(&p, area, g);
	check_panel(&p, area, PANEL_LETTERS);
	return clicked;
}

static uint32_t clicked(const struct strip_stems *g, float x)
{
	struct seen s;

	return show(g, (struct point){ x, area.y0 + 24.5f }, &s);
}

static void test_texts(void)
{
	struct strip_stems g = { .loaded = true, .lit = { true, true, true, true }, SET(status, "Not yet."), SET(about, "A model."), .tips = true };
	struct seen s;

	CHECK(show(&g, nowhere, &s) == 0);
	CHECK(strcmp(s.written, "MUTE|VOCAL|INST|BASS|DRUMS|Not yet.|SEPARATE|EXPORT|BACK|") == 0 && s.controls == 8);
	g.solo = true;
	g.no_bass = true;
	g.busy = true;
	show(&g, nowhere, &s);
	CHECK(strcmp(s.written, "SOLO|VOCAL|INST|DRUMS|Not yet.|STOP|EXPORT|BACK|") == 0 && s.controls == 7);
	g = (struct strip_stems){ .loaded = true, .separated = true, .status = "" };
	show(&g, nowhere, &s);
	CHECK(strcmp(s.written, "MUTE|VOCAL|INST|BASS|DRUMS||EXPORT|BACK|") == 0 && s.controls == 6 && s.tip[0] == '\0');
}

// A long status stays left of the buttons.
static void test_long(void)
{
	struct strip_stems g = { .loaded = true, .error = true, SET(status, "It failed: a long story about a file that could not be found on any of the servers, "
		"and what was tried then, one after the other, without any luck at all"), SET(about, "A model.") };
	struct seen s;

	show(&g, nowhere, &s);
	CHECK(strstr(s.written, "…|") && !strstr(s.written, "luck") && s.controls == 8);
	g.about = NULL;
	show(&g, nowhere, &s);
	CHECK(s.controls == 8);
}

static void test_clicks(void)
{
	struct strip_stems g = { .loaded = true, .status = "" };

	for (uint32_t i = 0; i < STRIP_STEM_COUNT; i++)
		CHECK(clicked(&g, 474 + 50 * (float)i) == STRIP_STEMS_PART + i);
	CHECK(clicked(&g, 370) == STRIP_STEMS_EXPORT && clicked(&g, 1150) == STRIP_STEMS_SEPARATE && clicked(&g, 1222) == STRIP_STEMS_BACK);
	g.no_bass = true;
	CHECK(clicked(&g, 574) == STRIP_STEMS_PART + STRIP_DRUMS && clicked(&g, 624) == 0);
	g.busy = true;
	CHECK(clicked(&g, 1165) == STRIP_STEMS_STOP && clicked(&g, 1115) == 0);
	g.busy = false;
	g.separated = true;
	CHECK(clicked(&g, 1150) == 0);
	g = (struct strip_stems){ .status = "" };
	CHECK(clicked(&g, 474) == 0 && clicked(&g, 1150) == 0 && clicked(&g, 1222) == STRIP_STEMS_BACK);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_strip_stems: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_long();
	test_clicks();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "strip_stems: all ok");
	return failures ? 1 : 0;
}
