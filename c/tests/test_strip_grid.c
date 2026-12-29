// What the tab GRID shows in the strip below the waveform: its texts and controls, and what the mouse does. Its argument
// is a font.

#include <string.h>

#include "../ui/strip.h"
#include "../ui/strip_grid.h"
#include "fake_panel.h"

// As wide as rekordbox's, so x is that of its grid.
static const struct rect area = { 80, 236, 1300, 284 };
static const struct point nowhere = { -1, -1 };

static struct text *text;
static int family;

// Shows both parts, and gives what was clicked.
static uint32_t show(const struct strip_grid *g, struct point mouse, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t first, rest;

	*s = (struct seen){ .click = mouse };
	first = strip_grid_begin(&p, area, g);
	CHECK(s->controls == 1);
	rest = strip_grid_show(&p, area, g);
	check_panel(&p, area, PANEL_LETTERS);
	CHECK(first == 0 || rest == 0);
	return first ? first : rest;
}

static uint32_t clicked(const struct strip_grid *g, float x)
{
	struct seen s;

	return show(g, (struct point){ x, area.y0 + 24.5f }, &s);
}

static struct strip_grid grid(void)
{
	return (struct strip_grid){ .loaded = true, .volume = 2, .phrase = "Chorus", .phrase_length = 6, .phrases_edited = true, .tips = true };
}

static void test_texts(void)
{
	struct strip_grid g = grid();
	struct seen s;

	CHECK(show(&g, nowhere, &s) == 0);
	CHECK(strcmp(s.written, "GRID EDIT|TAP|2|1|2|PHRASE EDIT|CUT|Chorus|CLEAR|Q|") == 0);
	CHECK(s.controls == 20 && strcmp(s.tip, "Show Menu items") == 0);
	g = (struct strip_grid){ .volume = 9 };
	show(&g, nowhere, &s);
	CHECK(strcmp(s.written, "GRID EDIT|TAP|2|1|2|PHRASE EDIT|CUT|CLEAR|Q|") == 0);
	CHECK(s.controls == 20 && s.tip[0] == '\0');

	// A name that is too long does not run into the arrow.
	g = grid();
	g.phrase = "A phrase with a long name";
	g.phrase_length = strlen(g.phrase);
	show(&g, nowhere, &s);
	CHECK(strstr(s.written, "…|") && !strstr(s.written, "name"));
}

static void test_clicks(void)
{
	static const struct {
		float x;
		uint32_t id;
	} buttons[] = {
		{ 185, STRIP_GRID_FIRST_BEAT }, { 232, 0 }, { 274, STRIP_GRID_TAP }, { 308, STRIP_GRID_LEFT }, { 337, STRIP_GRID_RIGHT },
		{ 371, STRIP_GRID_EXPAND }, { 400, STRIP_GRID_SHRINK }, { 434, STRIP_GRID_DOUBLE }, { 463, STRIP_GRID_HALVE },
		{ 497, STRIP_GRID_WHOLE }, { 526, STRIP_GRID_PARTIAL }, { 560, STRIP_GRID_UNDO }, { 589, STRIP_GRID_REDO },
		{ 617, STRIP_GRID_METRONOME }, { 646, STRIP_GRID_VOLUME }, { 675, STRIP_GRID_LOCK }, { 780, 0 }, { 905, STRIP_GRID_CUT },
		{ 980, STRIP_GRID_PHRASE }, { 1055, STRIP_GRID_CLEAR }, { 1222, STRIP_QUANTIZE }, { 1259, STRIP_MENU },
	};
	struct strip_grid g = grid();

	for (size_t i = 0; i < sizeof(buttons) / sizeof(buttons[0]); i++)
		CHECK(clicked(&g, buttons[i].x) == buttons[i].id);

	// What is not possible now is not told.
	g.phrase = NULL;
	g.phrases_edited = false;
	CHECK(clicked(&g, 905) == 0 && clicked(&g, 1055) == 0);
	g.partial = true;
	CHECK(clicked(&g, 185) == 0);
	g.partial = false;
	g.locked = true;
	CHECK(clicked(&g, 185) == 0 && clicked(&g, 675) == STRIP_GRID_LOCK);
}

static void test_bpm(void)
{
	const struct rect r = strip_grid_bpm(area);

	CHECK(r.x0 == 207 && r.x1 == 257 && r.y0 == area.y0 + 12 && r.y1 == area.y0 + 36);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_strip_grid: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_clicks();
	test_bpm();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "strip_grid: all ok");
	return failures ? 1 : 0;
}
