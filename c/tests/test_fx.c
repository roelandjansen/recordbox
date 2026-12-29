// The effects of PERFORMANCE: places, texts, and what the mouse does. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/beat_fx.h"
#include "../ui/color_fx.h"
#include "../ui/merge_fx.h"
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

static const struct beat_fx_slot SLOT = { .name = T("DELAY"), .value = T("1/2"), .on = true, .less = true, .more = true, .beats = true, .level = 0.5f };
static const struct beat_fx_release BRAKE = { .name = T("VINYL BRAKE"), .value = T("3/4"), .less = true, .more = true, .automatic = true };

static struct beat_fx beats(void)
{
	const struct beat_fx_unit unit = {
		.assigned = 1,
		.slots = { SLOT, SLOT, SLOT, SLOT },
		.knobs = { { .name = T("FEEDBACK"), .shown = T("50"), .value = 0.5f, .button = T("LOW CUT") }, { .name = T("LR RATIO"), .shown = T("0"), .value = 0.5f, .middle = true } },
		.release = BRAKE,
	};

	return (struct beat_fx){ .units = { unit, unit }, .release = BRAKE, .tips = true };
}

// At x of the 1280, and y.
static struct beat_fx_use beat_at(struct beat_fx *f, float w, float h, float x, float y, struct panel_use *use)
{
	const struct rect r = { 10, 20, 10 + w, 20 + h };
	struct panel p = fresh(10 + x * w / 1280, 20 + y, use);
	const struct beat_fx_use used = beat_fx_show(&p, r, f);

	check_panel(&p, r, PANEL_LETTERS);
	return used;
}

static void test_beats(void)
{
	struct beat_fx f = beats();

	CHECK(beat_at(&f, 1512, 49, 73, 16, NULL).clicked == BEAT_FX_ASSIGN);
	CHECK(beat_at(&f, 1512, 49, 641 + 109, 34, NULL).clicked == BEAT_FX_NEXT + BEAT_FX_ASSIGN + 5);
	CHECK(beat_at(&f, 1512, 49, 73, 34, NULL).clicked == BEAT_FX_NOTHING && strcmp(s.tip, "Tap the tempo for the effects.") == 0);
	f.four_decks = true;
	CHECK(beat_at(&f, 1512, 49, 73, 34, NULL).clicked == BEAT_FX_ASSIGN + 3);
	CHECK(beat_at(&f, 1512, 49, 144, 35, NULL).clicked == BEAT_FX_SINGLE);
	CHECK(beat_at(&f, 1512, 49, 198 + 188, 11, NULL).clicked == BEAT_FX_NAME + 10);
	CHECK(beat_at(&f, 1512, 49, 241 + 95, 11, NULL).clicked == BEAT_FX_LIST + 5);
	CHECK(beat_at(&f, 1512, 49, 197, 37, NULL).clicked == BEAT_FX_LESS);
	CHECK(beat_at(&f, 1512, 49, 242, 37, NULL).clicked == BEAT_FX_MORE);
	f.units[0].slots[0].more = false;
	CHECK(beat_at(&f, 1512, 49, 242, 37, NULL).clicked == BEAT_FX_NOTHING);
	CHECK(beat_at(&f, 1512, 49, 489, 12, NULL).clicked == BEAT_FX_NOTHING && s.tip[0]);
	CHECK(beat_at(&f, 1512, 49, 530, 12, NULL).clicked == BEAT_FX_RELEASE_LIST);
	CHECK(beat_at(&f, 1512, 49, 590, 12, NULL).clicked == BEAT_FX_AUTO);
	CHECK(beat_at(&f, 1512, 49, 590, 34, NULL).clicked == BEAT_FX_TAP);
	CHECK(strncmp(s.written, "FX1|1|2|S|3|4|M|DELAY|1/2|DELAY|1/2|DELAY|1/2|VINYL BRAKE|3/4|AUTO|TAP|FX2|", 74) == 0);

	f.units[0].single = true;
	CHECK(beat_at(&f, 1512, 49, 198, 11, NULL).clicked == BEAT_FX_NAME + 15);
	CHECK(beat_at(&f, 1512, 49, 312, 37, NULL).clicked == BEAT_FX_BUTTON);
	CHECK(beat_at(&f, 1512, 49, 405, 37, NULL).clicked == BEAT_FX_NOTHING);
	CHECK(beat_at(&f, 1512, 49, 425, 11, NULL).clicked == BEAT_FX_KEEP);
	CHECK(strstr(s.written, "|FEEDBACK|LOW CUT|LR RATIO|"));
	beat_at(&f, 1512, 49, 275, 37, NULL);
	CHECK(strstr(s.written, "|50|LOW CUT|"));
	f.units[0].release.automatic = false;
	f.units[0].release.bpm = 128.04f;
	beat_at(&f, 1512, 49, 0, 0, NULL);
	CHECK(strstr(s.written, "|TAP  128.0|"));
}

// Its knobs turn, ten times as slowly with Shift, and a double click puts them in the middle.
static void test_knobs(void)
{
	struct panel_use drag = { .hovered = true, .dragged = true, .held = true, .moved = { 0, -15 } };
	struct panel_use twice = { .hovered = true, .clicked = true, .double_clicked = true };
	struct beat_fx f = beats();

	CHECK(beat_at(&f, 1512, 49, 177, 35, &drag).turned == BEAT_FX_LEVEL && fabsf(f.units[0].slots[0].level - 0.6f) < 1e-4f);
	drag.fine = true;
	CHECK(beat_at(&f, 1512, 49, 177, 35, &drag).turned == BEAT_FX_LEVEL && fabsf(f.units[0].slots[0].level - 0.61f) < 1e-4f);
	CHECK(beat_at(&f, 1512, 49, 177, 35, &twice).turned == BEAT_FX_LEVEL && f.units[0].slots[0].level == 0.5f);
	drag = (struct panel_use){ .dragged = true, .moved = { 0, -5000 } };
	f.units[1].single = true;
	CHECK(beat_at(&f, 1512, 49, 641 + 363, 37, &drag).turned == BEAT_FX_NEXT + BEAT_FX_KNOB + 1 && f.units[1].knobs[1].value == 1);
}

// Both share one button.
static void test_shared(void)
{
	struct beat_fx f = beats();
	const uint32_t own = BEAT_FX_NEXT * BEAT_FX_UNITS;

	f.shared = true;
	CHECK(beat_at(&f, 1512, 49, 542 + 88, 12, NULL).clicked == own + BEAT_FX_RELEASE_LIST);
	CHECK(beat_at(&f, 1512, 49, 542 + 27, 34, NULL).clicked == own + BEAT_FX_RELEASE_LESS);
	CHECK(beat_at(&f, 1512, 49, 640 + 50, 34, NULL).clicked == own + BEAT_FX_TAP);
	CHECK(beat_at(&f, 1512, 49, 442 + 50, 12, NULL).clicked == BEAT_FX_AUTO);
	// The list cannot be opened while the effect is on.
	f.release.held = true;
	CHECK(beat_at(&f, 1512, 49, 542 + 88, 12, NULL).clicked == BEAT_FX_NOTHING);
}

static void test_sizes(void)
{
	struct beat_fx f = beats();

	for (float w = 900; w < 2600; w += 83) {
		for (int i = 0; i < 8; i++) {
			f.shared = i & 1;
			f.units[0].single = i & 2;
			beat_at(&f, w, i & 4 ? 74 : 49, 300, 30, NULL);
			CHECK(s.ends <= 10 + w);
		}
	}
	CHECK(beat_at(&f, 1512, 74, 198, 17, NULL).clicked == BEAT_FX_NAME + 15);
	CHECK(strstr(s.written, "|L/D|BEAT|"));
}

//
// Colours
//

static struct color_fx colors(void)
{
	const struct color_fx_channel c = { .there = true, .value = 0.5f, .on = true, .name = T("FILTER") };

	return (struct color_fx){ .name = T("FILTER"), .param = 0.5f, .channels = { { 0 }, { 0 }, c, c, { 0 }, c }, .tips = true };
}

static struct color_fx_use color_at(struct color_fx *f, float w, float h, float x, float y, struct panel_use *use)
{
	const struct rect r = { 10, 20, 10 + w, 20 + h };
	struct panel p = fresh(10 + x * w / 1280, 20 + y, use);
	const struct color_fx_use used = color_fx_show(&p, r, f);

	check_panel(&p, r, PANEL_LETTERS);
	return used;
}

static void test_colors(void)
{
	struct color_fx f = colors();

	CHECK(color_at(&f, 1512, 24, 79, 12, NULL).clicked == COLOR_FX_MULTI);
	CHECK(color_at(&f, 1512, 24, 185, 12, NULL).clicked == COLOR_FX_DEFAULT);
	CHECK(color_at(&f, 1512, 24, 253, 12, NULL).clicked == COLOR_FX_USER);
	CHECK(color_at(&f, 1512, 24, 350, 12, NULL).clicked == COLOR_FX_NOTHING);
	CHECK(strcmp(s.written, "CFX|DEFAULT|USER|FILTER|PARAM|S|3|1|2|4|M|") == 0);
	f.user = true;
	CHECK(color_at(&f, 1512, 24, 350, 12, NULL).clicked == COLOR_FX_EFFECT && color_at(&f, 1512, 24, 389, 12, NULL).clicked == COLOR_FX_EFFECT);
	f.multi = true;
	CHECK(color_at(&f, 1512, 24, 505 + 55, 12, NULL).clicked == COLOR_FX_NAME + 2);
	CHECK(color_at(&f, 1512, 24, 505 + 98, 12, NULL).clicked == COLOR_FX_LIST + 2);
	CHECK(color_at(&f, 1512, 24, 227 + 55, 12, NULL).clicked == COLOR_FX_NOTHING);
	CHECK(strcmp(s.written, "CFX|PARAM|S|3|1|FILTER|2|FILTER|4|M|FILTER|") == 0);
	for (float w = 900; w < 2600; w += 83) {
		for (int i = 0; i < 4; i++) {
			f.multi = i & 1;
			color_at(&f, w, i & 2 ? 74 : 24, 731, 12, NULL);
			CHECK(s.ends <= 10 + w);
		}
	}
}

// A knob stays in the middle when it comes there, and leaves it as slowly as one likes.
static void test_middle(void)
{
	struct panel_use drag = { .dragged = true, .fine = true, .moved = { 0, -1 } };
	struct color_fx f = colors();
	float *value = &f.channels[2].value;

	CHECK(color_at(&f, 1512, 24, 731, 12, &drag).turned == COLOR_FX_KNOB + 2 && *value > 0.5f && *value < 0.501f);
	for (int i = 0; i < 40; i++)
		color_at(&f, 1512, 24, 731, 12, &drag);
	CHECK(*value > 0.52f);
	drag.moved.y = 1;
	for (int i = 0; i < 20 && *value > 0.5f; i++)
		color_at(&f, 1512, 24, 731, 12, &drag);
	CHECK(*value == 0.5f);
	*value = 0.4f;
	drag = (struct panel_use){ .dragged = true, .moved = { 0, -30 } };
	color_at(&f, 1512, 24, 731, 12, &drag);
	CHECK(*value == 0.5f);
}

//
// MERGE FX
//

static struct merge_fx_use merge_at(struct merge_fx *f, float w, float x, struct panel_use *use)
{
	const struct rect r = { 10, 20, 10 + w, 53 };
	struct panel p = fresh(10 + x, 35, use);
	const struct merge_fx_use used = merge_fx_show(&p, r, f);

	check_panel(&p, r, PANEL_LETTERS);
	return used;
}

static void test_merge(void)
{
	struct panel_use drag = { .dragged = true, .fine = true, .moved = { 0, -1 } };
	struct merge_fx f = { .units = { { .value = 0.5f }, { .value = 0.5f, .selected = 3 } }, .tips = true };

	CHECK(merge_at(&f, 1512, 73, NULL).clicked == MERGE_FX_DECK && merge_at(&f, 1512, 93, NULL).clicked == MERGE_FX_NOTHING);
	CHECK(merge_at(&f, 1512, 155, NULL).clicked == MERGE_FX_SWITCH && merge_at(&f, 1512, 198, NULL).clicked == MERGE_FX_LIST);
	CHECK(merge_at(&f, 1512, 757 + 155, NULL).clicked == MERGE_FX_NEXT + MERGE_FX_SWITCH);
	CHECK(merge_at(&f, 1512, 1492, NULL).clicked == MERGE_FX_SETTINGS);
	CHECK(strcmp(s.written, "MFX1|1|3|MERGE FX 1|MFX2|2|4|MERGE FX 4|SAMPLE VOL|+0.0dB|") == 0);
	f.four_decks = true;
	CHECK(merge_at(&f, 1512, 93, NULL).clicked == MERGE_FX_DECK + 1);
	// The knob only turns, and the deck only stays, while it is on.
	CHECK(merge_at(&f, 1512, 236, &drag).turned == MERGE_FX_NOTHING);
	f.units[0].on = true;
	CHECK(merge_at(&f, 1512, 93, NULL).clicked == MERGE_FX_NOTHING);
	CHECK(merge_at(&f, 1512, 236, &drag).turned == MERGE_FX_KNOB && f.units[0].value > 0.5f);
	// Slowly, the volume moves too.
	for (int i = 0; i < 10; i++)
		CHECK(merge_at(&f, 1512, 1413, &drag).turned == MERGE_FX_VOLUME);
	CHECK(f.volume > 0.1f && f.volume < 0.2f);
	f.volume = -0.01f;
	merge_at(&f, 1512, 0, NULL);
	CHECK(strstr(s.written, "|+0.0dB|"));
	for (float w = 900; w < 2600; w += 83)
		merge_at(&f, w, 155, NULL);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_fx: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_beats();
	test_knobs();
	test_shared();
	test_sizes();
	test_colors();
	test_middle();
	test_merge();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "effects: all ok");
	return failures ? 1 : 0;
}
