// The box for loops and the platter: their texts and places, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/platter.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct panel begin(struct point click)
{
	s = (struct seen){ .click = { 100 + click.x, 50 + click.y } };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

static uint32_t loops(const struct loop_box *b, float x, float y)
{
	const struct rect r = { 100, 50, 168, 137 };
	struct panel p = begin((struct point){ x, y });
	const uint32_t clicked = loop_box_show(&p, r, b);

	check_panel(&p, r, PANEL_LETTERS);
	return clicked;
}

static void test_loops(void)
{
	struct loop_box b = { .beats = "1/64", .beats_length = 4 };

	CHECK(loops(&b, 34, 16) == LOOP_BOX_SIZE && strcmp(s.written, "1/64|AU|MA|") == 0 && strcmp(s.tip, "Loops with IN and OUT") == 0);
	CHECK(loops(&b, 16, 50) == LOOP_BOX_HALVE && loops(&b, 51, 50) == LOOP_BOX_DOUBLE);
	CHECK(loops(&b, 16, 78) == LOOP_BOX_AUTO && loops(&b, 51, 78) == LOOP_BOX_MANUAL && loops(&b, 34, 32.8f) == LOOP_BOX_NOTHING);
	b.manual = true;
	CHECK(loops(&b, 34, 16) == LOOP_BOX_RELOOP && strcmp(s.written, "RELOOP|IN|OUT|AU|MA|") == 0);
	b.looping = true;
	CHECK(loops(&b, 16, 50) == LOOP_BOX_IN && loops(&b, 51, 50) == LOOP_BOX_OUT && strcmp(s.written, "EXIT|IN|OUT|AU|MA|") == 0);
}

static struct platter_use platter(enum platter_size size, const struct platter *t, struct point at)
{
	static const struct point sizes[] = { { 200, 126 }, { 188, 112 }, { 222, 178 } };
	const struct rect r = { 100, 50, 100 + sizes[size].x, 50 + sizes[size].y };
	struct panel p = begin(at);
	const struct platter_use used = platter_show(&p, r, size, t);

	check_panel(&p, r, PANEL_LETTERS);
	return used;
}

static void test_platter(enum platter_size size)
{
	const struct platter_places at = platter_find(size);
	const float signs = size == PLATTER_COLUMNS ? 34 : 25;
	struct platter t = { .loaded = true, .ready = true, .angle = 20, .cue_angle = 200, .next = 359, .next_color = color_rgb(0x28e214), .range = 10 };

	t.bpm = 127.996;
	t.percent = -4.56;
	CHECK(platter(size, &t, at.play).clicked == PLATTER_PLAY && strcmp(s.written, "INT|CUE|128|.00|-4.5%|±10|SLIP|Q|MT|") == 0);
	CHECK(platter(size, &t, at.range).clicked == PLATTER_RANGE && platter(size, &t, at.slip).clicked == PLATTER_SLIP);
	CHECK(platter(size, &t, at.quantize).clicked == PLATTER_QUANTIZE && platter(size, &t, at.master_tempo).clicked == PLATTER_MASTER_TEMPO);
	CHECK(platter(size, &t, at.cue).cue_pressed && !platter(size, &t, at.play).cue_pressed && platter(size, &t, at.cue).clicked == PLATTER_NOTHING);
	CHECK(platter(size, &t, (struct point){ at.middle.x - 11, at.middle.y + signs }).clicked == PLATTER_SLOWER && s.controls == 13);
	CHECK(platter(size, &t, (struct point){ at.middle.x + 11, at.middle.y + signs }).clicked == PLATTER_FASTER);
	CHECK(platter(size, &t, (struct point){ at.middle.x - 1, at.middle.y + signs }).clicked == PLATTER_RESET && strcmp(s.tip, "Master Tempo") == 0);
	t.range = 100;
	t.follows = true;
	platter(size, &t, at.play);
	CHECK(strstr(s.written, "|WIDE|") && s.controls == 9);
	t.loaded = t.ready = false;
	t.next = 0;
	platter(size, &t, at.middle);
	CHECK(strstr(s.written, "|00|.00|") && strstr(s.written, "|± 0|") && s.controls == 8);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_platter: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_loops();
	for (int i = PLATTER_ROWS; i <= PLATTER_COLUMNS; i++)
		test_platter((enum platter_size)i);
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "platter: all ok");
	return failures ? 1 : 0;
}
