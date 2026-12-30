// GROOVE CIRCUIT and DRUM CAPTURE: places, texts, and what the mouse does. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/groove.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct panel fresh(float x, float y, struct panel_use *use)
{
	s = (struct seen){ .click = { x, y }, .use = use };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

#define T(s) { s, sizeof(s) - 1 }

static const uint8_t WAVE[4] = { 0, 100, 255, 30 };

static struct groove some(void)
{
	const struct groove_slot loop = { .ready = true, .level = -120, .name = T("Kick"), .bpm = 124.4f, .beats = 16, .wave = WAVE, .wave_length = 4, .gain = 50, .shown = T("0.0") };

	return (struct groove){ .slots = { loop, loop, { .level = -120, .gain = 50 }, loop }, .gain = 50, .effect = T("VINYL BRAKE"), .length = T("1/2"), .names = true, .tips = true };
}

// At x and y of the panel, whose left edge is 1 further than that of the place.
static struct groove_use groove_at(struct groove *g, float w, float x, float y, struct panel_use *use)
{
	const struct rect r = { 10, 20, 10 + w, 20 + GROOVE_HEIGHT };
	struct panel p = fresh(11 + x, 21 + y, use);
	const struct groove_use used = groove_show(&p, r, g);

	check_panel(&p, r, PANEL_LETTERS);
	return used;
}

// 600 inside: a slot is 125 wide, and one of the three gaps of the lower row 74.
#define W 602

static void test_buttons(void)
{
	const struct { float x; uint32_t id; } below[] = { { 40, GROOVE_SINGLE }, { 102, GROOVE_MULTI }, { 340, GROOVE_LOAD }, { 363, GROOVE_SAVE },
		{ 528, GROOVE_EFFECT_LIST }, { 551, GROOVE_SHORTER }, { 583, GROOVE_LONGER }, { 480, GROOVE_NOTHING }, { 200, GROOVE_NOTHING } };
	struct panel_use hold = { .hovered = true, .held = true };
	struct groove g = some();
	struct rect r;

	CHECK(groove_at(&g, W, 19, 13, NULL).clicked == GROOVE_BANK && groove_at(&g, W, 39, 13, NULL).clicked == GROOVE_BANK + 1);
	for (size_t i = 0; i < sizeof(below) / sizeof(below[0]); i++)
		CHECK(groove_at(&g, W, below[i].x, 39, NULL).clicked == below[i].id && !groove_at(&g, W, below[i].x, 39, NULL).open);
	CHECK(strcmp(s.written, "A|B|Kick|Kick|Kick|SINGLE|MULTI|GAIN|VINYL BRAKE|1/2|") == 0);
	CHECK(groove_at(&g, W, 480, 39, &hold).held && !groove_at(&g, W, 528, 39, &hold).held);
	r = groove_slot_place((struct rect){ 10, 20, 10 + W, 73 }, 1);
	CHECK(r.x0 == 11 + 58 + 135 && r.x1 - r.x0 == 125 && r.y0 == 25 && r.y1 == 43);
}

static void test_slots(void)
{
	struct groove g = some();
	struct groove_use used = groove_at(&g, W, 58 + 16, 13, NULL);

	CHECK(used.clicked == GROOVE_PLAY && used.open == 1);
	CHECK(strcmp(s.written, "A|B|124|16|Kick|Kick|SINGLE|MULTI|GAIN|VINYL BRAKE|1/2|") == 0);
	CHECK(groove_at(&g, W, 58 + 135 + 38, 13, NULL).clicked == GROOVE_EJECT + 1);
	// Between them, and in an empty one, nothing is to click.
	CHECK(groove_at(&g, W, 58 + 110, 13, NULL).clicked == GROOVE_NOTHING && strstr(s.tip, "Beat Up"));
	used = groove_at(&g, W, 58 + 270 + 16, 13, NULL);
	CHECK(used.clicked == GROOVE_NOTHING && used.open == 3);
	// While a track is dragged over them they stay as they are.
	g.loading = true;
	used = groove_at(&g, W, 58 + 16, 13, NULL);
	CHECK(used.clicked == GROOVE_NOTHING && !used.open);
	g.loading = false;
	g.capturing = true;
	for (uint32_t i = 0; i < GROOVE_SLOTS; i++) {
		used = groove_at(&g, W, 58 + 135 * (float)i + 16, 13, NULL);
		CHECK(used.clicked == GROOVE_SLOT + i && !used.open);
	}
}

// However narrow the window is, what a slot shows is not over each other.
static void test_narrow(void)
{
	struct groove g = some();

	for (float w = 379; w < 900; w += 7) {
		const float slot = groove_slot_place((struct rect){ 0, 0, w, 53 }, 0).x1 - 59;

		groove_at(&g, w, 58 + 16, 13, NULL);
		CHECK((strstr(s.written, "|124|16|") != NULL) == (slot >= 99));
		for (int i = 0; i < 16; i++) {
			g.slots[i % 4].playing = i & 4;
			g.slots[i % 4].played = 0.7f;
			g.slots[i % 4].level = -2 + (float)(i & 3);
			g.catching = i & 8;
			groove_at(&g, w, 58 + 60, i & 2 ? 13 : 45, NULL);
		}
		g.catching = false;
	}
}

static void test_knobs(void)
{
	struct panel_use drag = { .dragged = true, .moved = { 0, -1 } };
	struct panel_use twice = { .double_clicked = true };
	struct panel_use done = { .let_go = true };
	struct groove g = some();
	struct groove_use used;

	// Two points are not quite a step and a half; nothing of them is lost.
	for (int i = 0; i < 30; i++)
		used = groove_at(&g, W, 74 + 174, 39, &drag);
	CHECK(g.gain == 70 && used.turned == GROOVE_NOTHING + GROOVE_GAIN);
	groove_at(&g, W, 200, 39, NULL);
	CHECK(g.rest == 0);
	drag.fine = true;
	for (int i = 0; i < 30; i++)
		groove_at(&g, W, 74 + 174, 39, &drag);
	CHECK(g.gain == 72);
	CHECK(groove_at(&g, W, 74 + 174, 39, &twice).turned == GROOVE_GAIN && g.gain == 50);
	// That of a slot, which has to have a loop.
	drag = (struct panel_use){ .dragged = true, .moved = { 0, 300 } };
	CHECK(groove_at(&g, W, 58 + 135 + 67, 13, &drag).turned == GROOVE_SLOT_GAIN + 1 && g.slots[1].gain == 0 && g.gain == 50);
	CHECK(groove_at(&g, W, 58 + 135 + 67, 13, &done).settled == GROOVE_SLOT_GAIN + 1);
	CHECK(groove_at(&g, W, 58 + 135 + 67, 39, NULL).settled == GROOVE_NOTHING);
}

static uint32_t capture_at(const struct drum_capture *d, float h, float y)
{
	const struct rect r = { 10, 20, 32, 20 + h };
	struct panel p = fresh(21, 20 + y, NULL);
	const uint32_t clicked = drum_capture_show(&p, r, d);

	check_panel(&p, r, PANEL_LETTERS);
	return clicked;
}

static void test_capture(void)
{
	struct drum_capture d = { .decks = 2, .on = 1, .beats = 32, .tips = true };

	CHECK(capture_at(&d, 156, 39) == DRUM_CAPTURE_DECK && capture_at(&d, 156, 117) == DRUM_CAPTURE_DECK + 1);
	CHECK(capture_at(&d, 156, 78) == DRUM_CAPTURE_LENGTH && capture_at(&d, 156, 60) == 0);
	CHECK(strcmp(s.written, "32|") == 0);
	d.decks = 4;
	for (uint32_t i = 0; i < 4; i++)
		CHECK(capture_at(&d, 240, 30 + 60 * (float)i) == DRUM_CAPTURE_DECK + i);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_groove: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_buttons();
	test_slots();
	test_narrow();
	test_knobs();
	test_capture();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "groove circuit: all ok");
	return failures ? 1 : 0;
}
