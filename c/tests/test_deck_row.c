// The row of buttons of one of two decks: its texts, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/deck_row.h"
#include "fake_panel.h"

static const struct rect area = { 100, 50, 1300, 76 };

static struct text *text;
static int family;

// `x` is from the left, or below 0 from the right.
static uint32_t show(const struct deck_row *d, float x, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t clicked;

	*s = (struct seen){ .click = { (x < 0 ? area.x1 : area.x0) + x, area.y0 + 13 } };
	clicked = deck_row_show(&p, area, d);
	check_panel(&p, area, PANEL_LETTERS);
	return clicked;
}

static struct deck_row row(void)
{
	return (struct deck_row){ .loaded = true, .loops = { .automatic = true, .beats = "1/64", .beats_length = 4 }, .bpm = 127.996, .tips = true };
}

static void test_texts(void)
{
	struct deck_row d = row();
	struct seen s;

	CHECK(show(&d, 1, &s) == DECK_ROW_NOTHING);
	CHECK(strcmp(s.written, "MEMORY|AU|MA|1/64|128.00|MT|RST|Q|") == 0 && s.controls == 18 && strcmp(s.tip, "Quantize ON/OFF") == 0);
	d.typing = true;
	show(&d, 1, &s);
	CHECK(strcmp(s.written, "MEMORY|AU|MA|1/64|MT|RST|Q|") == 0 && s.controls == 17);
	d.typing = false;
	d.loops.automatic = false;
	d.bpm = 0;
	show(&d, 1, &s);
	CHECK(strcmp(s.written, "MEMORY|AU|MA|IN|OUT|RELOOP/EXIT|MT|RST|Q|") == 0 && s.controls == 17);
	d.bpm = 120;
	d.loaded = false;
	d.tips = false;
	show(&d, 1, &s);
	CHECK(!strstr(s.written, "120") && s.controls == 17 && s.tip[0] == '\0');
}

static void test_clicks(void)
{
	static const struct {
		float x;
		uint32_t id;
	} always[] = {
		{ 25, DECK_ROW_GRID_LEFT }, { 64, DECK_ROW_GRID_HERE }, { 103, DECK_ROW_GRID_RIGHT }, { 180, DECK_ROW_MEMORY },
		{ 260, DECK_ROW_AUTO }, { 305, DECK_ROW_MANUAL }, { 488, DECK_ROW_SLOWER }, { 540, DECK_ROW_TEMPO }, { 590, DECK_ROW_FASTER },
		{ 650, DECK_ROW_BEND_DOWN }, { 695, DECK_ROW_BEND_UP }, { -163, DECK_ROW_MASTER_TEMPO }, { -99, DECK_ROW_RESET },
		{ -25, DECK_ROW_QUANTIZE }, { 230, DECK_ROW_NOTHING }, { 460, DECK_ROW_NOTHING }, { -2, DECK_ROW_NOTHING },
	};
	struct deck_row d = row();
	struct seen s;

	for (int i = 0; i < 2; i++) {
		d.loops.automatic = i > 0;
		for (size_t n = 0; n < sizeof(always) / sizeof(always[0]); n++)
			CHECK(show(&d, always[n].x, &s) == always[n].id);
	}
	CHECK(show(&d, 345, &s) == DECK_ROW_LOOPS + LOOPS_SHORTER && show(&d, 380, &s) == DECK_ROW_LOOPS + LOOPS_LOOP);
	CHECK(show(&d, 418, &s) == DECK_ROW_LOOPS + LOOPS_SIZES && show(&d, 439, &s) == DECK_ROW_LOOPS + LOOPS_LONGER);
	d.loops.automatic = false;
	CHECK(show(&d, 348, &s) == DECK_ROW_LOOPS + LOOPS_IN && show(&d, 376, &s) == DECK_ROW_LOOPS + LOOPS_OUT);
	CHECK(show(&d, 420, &s) == DECK_ROW_LOOPS + LOOPS_RELOOP);
}

static void test_field(void)
{
	const struct rect f = deck_row_field(area);

	CHECK(f.x0 == area.x0 + 507 && f.x1 == area.x0 + 572 && f.y0 == area.y0 + 4 && f.y1 == area.y0 + 22);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_deck_row: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_field();
	test_clicks();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "deck row: all ok");
	return failures ? 1 : 0;
}
