// The strip with which one records: its texts and tips, what the mouse does, and the colours of the indicator. Its
// argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/recorder.h"
#include "fake_panel.h"

static struct text *text;
static int family;

// Shows it once, in a row of 1000 points. The parts are checked, and forgotten.
static struct recorder_use show(const struct recorder *rec, struct point mouse, const struct panel_use *use, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	const struct rect r = { 0, 50, 1000, 94 };
	struct recorder_use done;

	*s = (struct seen){ .click = mouse, .use = use };
	done = recorder_show(&p, r, rec);
	check_panel(&p, r, PANEL_LETTERS);
	return done;
}

static void test_texts(void)
{
	const struct point nowhere = { -1, -1 };
	struct recorder rec = { .wide = true, .recorded = 3599, .left = 7201 };
	struct seen s;

	show(&rec, nowhere, NULL, &s);
	CHECK(strcmp(s.written, "Master Out|00:59:59|/|02:00:01|") == 0 && s.controls == 5 && s.tip[0] == '\0');
	rec.wide = false;
	rec.tips = true;
	rec.recorded = 0;
	rec.left = 10800;
	show(&rec, nowhere, NULL, &s);
	CHECK(strcmp(s.written, "Master Out|00:00:00|/|03:00:00|") == 0 && s.controls == 5);
	CHECK(strcmp(s.tip, "Show recorded time and remaining time.") == 0);
	rec.recorded = UINT64_MAX;
	rec.wide = true;
	show(&rec, nowhere, NULL, &s);
}

static void test_mouse(bool wide)
{
	const float left = 990 - (wide ? 438.0f : 344.0f);
	const struct point button = { left + (wide ? 261.0f : 227.0f), 68 };
	const struct point knob = { left + (wide ? 124.0f : 110.0f), 74 };
	const struct recorder rec = { .wide = wide, .level = 0.5f };
	struct panel_use use = { .dragged = true, .moved = { 0, -15 } };
	struct recorder_use done;
	struct seen s;

	done = show(&rec, button, NULL, &s);
	CHECK(done.pressed && !done.level_set && done.level == 0.5f);
	done = show(&rec, knob, NULL, &s);
	CHECK(!done.pressed && !done.level_set && done.level == 0.5f);
	done = show(&rec, knob, &use, &s);
	CHECK(fabsf(done.level - 0.7f) < 0.001f && !done.level_set);
	use.moved.y = -200;
	CHECK(show(&rec, knob, &use, &s).level == 1);
	use.moved.y = 200;
	CHECK(show(&rec, knob, &use, &s).level == -1);
	use = (struct panel_use){ .let_go = true };
	done = show(&rec, knob, &use, &s);
	CHECK(done.level_set && done.level == 0.5f);
	use = (struct panel_use){ .clicked = true, .double_clicked = true };
	done = show(&rec, knob, &use, &s);
	CHECK(done.level_set && done.level == 0);
}

static void test_indicator(void)
{
	const struct point nowhere = { -1, -1 };
	struct recorder rec = { .wide = true };
	struct seen s;

	// More than there are, and a peak that is not above the level.
	for (uint32_t i = 0; i < 4; i++) {
		static const uint32_t some[] = { 0, 1, RECORDER_SEGMENTS, UINT32_MAX };

		for (uint32_t k = 0; k < 4; k++) {
			rec.shown[0] = rec.held[1] = some[i];
			rec.held[0] = rec.shown[1] = some[k];
			show(&rec, nowhere, NULL, &s);
		}
	}
	CHECK(recorder_segment(0).g == 153 && recorder_segment(74).r == 224 && recorder_segment(87).g == 12);
	CHECK(recorder_segment(UINT32_MAX).g == 12);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_recorder: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_mouse(true);
	test_mouse(false);
	test_indicator();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "recorder: all ok");
	return failures ? 1 : 0;
}
