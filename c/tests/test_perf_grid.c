// The tab GRID of a deck in PERFORMANCE: its texts and places, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/perf_grid.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

// The buttons that are there in each layout, by their middles.
static const struct {
	uint32_t id;
	float x;
	float y;
} buttons[] = {
	{ PERF_GRID_FIRST_BAR, 30, 38 }, { PERF_GRID_PLAY, 30, 100 }, { PERF_GRID_CENTER, 85, 38 }, { PERF_GRID_TAP, 85, 100 },
	{ PERF_GRID_LEFT_FAST, 140, 38 }, { PERF_GRID_LEFT, 195, 38 }, { PERF_GRID_RIGHT, 250, 38 }, { PERF_GRID_RIGHT_FAST, 305, 38 },
	{ PERF_GRID_SHRINK_FAST, 140, 69 }, { PERF_GRID_SHRINK, 195, 69 }, { PERF_GRID_EXPAND, 250, 69 }, { PERF_GRID_EXPAND_FAST, 305, 69 },
	{ PERF_GRID_DOUBLE, 140, 100 }, { PERF_GRID_HALVE, 195, 100 }, { PERF_GRID_PARTIAL, 305, 100 },
	{ PERF_GRID_UNDO, 348, 38 }, { PERF_GRID_REDO, 374, 38 }, { PERF_GRID_LOCK, 361, 69 }, { PERF_GRID_METRONOME, 348, 100 },
	{ PERF_GRID_VOLUME, 374, 100 },
};

static struct perf_grid_use show(const struct perf_grid *g, float w, float x, float y, struct panel_use *use)
{
	const struct rect r = { 100, 50, 100 + w, 250 };
	struct perf_grid_use used;

	s = (struct seen){ .click = { 100 + x, 50 + y }, .use = use };
	for (int i = 0; i < 2; i++) {
		struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
		const struct perf_grid_use now = i ? perf_grid_show(&p, r, g) : perf_grid_begin(&p, r, g);

		check_panel(&p, r, PANEL_LETTERS);
		if (i == 0 || now.clicked)
			used = now;
	}
	return used;
}

static uint32_t click(const struct perf_grid *g, float w, float x, float y)
{
	return show(g, w, x, y, NULL).clicked;
}

static struct perf_grid some(void)
{
	return (struct perf_grid){ .loaded = true, .beats = true, .can_undo = true, .can_redo = true, .gain = 0.5f, .gain_rest = 0.6f,
		.volume = 2, .phrase = "Intro", .phrase_length = 5, .phrases_edited = true, .tips = true };
}

static void test_buttons(void)
{
	const struct perf_grid g = some();
	struct perf_grid empty = { .volume = 1, .tips = true };

	for (size_t i = 0; i < sizeof(buttons) / sizeof(buttons[0]); i++) {
		const uint32_t id = buttons[i].id;

		CHECK(click(&g, 520, buttons[i].x, buttons[i].y) == id);
		CHECK(strcmp(s.written, "GRID EDIT|Set|A-GAIN|TAP|" "2|1|2|" "PHRASE EDIT|CUT|Intro|CLEAR|") == 0);
		CHECK(click(&empty, 520, buttons[i].x, buttons[i].y) == (id == PERF_GRID_VOLUME || id == PERF_GRID_PLAY ? id : PERF_GRID_NOTHING));
	}
	CHECK(click(&g, 520, 250, 100) == PERF_GRID_NOTHING && click(&g, 520, 112, 38) == PERF_GRID_NOTHING);
}

// What cannot be used in some states.
static void test_states(void)
{
	struct perf_grid g = some();

	g.partial = true;
	CHECK(click(&g, 520, 250, 100) == PERF_GRID_WHOLE && click(&g, 520, 305, 100) == PERF_GRID_NOTHING);
	g.locked = true;
	CHECK(click(&g, 520, 30, 38) == PERF_GRID_NOTHING && click(&g, 520, 195, 69) == PERF_GRID_NOTHING && click(&g, 520, 361, 69) == PERF_GRID_LOCK);
	g.locked = g.beats = false;
	CHECK(click(&g, 520, 30, 38) == PERF_GRID_NOTHING && click(&g, 520, 85, 38) == PERF_GRID_CENTER);
}

static void test_phrases(void)
{
	struct perf_grid g = some();

	CHECK(click(&g, 520, 434, 38) == PERF_GRID_CUT && click(&g, 520, 441, 69) == PERF_GRID_PHRASE && click(&g, 520, 434, 100) == PERF_GRID_CLEAR);
	// All of it is there in a narrow deck too.
	CHECK(click(&g, 238, 217, 38) == PERF_GRID_CUT && click(&g, 238, 220.5f, 69) == PERF_GRID_PHRASE && click(&g, 238, 187, 100) == PERF_GRID_VOLUME);
	g.below = true;
	CHECK(click(&g, 462, 30, 168) == PERF_GRID_CUT && click(&g, 462, 92, 168) == PERF_GRID_PHRASE && click(&g, 462, 154, 168) == PERF_GRID_CLEAR);
	g.from = (struct point){ 6, -5 };
	CHECK(click(&g, 462, 9, 151) == PERF_GRID_NOTHING && click(&g, 462, 12, 151) == PERF_GRID_CUT);
	CHECK(perf_grid_bpm((struct rect){ 0, 0, 500, 200 }, &g).x0 == 66 && perf_grid_bpm((struct rect){ 0, 0, 500, 200 }, &g).y0 == 51);
}

static void test_gain(void)
{
	struct perf_grid g = some();
	struct panel_use pulled = { .hovered = true, .dragged = true, .moved = { 0, -15 } };
	struct panel_use back = { .hovered = true, .double_clicked = true };
	struct perf_grid_use used = show(&g, 520, 30, 70, &pulled);

	CHECK(used.turned && used.gain > 0.59f && used.gain < 0.61f);
	used = show(&g, 520, 30, 70, &back);
	CHECK(used.turned && used.gain == g.gain_rest);
	CHECK(!show(&g, 520, 85, 38, &pulled).turned);
	g.loaded = false;
	CHECK(!show(&g, 520, 30, 70, &pulled).turned);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_perf_grid: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_buttons();
	test_states();
	test_phrases();
	test_gain();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "perf_grid: all ok");
	return failures ? 1 : 0;
}
