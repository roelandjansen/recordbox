// The strip below the waveform of the player: which texts and controls each state has, and what the mouse does. Its
// argument is a font.

#include <string.h>

#include "../ui/strip.h"
#include "fake_panel.h"

// As wide as rekordbox's, so a place on its grid is 80 less here, and where the strip begins more.
#define LEFT 80.0f
#define TOP 236.0f

static const struct point nowhere = { -1, -1 };

static struct text *text;
static int family;

static struct strip_use show_as_wide(const struct strip *s, float width, struct point mouse, const struct panel_use *use, struct seen *seen)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { seen, react, tip, ease, mouse_in, wrote, glide, slide } };
	const struct rect r = { LEFT, TOP, LEFT + width, TOP + 48 };
	struct strip_use done;

	*seen = (struct seen){ .click = mouse, .use = use };
	done = strip_show(&p, r, s);
	check_panel(&p, r, PANEL_LETTERS);
	return done;
}

static struct strip_use show(const struct strip *s, struct point mouse, const struct panel_use *use, struct seen *seen)
{
	return show_as_wide(s, 1220, mouse, use, seen);
}

static uint32_t clicked(const struct strip *s, float x)
{
	struct seen seen;

	return show(s, (struct point){ x, TOP + 24.5f }, NULL, &seen).clicked;
}

static struct strip strip(void)
{
	return (struct strip){ .loops = { .automatic = true, .beats = "1/64", .beats_length = 4 }, .stems = true, .tips = true };
}

static void test_tabs(void)
{
	struct strip s = strip();
	struct seen seen;

	CHECK(show(&s, nowhere, NULL, &seen).clicked == STRIP_NOTHING);
	CHECK(strcmp(seen.written, "CUE/LOOP|GRID|A|B|C|D|E|F|G|H|MEMORY|AU|MA|1/64|STEMS|Q|") == 0);
	CHECK(seen.controls == 23 && strcmp(seen.tip, "Show Menu items") == 0);

	// What was clicked shows at once.
	CHECK(show(&s, (struct point){ 120, TOP + 40 }, NULL, &seen).clicked == STRIP_TAB_GRID);
	CHECK(strcmp(seen.written, "CUE/LOOP|GRID|") == 0 && seen.controls == 2);
	s.tab = STRIP_GRID;
	show(&s, nowhere, NULL, &seen);
	CHECK(seen.controls == 2);
	CHECK(show(&s, (struct point){ 120, TOP + 10 }, NULL, &seen).clicked == STRIP_TAB_CUE_LOOP);
	CHECK(seen.controls == 23);
	s.tab = STRIP_STEMS;
	show(&s, nowhere, NULL, &seen);
	CHECK(seen.controls == 2);

	s = strip();
	s.stems = false;
	s.tips = false;
	show(&s, nowhere, NULL, &seen);
	CHECK(seen.controls == 22 && seen.tip[0] == '\0' && !strstr(seen.written, "STEMS"));
}

static void test_pads(void)
{
	struct strip s = strip();
	struct panel_use use = { .hovered = true, .held = true };
	struct seen seen;

	s.stems = false;
	for (uint32_t i = 0; i < STRIP_PADS; i++) {
		const struct point at = { 421 + 33 * (float)i, TOP + 24 };
		const struct point corner = { at.x + 9.5f, at.y - 9.5f };

		// It is pressed, not clicked; and not again while it is held.
		CHECK(show(&s, at, NULL, &seen).pressed == i + 1 && show(&s, at, NULL, &seen).clicked == STRIP_NOTHING);
		CHECK(show(&s, at, &use, &seen).pressed == 0);
		CHECK(show(&s, corner, NULL, &seen).clicked == STRIP_NOTHING);
		s.pads[i] = (struct strip_pad){ color_rgb(0x28e214), true };
		CHECK(show(&s, corner, NULL, &seen).clicked == STRIP_CLEAR + i);
	}
	CHECK(seen.controls == 22 + STRIP_PADS);
}

static void test_buttons(void)
{
	static const struct {
		float x;
		uint32_t id;
	} always[] = {
		{ 726, STRIP_MEMORY }, { 771, STRIP_MEMORY_PREVIOUS }, { 796, STRIP_MEMORY_NEXT }, { 821, STRIP_MEMORY_DELETE },
		{ 879, STRIP_AUTO }, { 918, STRIP_MANUAL }, { 1165, STRIP_OPEN_STEMS }, { 1222, STRIP_QUANTIZE }, { 1259, STRIP_MENU },
		{ 690, STRIP_NOTHING }, { 1120, STRIP_NOTHING },
	};
	struct strip s = strip();
	struct seen seen;

	for (int i = 0; i < 2; i++) {
		s.loops.automatic = i == 0;
		for (size_t n = 0; n < sizeof(always) / sizeof(always[0]); n++)
			CHECK(clicked(&s, always[n].x) == always[n].id);
	}
	CHECK(clicked(&s, 960) == STRIP_IN && clicked(&s, 999) == STRIP_OUT && clicked(&s, 1055) == STRIP_RELOOP);
	show(&s, nowhere, NULL, &seen);
	CHECK(strstr(seen.written, "|IN|OUT|RELOOP/EXIT|") && !strstr(seen.written, "1/64"));
	for (uint32_t i = 0; i < 4; i++) {
		s.loops.moves = i;
		s.loops.blink = !s.loops.blink;
		s.loops.looping = !s.loops.looping;
		show(&s, nowhere, NULL, &seen);
	}
	s.loops.automatic = true;
	CHECK(clicked(&s, 952) == STRIP_SHORTER && clicked(&s, 980) == STRIP_LOOP && clicked(&s, 1027) == STRIP_SIZES);
	CHECK(clicked(&s, 1046) == STRIP_LONGER);
}

// The places move apart; the buttons stay as large.
static void test_wide(void)
{
	const struct strip s = strip();
	struct seen seen;

	CHECK(show_as_wide(&s, 1830, (struct point){ LEFT + 1.5f * (1259.5f - 80) + 10, TOP + 24 }, NULL, &seen).clicked == STRIP_MENU);
	CHECK(show_as_wide(&s, 1830, (struct point){ LEFT + 1.5f * (1259.5f - 80) + 11, TOP + 24 }, NULL, &seen).clicked == STRIP_NOTHING);
	CHECK(show_as_wide(&s, 1830, (struct point){ LEFT + 1.5f * (421 - 80) - 13, TOP + 24 }, NULL, &seen).pressed == 1);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_strip: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_tabs();
	test_pads();
	test_buttons();
	test_wide();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "strip: all ok");
	return failures ? 1 : 0;
}
