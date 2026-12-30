// What is over the waveform of a deck: places, texts, and what can be dragged. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/wave_marks.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static const struct rect ACROSS = { 10, 20, 710, 88 };
static const struct rect DOWN = { 10, 20, 137, 400 };
static const double SLICES[] = { 8, 9, 10, 11, 12, 13, 14, 15, 16 };

// 50 points for a second, 12 s in the middle: across from 5 to 19, down from 8.2 to 15.8.
static struct wave_marks marks(bool down)
{
	return (struct wave_marks){ .down = down, .position = 12, .scale = 50, .behind = -1, .censor_from = -1 };
}

static uint32_t shown(const struct wave_marks *m, float x, float y)
{
	const struct rect r = m->down ? DOWN : ACROSS;
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t used;

	s = (struct seen){ .click = { r.x0 + x, r.y0 + y } };
	used = wave_marks_show(&p, r, m);
	CHECK(!p.mesh.failed && p.part_count < PANEL_PARTS);
	mesh_free(&p.mesh);
	return used;
}

static void test_slicer(void)
{
	for (int down = 0; down < 2; down++) {
		struct wave_marks m = marks(down);

		m.slices = SLICES;
		m.slice = 3;
		m.behind = 12.5;
		CHECK(shown(&m, 60, 30) == WAVE_MARKS_NOTHING && s.controls == 0);
		CHECK(strcmp(s.written, "1|2|3|4|5|6|7|8|") == 0);
		// Only what shows.
		m.position = 20.5;
		shown(&m, 60, 30);
		CHECK(strcmp(s.written, down ? "" : "6|7|8|") == 0);
		m.position = 100;
		shown(&m, 60, 30);
		CHECK(!s.written[0]);
	}
}

static void test_drag(void)
{
	for (int down = 0; down < 2; down++) {
		struct wave_marks m = marks(down);
		const float middle = down ? 190 : 350;
		#define AT(along) down ? 50 : middle + (along), down ? middle + (along) : 30

		CHECK(shown(&m, AT(20)) == WAVE_MARKS_NOTHING && s.controls == 0);
		m.cuts = true;
		CHECK(shown(&m, AT(20)) == WAVE_MARKS_NO_CUT);
		m.cut = (struct wave_span){ 12, 13 };
		CHECK(shown(&m, AT(20)) == WAVE_MARKS_CUT && shown(&m, AT(48)) == WAVE_MARKS_CUT);
		CHECK(shown(&m, AT(-5)) == WAVE_MARKS_NOTHING && shown(&m, AT(55)) == WAVE_MARKS_NOTHING);
		// One that does not show is none to be told of.
		m.cut = (struct wave_span){ 100, 104 };
		CHECK(shown(&m, AT(20)) == WAVE_MARKS_NOTHING && s.controls == 0);
		m.cuts = false;
		m.drums = (struct wave_span){ 12, 30 };
		CHECK(shown(&m, AT(20)) == WAVE_MARKS_DRUMS && shown(&m, AT(-5)) == WAVE_MARKS_NOTHING);
	}
}

static void test_others(void)
{
	static const struct wave_span parts[] = { { 0, 1 }, { 11, 12 }, { 12.5, 12.5 }, { 14, 90 } };

	for (int i = 0; i < 4; i++) {
		struct wave_marks m = marks(i & 1);

		m.censored = parts;
		m.censored_count = 4;
		m.censors = i & 2;
		m.censor_from = i & 2 ? 13 : 0;
		m.fade_in = (struct wave_span){ 9, 11 };
		m.fade_out = (struct wave_span){ 0, 40 };
		CHECK(shown(&m, 60, 30) == WAVE_MARKS_NOTHING && s.controls == 0 && !s.written[0]);
	}
}

static void test_dragged(void)
{
	const struct rect r = wave_drag_place((struct point){ 100, 50 }, false);
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };

	s = (struct seen){ 0 };
	CHECK(fabsf(r.x0 - 55) < 0.01f && fabsf(r.y1 - 61) < 0.01f);
	wave_drag_show(&p, (struct point){ 100, 50 }, false, (struct fx_text){ "SLICER", 6 });
	check_panel(&p, r, PANEL_LETTERS);
	CHECK(strcmp(s.written, "SLICER|") == 0);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_wave_marks: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_slicer();
	test_drag();
	test_others();
	test_dragged();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "wave marks: all ok");
	return failures ? 1 : 0;
}
