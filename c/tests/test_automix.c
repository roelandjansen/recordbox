// The Automix playlist: places, texts, and what the mouse does. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/automix.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct panel new_panel(float x, float y)
{
	s = (struct seen){ .click = { x, y } };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

static uint32_t used(const struct automix *m, float width, float x, float y)
{
	const struct rect r = { 10, 20, 10 + width, 320 };
	struct panel p = new_panel(r.x0 + x, r.y0 + y);
	const uint32_t clicked = automix_show(&p, r, m);

	check_panel(&p, r, PANEL_LETTERS);
	return clicked;
}

#define T(s) { s, sizeof(s) - 1 }

static void test_top(void)
{
	struct automix m = { .tips = true };
	const struct rect place = automix_place((struct rect){ 10, 20, 610, 320 });

	CHECK(fabsf(place.y0 - 63.5f) < 0.01f && fabsf(place.x1 - 610) < 0.01f && fabsf(place.y1 - 320) < 0.01f);
	CHECK(used(&m, 600, 443, 13) == AUTOMIX_START);
	CHECK(used(&m, 600, 502, 13) == AUTOMIX_CLEAR && strcmp(s.tip, "Change Automix settings") == 0);
	CHECK(used(&m, 600, 542, 13) == AUTOMIX_SAVE && used(&m, 600, 582, 13) == AUTOMIX_SETTINGS);
	CHECK(used(&m, 600, 300, 100) == AUTOMIX_NOTHING);
	CHECK(strstr(s.written, "Automix (0 Tracks) |#|Track Title|Artist|BPM|Time|Key|Drag and drop"));
	m.count = 1;
	used(&m, 600, 0, 200);
	CHECK(strstr(s.written, "Automix (1 Track) |") && !strstr(s.written, "Drag"));
	// The title is cut off, and the buttons stay after it.
	m.count = 1000;
	used(&m, 260, 0, 200);
	CHECK(strstr(s.written, "…|") && !strstr(s.written, "Tracks"));
}

static void test_rows(void)
{
	struct automix_row rows[100] = {
		{ .number = 7, .title = T("A title"), .artist = T("Somebody"), .bpm = T("128.00"), .time = T("03:20"), .key = T("Am") },
		{ .number = 8, .deck = 2, .plays = true, .selected = true, .title = T("A title that is much too long for the room that it has in such a pane"), .bpm = T("128.00") },
	};
	struct automix_rows m = { rows, 2, 15, PANEL_FONT, 10.5f };
	const struct rect r = { 10, 20, 410, 320 };
	struct panel p = new_panel(20, 40);

	automix_rows_show(&p, r, &m);
	CHECK(s.controls == 2);
	CHECK(strncmp(s.written, "7|A title|Somebody|128.00|03:20|Am|8|A title that", 49) == 0);
	CHECK(strstr(s.written, "…|128.00|2|") && !strstr(s.written, "pane"));
	// Many need no more parts than two.
	CHECK(p.part_count <= 2);
	check_panel(&p, r, PANEL_LETTERS);
	for (uint32_t i = 0; i < 100; i++)
		rows[i] = (struct automix_row){ .number = i + 1, .deck = i % 3, .selected = i % 2, .title = T("A"), .key = T("C") };
	m.count = 100;
	p = new_panel(0, 0);
	automix_rows_show(&p, (struct rect){ 10, 20, 410, 1520 }, &m);
	CHECK(p.part_count <= 2);
	check_panel(&p, (struct rect){ 10, 20, 410, 1520 }, PANEL_LETTERS);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_automix: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_top();
	test_rows();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "automix: all ok");
	return failures ? 1 : 0;
}
