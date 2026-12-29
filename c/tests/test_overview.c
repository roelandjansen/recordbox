// The whole track in small: its texts and what is over the waveform, and where the mouse goes. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/overview.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;
static size_t triangles;

static const struct overview_phrase phrases[] = {
	{ 0, 60, { 1, 2, 3, 255 }, "Intro", 5 }, { 60, 61, { 1, 2, 3, 255 }, "Up", 2 }, { 61, 120, { 1, 2, 3, 255 }, "Outro", 5 },
};

static const struct overview_cue cues[] = {
	{ 10, 0, 'A', { 9, 9, 9, 255 } }, { 20, 0, 0, { 9, 9, 9, 255 } }, { 30, 40, 'P', { 9, 9, 9, 255 } },
};

static const struct overview_rows rows = { 31, 25, 16 };

// `deck`: in PERFORMANCE.
static float show(const struct overview *o, bool deck, float x, float y)
{
	const struct rect r = { 100, 50, 340, deck ? 109 : 83 };
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
	float to;

	s = (struct seen){ .click = { 100 + x, 50 + y } };
	to = deck ? overview_deck_show(&p, r, &rows, o) : overview_show(&p, r, o);
	CHECK(!p.mesh.failed && p.part_count <= PANEL_PARTS && s.controls == 1);
	triangles = p.mesh.index_count / 3;
	mesh_free(&p.mesh);
	return to;
}

static void test_texts(void)
{
	struct overview o = { .loaded = true, .waiting = true, .length = 120, .phrases = phrases, .phrase_count = 3, .cues = cues, .cue_count = 3 };

	show(&o, false, 0, 0);
	CHECK(strcmp(s.written, "Analyzing…|A|P|") == 0);
	show(&o, true, 0, 0);
	CHECK(strcmp(s.written, "Analyzing…|Intro|Outro|A|P|") == 0);
	o.waiting = o.loaded = false;
	show(&o, true, 0, 0);
	CHECK(strcmp(s.written, "Intro|Outro|") == 0);
}

static void test_place(void)
{
	const struct overview o = { .loaded = true, .length = 120, .at = 500, .cue = -5 };
	const struct overview empty = { 0 };

	CHECK(fabsf(show(&o, false, 60, 10) - 0.25f) < 1e-6f && show(&o, false, 240, 36) == 1 && show(&o, false, 60, 38) == -1);
	CHECK(fabsf(show(&o, true, 61, 10) - 0.25f) < 1e-6f && show(&o, true, 1, 10) == -1 && show(&o, true, 61, 38) == -1);
	CHECK(show(&empty, false, 120, 10) == 0.5f);
}

static void test_waveform(void)
{
	const struct overview_column columns[2] = {
		{ { 5, 3, 0 }, { { 1, 1, 1, 255 }, { 2, 2, 2, 255 }, { 3, 3, 3, 255 } } }, { { 5 }, { { 1, 1, 1, 255 } } },
	};
	const uint8_t vocals[3] = { 0, 4, 200 };
	struct overview o = { .length = 3 };
	size_t none;

	show(&o, false, 0, 0);
	none = triangles;
	o.columns = columns;
	o.column_count = 2;
	show(&o, false, 0, 0);
	CHECK(triangles == none + 6);
	o.column_count = 0;
	o.vocals = vocals;
	o.vocal_count = 3;
	o.vocal_step = 1;
	show(&o, false, 0, 0);
	CHECK(triangles == none + 2 * 160);
	o.vocal_step = 0;
	show(&o, false, 0, 0);
	CHECK(triangles == none);
}

// More than a panel has parts for.
static void test_many(void)
{
	static struct overview_phrase many[300];
	struct overview o = { .loaded = true, .length = 300, .phrases = many, .phrase_count = 300, .cues = cues, .cue_count = 3 };

	for (int i = 0; i < 300; i++)
		many[i] = (struct overview_phrase){ 0, 100, { 1, 1, 1, 255 }, "Intro", 5 };
	show(&o, true, 0, 0);
	CHECK(triangles > 600);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_overview: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_place();
	test_waveform();
	test_many();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "overview: all ok");
	return failures ? 1 : 0;
}
