// The sampler of PERFORMANCE and its sequencer: places, texts, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/sampler.h"
#include "../ui/sequencer.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct panel fresh(float x, float y, struct panel_use *use)
{
	s = (struct seen){ .click = { x, y }, .use = use };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

//
// The slots
//

static const uint8_t WAVE[] = { 0, 120, 255, 30 };
static const struct sampler_slot KICK = { .name = "Kick", .name_length = 4, .wave = WAVE, .wave_length = 4, .level = 0.5f };

// Clicks at x, y in slot n of a window that is `w` wide.
static uint32_t slot(struct sampler_slots *all, float w, uint32_t n, float x, float y)
{
	const struct rect r = { 10, 20, 10 + w, 138 };
	const struct rect place = sampler_slot_place(r, n);
	struct panel p = fresh(place.x0 + x, place.y0 + y, NULL);
	uint32_t used;

	all->tips = true;
	used = sampler_slots_show(&p, r, all);
	check_panel(&p, r, PANEL_LETTERS);
	return used;
}

static void test_slots(void)
{
	struct sampler_slot slots[SAMPLER_PADS] = { KICK, KICK, [9] = KICK };
	struct sampler_slots all = { .slots = slots, .count = 16 };

	CHECK(slot(&all, 1512, 0, 19, 30) == SAMPLER_PLAY);
	CHECK(slot(&all, 1512, 9, 42, 30) == SAMPLER_MUTE + 9 && slot(&all, 1512, 1, 62, 30) == SAMPLER_EJECT + 1);
	CHECK(slot(&all, 1512, 1, 147, 30) == SAMPLER_EDIT + 1);
	CHECK(strcmp(s.written, "Kick|Kick|M|EDIT|Kick|") == 0);
	CHECK(slot(&all, 1512, 1, 80, 12) == SAMPLER_NOTHING && slot(&all, 1512, 5, 19, 30) == SAMPLER_NOTHING);
	all.mode = SAMPLER_ERASES;
	CHECK(slot(&all, 1512, 1, 147, 30) == SAMPLER_ERASE + 1);
	all.mode = SAMPLER_MUTES;
	slot(&all, 1512, 5, 19, 30);
	CHECK(strcmp(s.written, "Kick|M|Kick|M|Kick|M|") == 0);
	all.count = 8;
	CHECK(slot(&all, 1512, 9, 19, 30) == SAMPLER_NOTHING && strcmp(s.written, "Kick|M|Kick|M|") == 0);
	// Not read yet.
	slots[0] = (struct sampler_slot){ .name = "Kick", .name_length = 4, .loading = true };
	CHECK(slot(&all, 1512, 0, 19, 30) == SAMPLER_NOTHING && strncmp(s.written, "Loading…|Kick|", 14) == 0);
	slots[0] = KICK;
	slots[0].name = "A name that is much too long for a slot";
	slots[0].name_length = strlen(slots[0].name);
	slot(&all, 1512, 1, 80, 30);
	CHECK(strstr(s.written, "…"));
	// The last tip that was told.
	slots[1] = slots[9] = (struct sampler_slot){ 0 };
	all.mode = SAMPLER_PLAIN;
	slot(&all, 1512, 5, 100, 30);
	CHECK(strcmp(s.tip, slots[0].name) == 0);
}

// Full of samples that play, all is within its room.
static void test_full(void)
{
	struct sampler_slot slots[SAMPLER_PADS];
	struct sampler_slots all = { .slots = slots, .count = 16 };

	for (int i = 0; i < SAMPLER_PADS; i++) {
		slots[i] = KICK;
		slots[i].name = "A name that is much too long for a slot";
		slots[i].name_length = strlen(slots[i].name);
		slots[i].playing = slots[i].editing = i % 2;
		slots[i].position = 0.4f;
	}
	for (float w = 1100; w < 2600; w += 83)
		for (all.mode = 0; all.mode < 3; all.mode++)
			CHECK(slot(&all, w, 3, 19, 30) == SAMPLER_PLAY + 3);
}

// The slots, their controls and the sequencer do not touch, also in the narrowest window.
static void test_places(void)
{
	for (float w = 1100; w < 2600; w += 37) {
		const struct rect r = { 0, 0, w, 118 };

		for (uint32_t n = 0; n + 1 < SAMPLER_PADS; n++)
			CHECK(n % 4 == 3 || sampler_slot_place(r, n).x1 <= sampler_slot_place(r, n + 1).x0);
		CHECK(sampler_slot_place(r, 3).x1 <= w / 2 - 34 && sampler_slot_place(r, 8).x0 >= w / 2 + 34);
		CHECK(sampler_slot_place(r, 0).x0 == 4 && sampler_slot_place(r, 15).x1 == w - 4);
	}
}

//
// The controls
//

static struct sampler_use control(struct sampler *all, float w, float x, float y, struct panel_use *use)
{
	const struct rect r = { 10, 20, 10 + w, 138 };
	struct panel p = fresh(10 + x, 20 + y, use);
	struct sampler_use used;

	all->tips = true;
	used = sampler_show(&p, r, all);
	check_panel(&p, r, PANEL_LETTERS);
	return used;
}

static void test_controls(void)
{
	struct sampler all = { .gain = 0.5f, .volume = 1, .bpm = 127.996f, .bank = 1 };
	struct panel_use slow = { .hovered = true, .dragged = true, .fine = true, .moved = { 0, -3 } };

	CHECK(control(&all, 1512, 738, 54, NULL).clicked == SAMPLER_CUE);
	CHECK(strcmp(s.written, "GAIN|CUE|128|.00|BANK|Q|BPM SYNC|MASTER|") == 0);
	CHECK(control(&all, 1512, 744, 100, NULL).clicked == SAMPLER_FASTER && control(&all, 1512, 768, 100, NULL).clicked == SAMPLER_SLOWER);
	CHECK(control(&all, 1512, 54, 104, NULL).clicked == SAMPLER_BANK && control(&all, 1512, 82, 104, NULL).clicked == SAMPLER_NOTHING);
	CHECK(control(&all, 1512, 138, 104, NULL).clicked == SAMPLER_BANK + 3);
	CHECK(control(&all, 1512, 511, 104, NULL).clicked == SAMPLER_QUANTIZE && control(&all, 1512, 570, 103, NULL).clicked == SAMPLER_SYNC);
	CHECK(control(&all, 1512, 649, 103, NULL).clicked == SAMPLER_MASTER && control(&all, 1512, 447, 103, NULL).clicked == SAMPLER_NOTHING);
	all.headphones = true;
	CHECK(control(&all, 1512, 447, 103, NULL).clicked == SAMPLER_OUTPUT && control(&all, 1100, 239, 103, NULL).clicked == SAMPLER_OUTPUT);
	all.follows = true;
	CHECK(control(&all, 1512, 744, 100, NULL).clicked == SAMPLER_NOTHING);
	all.typing = true;
	control(&all, 1512, 754, 74, NULL);
	CHECK(!strstr(s.written, "128"));
	CHECK(control(&all, 1512, 775, 38, NULL).changed && all.volume > 0.4f && all.volume < 0.6f);
	// With Shift a knob goes slowly, but it goes.
	CHECK(control(&all, 1512, 738, 21, &slow).changed && all.gain > 0.5015f && all.gain < 0.5025f);
}

//
// The panel for a sample
//

static uint32_t edit(struct sampler_edit *e, float x, float y)
{
	const struct rect r = { 10, 20, 156, 104 };
	struct panel p = fresh(12 + x, 20 + y, NULL);
	uint32_t used;

	used = sampler_edit_show(&p, r, e);
	check_panel(&p, r, PANEL_LETTERS);
	return used;
}

static void test_edit(void)
{
	struct sampler_edit e = { .gain = 0.5f };

	CHECK(edit(&e, 14, 15) == SAMPLER_EDIT_ONCE && edit(&e, 35, 15) == SAMPLER_EDIT_LOOP && edit(&e, 59, 15) == SAMPLER_EDIT_GATE);
	CHECK(strcmp(s.written, "MT|SYNC|GAIN|---.--|/2|x2|") == 0);
	CHECK(edit(&e, 89, 15) == SAMPLER_NOTHING && edit(&e, 123, 15) == SAMPLER_NOTHING);
	e.looped = true;
	e.bpm = 124;
	CHECK(edit(&e, 89, 15) == SAMPLER_EDIT_TEMPO && edit(&e, 123, 15) == SAMPLER_EDIT_SYNC);
	CHECK(edit(&e, 19, 71) == SAMPLER_EDIT_EARLIER && edit(&e, 53, 71) == SAMPLER_EDIT_LATER);
	CHECK(edit(&e, 89, 71) == SAMPLER_EDIT_HALF && edit(&e, 123, 71) == SAMPLER_EDIT_DOUBLE);
	CHECK(strcmp(s.written, "MT|SYNC|GAIN|124.00|/2|x2|") == 0);
}

//
// The sequencer
//

static uint32_t sequencer(const struct sequencer *q, float w, float x)
{
	const struct rect r = { 10, 20, 10 + w, 50 };
	struct panel p = fresh(10 + x, 35, NULL);
	uint32_t used;

	used = sequencer_show(&p, r, q);
	check_panel(&p, r, PANEL_LETTERS);
	return used;
}

static void test_sequencer(void)
{
	static const struct {
		float x;
		uint32_t id;
	} buttons[] = {
		{ 10, SEQUENCER_RECORD }, { 35, SEQUENCER_PLAY }, { 73, SEQUENCER_SAVE }, { 107, SEQUENCER_PREVIOUS }, { 202, SEQUENCER_NEXT },
		{ 191, SEQUENCER_DELETE }, { 155, SEQUENCER_NOTHING }, { 237, SEQUENCER_LENGTH }, { 350, SEQUENCER_NOTHING }, { 466, SEQUENCER_MUTE },
		{ 511, SEQUENCER_ERASE }, { 554, SEQUENCER_METRONOME }, { 580, SEQUENCER_VOLUME },
	};
	struct sequencer q = { .bars = 1, .name = "PATTERN 1", .name_length = 9, .can_save = true, .can_delete = true, .volume = 1, .tips = true };

	for (size_t i = 0; i < sizeof(buttons) / sizeof(buttons[0]); i++) {
		CHECK(sequencer(&q, SEQUENCER_WIDTH, buttons[i].x) == buttons[i].id);
		CHECK(strcmp(s.written, "SAVE|PATTERN 1|1Bar|MUTE|ERASE|") == 0);
		// In a narrow window what is after the counter is further to the left.
		CHECK(sequencer(&q, 510, buttons[i].x - (buttons[i].x > 440 ? 80 : 0)) == buttons[i].id);
	}
	q.can_save = q.can_delete = false;
	q.bars = 4;
	q.position = 1;
	CHECK(sequencer(&q, 510, 73) == SEQUENCER_NOTHING && sequencer(&q, 510, 191) == SEQUENCER_NOTHING && strstr(s.written, "|4Bars|"));
	q.name = "A pattern with a very long name";
	q.name_length = strlen(q.name);
	sequencer(&q, 590, 191);
	CHECK(strstr(s.written, "…|4Bars"));
	q.typing = q.can_delete = true;
	CHECK(sequencer(&q, 590, 191) == SEQUENCER_NOTHING && strcmp(s.written, "SAVE|4Bars|MUTE|ERASE|") == 0);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_sampler: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_slots();
	test_full();
	test_places();
	test_controls();
	test_edit();
	test_sequencer();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "sampler: all ok");
	return failures ? 1 : 0;
}
