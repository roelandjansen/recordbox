// The row at the top of the window: which texts and controls it has in each mode, and what the mouse does. Its argument
// is a font.

#include <math.h>
#include <string.h>

#include "../ui/header.h"
#include "fake_panel.h"

#define WIDTH 1512.0f
#define PICTURE 2u

static struct text *text;
static int family;

// Shows it once. The parts are checked, and forgotten.
static struct header_use show(const struct header *h, struct point mouse, const struct panel_use *use, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	const struct rect r = { 0, 25, WIDTH, 53 };
	struct header_use done;

	*s = (struct seen){ .click = mouse, .use = use };
	done = header_show(&p, r, h);
	check_panel(&p, r, PICTURE);
	return done;
}

static uint32_t clicked(const struct header *h, float x)
{
	struct seen s;

	return show(h, (struct point){ x, 40 }, NULL, &s).clicked;
}

static struct header header_in(uint32_t mode)
{
	struct header h = { .mode = mode, .volume = 0.5f, .levels = { -3, 0 }, .dropouts = 0.9f, .tips = true, .clock = "9:41", .clock_length = 4 };

	for (uint32_t i = 0; i < HEADER_PANELS; i++)
		h.tiles[i] = (struct header_tile){ .kind = i, .there = i % 2 == 0, .lit = i > 2 };
	h.tile_count = HEADER_PANELS;
	return h;
}

static void test_modes(void)
{
	const struct point nowhere = { -1, -1 };
	struct header h = header_in(HEADER_EXPORT);
	struct seen s;

	CHECK(show(&h, nowhere, NULL, &s).clicked == HEADER_NOTHING && show(&h, nowhere, NULL, &s).volume == 0.5f);
	CHECK(strcmp(s.written, "EXPORT|i|9:41|") == 0 && s.controls == 7);
	CHECK(strncmp(s.tip, "Audio Dropout Meter:", 20) == 0);
	for (uint32_t i = 0; i < 5; i++) {
		h.layout = i;
		show(&h, nowhere, NULL, &s);
	}
	CHECK(clicked(&h, 60) == HEADER_MODE && clicked(&h, 150) == HEADER_LAYOUT && clicked(&h, 320) == HEADER_RECORDER);
	CHECK(clicked(&h, WIDTH - 398) == HEADER_ABOUT && clicked(&h, WIDTH - 261) == HEADER_PREFERENCES);
	CHECK(clicked(&h, 700) == HEADER_NOTHING);
	h.tips = false;
	show(&h, nowhere, NULL, &s);
	CHECK(s.tip[0] == '\0');

	h = header_in(HEADER_EDIT);
	show(&h, nowhere, NULL, &s);
	CHECK(strcmp(s.written, "EDIT|i|9:41|") == 0);
	CHECK(clicked(&h, 172) == HEADER_NOTHING && clicked(&h, 150) == HEADER_NOTHING);
	h.project = true;
	CHECK(clicked(&h, 172) == HEADER_NEW && clicked(&h, 206) == HEADER_SAVE && clicked(&h, 240) == HEADER_RENDER);
}

static void test_performance(void)
{
	const struct point nowhere = { -1, -1 };
	struct header h = header_in(HEADER_PERFORMANCE);
	struct seen s;

	for (uint32_t i = 0; i < 5; i++) {
		h.layout = i;
		show(&h, nowhere, NULL, &s);
		CHECK(strcmp(s.written, "PERFORMANCE|FX|LINK|PAD|MIDI|i|9:41|") == 0);
	}
	for (uint32_t i = 0; i < HEADER_PANELS; i++)
		CHECK(clicked(&h, 205 + 37 * (float)i) == HEADER_PANEL + i);
	CHECK(clicked(&h, WIDTH - 482) == HEADER_PAD && clicked(&h, WIDTH - 442) == HEADER_NOTHING);
	h.midi = true;
	CHECK(clicked(&h, WIDTH - 442) == HEADER_MIDI);

	// All that can be a picture is one.
	h.layout_picture = PICTURE;
	h.about_picture = PICTURE;
	for (uint32_t i = 0; i < HEADER_PANELS; i++)
		h.tiles[i].picture = PICTURE;
	show(&h, nowhere, NULL, &s);
	CHECK(strcmp(s.written, "PERFORMANCE|LINK|PAD|MIDI|9:41|") == 0);
	h.tile_count = 0;
	CHECK(clicked(&h, 205) == HEADER_NOTHING);
}

static bool near(float a, float b)
{
	return fabsf(a - b) < 0.001f;
}

static void test_volume(void)
{
	const struct point at = { WIDTH - 223, 40 };
	struct header h = header_in(HEADER_EXPORT);
	struct seen s;
	struct panel_use use = { .dragged = true, .moved = { 30, -20 } };

	CHECK(near(show(&h, at, &use, &s).volume, 0.7f));
	use.moved.y = 20;
	CHECK(near(show(&h, at, &use, &s).volume, 0.3f));
	use.moved.y = 90;
	CHECK(show(&h, at, &use, &s).volume == 0);
	use.moved.y = -90;
	CHECK(show(&h, at, &use, &s).volume == 1);
	use.moved.y = 0;
	CHECK(show(&h, at, &use, &s).volume == h.volume);
	use = (struct panel_use){ .clicked = true, .has_at = true, .at = { WIDTH - 223.25f - 5.5f, 40 } };
	CHECK(near(show(&h, at, &use, &s).volume, 0.25f));
	use.double_clicked = true;
	CHECK(show(&h, at, &use, &s).volume == 1);
	use = (struct panel_use){ .clicked = true };
	CHECK(show(&h, at, &use, &s).volume == h.volume);
	// Levels and a volume that make no sense do no harm.
	h.volume = 7;
	h.levels[0] = -INFINITY;
	h.levels[1] = INFINITY;
	show(&h, at, NULL, &s);
	h.volume = -7;
	h.levels[0] = NAN;
	show(&h, at, NULL, &s);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_header: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_modes();
	test_performance();
	test_volume();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "header: all ok");
	return failures ? 1 : 0;
}
