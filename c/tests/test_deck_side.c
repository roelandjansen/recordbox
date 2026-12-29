// CUE, PLAY and the rest at the left of one of two decks: the texts, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/deck_side.h"
#include "fake_panel.h"

static const struct rect area = { 10, 50, 1300, 425 };

static struct text *text;
static int family;

static struct deck_side_use show(const struct deck_side *d, float x, float y, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	struct deck_side_use done;

	*s = (struct seen){ .click = { area.x0 + x, area.y0 + y } };
	done = deck_side_show(&p, area, d);
	check_panel(&p, area, PANEL_LETTERS);
	return done;
}

static void test_texts(void)
{
	struct deck_side d = { .loaded = true, .gain = -3.25, .jump = "4Beats", .jump_length = 6, .tips = true };
	struct seen s;

	show(&d, 200, 0, &s);
	CHECK(strcmp(s.written, "CUE|") == 0 && s.controls == 2);
	d.dual = true;
	d.off[1] = true;
	for (float angle = -135; angle <= 135; angle += 27) {
		d.gain_angle = angle;
		show(&d, 200, 0, &s);
		CHECK(strcmp(s.written, "CUE|4Beats|-3.2dB|A-GAIN|HIGH|MID|LOW|") == 0 && s.controls == 9);
		d.lower = !d.lower;
	}
}

static void test_clicks(void)
{
	struct deck_side d = { .jump = "4Beats", .jump_length = 6 };
	struct deck_side_use done;
	struct seen s;

	done = show(&d, 38, 57, &s);
	CHECK(done.cue_pressed && done.clicked == DECK_SIDE_NOTHING && show(&d, 38, 107, &s).clicked == DECK_SIDE_PLAY);
	d.lower = true;
	CHECK(show(&d, 38, 273, &s).cue_pressed && show(&d, 38, 323, &s).clicked == DECK_SIDE_PLAY && !show(&d, 38, 57, &s).cue_pressed);
	d.dual = true;
	for (int i = 0; i < 2; i++) {
		const float jump = i ? 112 : 211;
		const float bands = i ? 79 : 241;

		d.lower = i == 0;
		CHECK(show(&d, 35, i ? 48 : 290, &s).cue_pressed && show(&d, 35, i ? 86 : 328, &s).clicked == DECK_SIDE_PLAY);
		CHECK(show(&d, 20, jump + 11, &s).clicked == DECK_SIDE_BACK && show(&d, 50, jump + 11, &s).clicked == DECK_SIDE_FORWARD);
		CHECK(show(&d, 35, jump + 40, &s).clicked == DECK_SIDE_LENGTH && show(&d, 97, i ? 47 : 328, &s).clicked == DECK_SIDE_NOTHING);
		for (uint32_t n = 0; n < DECK_SIDE_BANDS; n++)
			CHECK(show(&d, 97, bands + 8 + 20 * (float)n, &s).clicked == DECK_SIDE_HIGH + n);
	}
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_deck_side: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_clicks();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "deck_side: all ok");
	return failures ? 1 : 0;
}
