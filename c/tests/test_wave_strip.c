// What is over the waveforms of PERFORMANCE: places, texts, and what the mouse does. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/wave_strip.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct panel fresh(float x, float y)
{
	s = (struct seen){ .click = { x, y } };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

#define T(s) { s, sizeof(s) - 1 }

static uint32_t strip_at(const struct wave_strip *w, struct rect area, float x, float y)
{
	struct panel p = fresh(area.x0 + x, area.y0 + y);
	const uint32_t clicked = wave_strip_show(&p, area, w);

	check_panel(&p, wave_strip_place(area, w->across, w->open), PANEL_LETTERS);
	return clicked;
}

static void test_left(void)
{
	const struct rect area = { 10, 20, 1500, 158 };
	struct wave_strip w = { .open = true, .pair = true, .tips = true };

	CHECK(strip_at(&w, area, 11, 7) == WAVE_PREVIOUS && strip_at(&w, area, 11, 131) == WAVE_NEXT && strip_at(&w, area, 27, 69) == WAVE_FOLD);
	CHECK(strip_at(&w, area, 11, 44) == WAVE_ZOOM_IN && strip_at(&w, area, 11, 69) == WAVE_ZOOM_BACK && strip_at(&w, area, 11, 94) == WAVE_ZOOM_OUT);
	CHECK(strip_at(&w, area, 11, 25) == WAVE_NOTHING && strip_at(&w, area, 60, 69) == WAVE_NOTHING && strcmp(s.written, "RST|") == 0);
	w.page = 1;
	CHECK(strip_at(&w, area, 11, 54) == WAVE_MATCH && strip_at(&w, area, 11, 84) == WAVE_CUT && !s.written[0]);
	// With four decks there is only one button, in the middle.
	w.pair = false;
	CHECK(strip_at(&w, area, 11, 69) == WAVE_CUT && strip_at(&w, area, 11, 48) == WAVE_NOTHING);
	w.page = 2;
	CHECK(strip_at(&w, area, 11, 69) == WAVE_DRUMS && strncmp(s.tip, "DRUM CAPTURE", 12) == 0);
	w.drums = true;
	CHECK(strip_at(&w, area, 11, 69) == WAVE_NOTHING);
	w.open = false;
	CHECK(strip_at(&w, area, 5, 69) == WAVE_FOLD && s.controls == 1 && strcmp(s.tip, "Show") == 0);
	CHECK(strip_at(&w, area, 11, 7) == WAVE_NOTHING);
	w.tips = false;
	strip_at(&w, area, 5, 69);
	CHECK(!s.tip[0]);
}

static void test_top(void)
{
	const struct rect area = { 10, 20, 264, 400 };
	struct wave_strip w = { .across = true, .open = true, .pair = true };

	CHECK(strip_at(&w, area, 7, 9) == WAVE_PREVIOUS && strip_at(&w, area, 247, 9) == WAVE_NEXT && strip_at(&w, area, 127, 24) == WAVE_FOLD);
	CHECK(strip_at(&w, area, 94, 9) == WAVE_ZOOM_IN && strip_at(&w, area, 127, 9) == WAVE_ZOOM_BACK && strip_at(&w, area, 160, 9) == WAVE_ZOOM_OUT);
	w.page = 1;
	CHECK(strip_at(&w, area, 110, 9) == WAVE_MATCH && strip_at(&w, area, 144, 9) == WAVE_CUT);
	w.open = false;
	CHECK(strip_at(&w, area, 127, 5) == WAVE_FOLD && strip_at(&w, area, 94, 9) == WAVE_NOTHING);
}

static void test_decks(void)
{
	const struct wave_letter letters[] = { { 200, 'A', { 0, 255, 0, 255 } }, { 4, 'B', { 0, 255, 0, 255 } }, { 14, 'C', { 0, 255, 0, 255 } } };
	const struct wave_deck decks[4] = { { 3, true, T("1.1Bars") }, { 1, true, T("2.1Bars") }, { 2, false, T("") }, { 4, false, T("4.1Bars") } };
	const struct rect wide = { 10, 20, 1500, 218 };
	const struct rect high = { 10, 20, 264, 400 };
	struct panel p = fresh(0, 0);

	wave_lane_show(&p, (struct rect){ 10, 20, 500, 90 }, letters, 3, (struct fx_text)T("-1.2Bars"));
	check_panel(&p, wide, PANEL_LETTERS);
	CHECK(strcmp(s.written, "A|C|-1.2Bars|") == 0);
	p = fresh(0, 0);
	wave_numbers_show(&p, wide, decks);
	check_panel(&p, wide, PANEL_LETTERS);
	CHECK(strcmp(s.written, "3|3|1|1|2|2|4|4|") == 0);
	p = fresh(0, 0);
	wave_columns_show(&p, high, decks, 4);
	check_panel(&p, high, PANEL_LETTERS);
	CHECK(strstr(s.written, "4.1Bars|3|4|"));
	p = fresh(0, 0);
	wave_columns_show(&p, high, decks, 2);
	check_panel(&p, high, PANEL_LETTERS);
	CHECK(strcmp(s.written, "1.1Bars|2.1Bars|") == 0);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_wave_strip: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_left();
	test_top();
	test_decks();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "wave strip: all ok");
	return failures ? 1 : 0;
}
