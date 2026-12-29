// Small parts of a deck in PERFORMANCE: their texts, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/perf_deck.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static const struct rect area = { 100, 50, 700, 210 };
static struct seen s;

static struct panel begin(float x, float y)
{
	s = (struct seen){ .click = { area.x0 + x, area.y0 + y } };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

static uint32_t row(const struct perf_stems *stems, bool right, float x)
{
	struct panel p = begin(x, 9);
	const uint32_t clicked = perf_stems_show(&p, (struct rect){ area.x0, area.y0, area.x1, area.y0 + 18 }, right, stems);

	check_panel(&p, area, PANEL_LETTERS);
	return clicked;
}

static uint32_t pads(const struct perf_stems *stems, bool column, bool low, float x, float y)
{
	struct panel p = begin(x, y);
	const uint32_t pressed = perf_stems_pads(&p, area, column, low, stems);

	check_panel(&p, area, PANEL_LETTERS);
	return pressed;
}

static void test_row(void)
{
	struct perf_stems stems = { .loaded = true };

	CHECK(row(&stems, true, 68) == PERF_STEMS_PART + STEM_VOCAL && strcmp(s.written, "MUTE|VOCAL|INST|BASS|DRUMS|") == 0);
	CHECK(row(&stems, false, 580) == PERF_STEMS_PART + STEM_DRUMS && row(&stems, false, 420) == PERF_STEMS_PART + STEM_VOCAL);
	stems.solo = stems.no_bass = true;
	CHECK(row(&stems, false, 580) == PERF_STEMS_PART + STEM_DRUMS && strcmp(s.written, "SOLO|VOCAL|INST|DRUMS|") == 0);
	CHECK(row(&stems, false, 420) == PERF_STEMS_NOTHING && row(&stems, false, 470) == PERF_STEMS_PART + STEM_VOCAL);
	stems.loaded = false;
	CHECK(row(&stems, false, 580) == PERF_STEMS_NOTHING);
}

static void test_pads(void)
{
	struct perf_stems stems = { .loaded = true };

	CHECK(pads(&stems, false, false, 50, 10) == PERF_STEMS_PART + STEM_VOCAL && pads(&stems, false, false, 350, 75) == PERF_STEMS_EFFECTS + STEM_DRUMS);
	CHECK(strcmp(s.written, "VOCAL|FX VOCAL|INST|FX INST|BASS|FX BASS|DRUMS|FX DRUMS|") == 0 && s.controls == 8);
	CHECK(pads(&stems, false, true, 50, 45) == PERF_STEMS_PART + STEM_BASS && pads(&stems, true, false, 350, 150) == PERF_STEMS_EFFECTS + STEM_DRUMS);
	stems.no_bass = true;
	CHECK(pads(&stems, false, true, 50, 45) == PERF_STEMS_NOTHING && pads(&stems, false, true, 350, 45) == PERF_STEMS_NOTHING);
	// The switches for the effects also work without a track.
	stems.loaded = false;
	CHECK(pads(&stems, false, false, 50, 10) == PERF_STEMS_NOTHING && pads(&stems, false, false, 350, 10) == PERF_STEMS_EFFECTS + STEM_VOCAL);
}

static uint32_t tabs(float y)
{
	struct panel p = begin(14, y);
	const uint32_t clicked = perf_tabs_show(&p, (struct rect){ area.x0, area.y0, area.x0 + 28, area.y1 }, PERF_TAB_PADS);

	mesh_free(&p.mesh);
	return clicked;
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_perf_deck: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_row();
	test_pads();
	CHECK(tabs(40) == PERF_TAB_PADS && tabs(120) == PERF_TAB_GRID);
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "perf deck: all ok");
	return failures ? 1 : 0;
}
