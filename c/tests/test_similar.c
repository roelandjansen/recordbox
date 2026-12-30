// Related Tracks and Track Suggestion: texts, and what the mouse does. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/similar.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct panel new_panel(float x, float y)
{
	s = (struct seen){ .click = { x, y } };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

#define T(s) { s, sizeof(s) - 1 }

static uint32_t used(const struct similar *m, float x, float y)
{
	const struct rect r = { 10, 20, 344, 420 };
	struct panel p = new_panel(r.x0 + x, r.y0 + y);
	const uint32_t clicked = similar_show(&p, r, m);

	check_panel(&p, r, PANEL_LETTERS);
	return clicked;
}

static void test_top(void)
{
	struct similar m = { .tips = true, .name = T("Matching"), .what = T("Which list"), .track = T(": One"), .target = T("Collection"), .shows = T("Auto") };
	const struct rect place = similar_place((struct rect){ 10, 20, 344, 420 });

	CHECK(fabsf(place.y0 - 100) < 0.01f && fabsf(place.y1 - 420) < 0.01f);
	CHECK(used(&m, 100, 13) == SIMILAR_LIST);
	CHECK(strcmp(s.written, "Matching|LIST|MASTER|A|: One|Collection|Auto|") == 0);
	CHECK(used(&m, 309, 13) == SIMILAR_CRITERIA);
	CHECK(used(&m, 40, 40) == SIMILAR_SOURCE && used(&m, 100, 40) == SIMILAR_SOURCE + SIMILAR_FROM_MASTER);
	CHECK(used(&m, 150, 40) == SIMILAR_SOURCE + SIMILAR_FROM_A && used(&m, 172, 40) == SIMILAR_NOTHING);
	CHECK(used(&m, 60, 67) == SIMILAR_TARGET && used(&m, 200, 67) == SIMILAR_SHOWS && used(&m, 200, 200) == SIMILAR_NOTHING);
	m.two = m.suggestion = true;
	CHECK(used(&m, 172, 40) == SIMILAR_SOURCE + SIMILAR_FROM_B);
	CHECK(used(&m, 309, 13) == SIMILAR_NOTHING);
	m.track = (struct fx_text)T(": A name that is too long for all of the room for a track");
	m.target = (struct fx_text)T("A playlist with a very long name for so little room");
	used(&m, 0, 200);
	CHECK(!strstr(s.written, "track|") && !strstr(s.written, "room"));
}

static void test_rows(void)
{
	static struct similar_row rows[70];
	const struct rect r = { 10, 20, 332, 2120 };
	struct panel p = new_panel(20, 30);

	rows[0] = (struct similar_row){ .number = 3, .title = T("A title"), .artist = T("Somebody"), .value = T("128.00"), .key = T("Am") };
	rows[1] = (struct similar_row){ .number = 4, .selected = true, .missing = true, .title = T("B"), .artist = T("Somebody with a name that needs far more than half of the row"),
		.value = T("A genre that is as long as that") };
	similar_rows_show(&p, r, rows, 2);
	check_panel(&p, r, PANEL_LETTERS);
	CHECK(s.controls == 2);
	CHECK(strncmp(s.written, "A title|Somebody|128.00|Am|B|Somebody with", 42) == 0);
	CHECK(!strstr(s.written, "row") && !strstr(s.written, "as that") && strstr(s.written, "…|A genre"));
	// As many as a very high window shows, each with a picture of its own.
	for (uint32_t i = 0; i < 70; i++)
		rows[i] = (struct similar_row){ .number = i + 1, .picture = PANEL_LETTERS + 1 + i, .tint = { 255, 255, 255, 255 }, .title = T("A"), .rated = true, .stars = i % 6 };
	p = new_panel(0, 0);
	similar_rows_show(&p, r, rows, 70);
	CHECK(p.part_count == 73);
	check_panel(&p, r, PANEL_LETTERS + 70);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_similar: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_top();
	test_rows();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "similar: all ok");
	return failures ? 1 : 0;
}
