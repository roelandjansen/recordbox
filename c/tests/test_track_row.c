// A row of the list of tracks: its texts, tips and signs, and what is at a place. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/track_row.h"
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

static const struct rect ROW = { 10, 20, 700, 35 };

static const struct track_cell CELLS[] = {
	{ TRACK_STATUS, 60, T(""), T("") }, { TRACK_ORDER, 40, T("3"), T("") }, { TRACK_ARTWORK, 80, T(""), T("") },
	{ TRACK_TEXT, 90, T("A title that is much too long for this"), T("") }, { TRACK_NUMBER, 60, T("128.00"), T("") },
	{ TRACK_STARS, 90, T(""), T("") }, { TRACK_FITS, 40, T("Am"), T("How it was found") }, { TRACK_COLOR, 30, T(""), T("") },
	{ TRACK_NOTHING, 100, T(""), T("") },
};

static struct track_row some(void)
{
	return (struct track_row){ .cells = CELLS, .count = 9, .size = 10.5f, .tips = true, .lines = true, .edge = true, .button = true, .stars = 3,
		.color = color_rgb(0xff0000), .picture = PANEL_LETTERS + 1, .tint = color_rgb(0xffffff), .no_artwork = true };
}

static void show(const struct track_row *t, float x)
{
	struct panel p = new_panel(ROW.x0 + x, ROW.y0 + 7);

	track_row_show(&p, ROW, t);
	check_panel(&p, ROW, PANEL_LETTERS + 1);
}

static void test_texts(void)
{
	struct track_row t = some();

	show(&t, 480);
	CHECK(strncmp(s.written, "3|A title", 9) == 0 && strstr(s.written, "…|128.00|Am|") && !s.tip[0]);
	show(&t, 440);
	CHECK(strcmp(s.tip, "How it was found") == 0);
	show(&t, 110);
	CHECK(strcmp(s.tip, "Preview : Play/Stop") == 0);
	t.tips = false;
	show(&t, 440);
	CHECK(!s.tip[0]);
	t.whole = t.plays = true;
	show(&t, 110);
}

static void test_status(void)
{
	struct track_row t = some();

	for (int state = TRACK_AT_REST; state <= TRACK_CUED; state++) {
		for (int analysis = TRACK_NOT_KNOWN; analysis <= TRACK_LOCKED; analysis++) {
			for (int sampler = TRACK_NO_SAMPLE; sampler <= TRACK_LOOP; sampler++) {
				t.status = (struct track_status){ .state = (enum track_state)state, .analysis = (enum track_analysis)analysis, .deck = 2,
					.progress = 0.42f, .sampler = (enum track_sampler)sampler, .edited = sampler != TRACK_ONCE };
				show(&t, 30);
				CHECK((state == TRACK_LOADED_DECK) == !!strstr(s.written, "2|") && (state == TRACK_CUED) == !!strstr(s.written, "CUE|"));
				CHECK((state == TRACK_ANALYZING) == !!strstr(s.written, "42%|"));
			}
		}
	}
	t.status = (struct track_status){ .state = TRACK_CUED, .analysis = TRACK_LOCKED, .edited = true, .sampler = TRACK_LOOP };
	show(&t, 30);
	CHECK(strcmp(s.tip, "Tracks created in EDIT mode.\nSampler (Loop)\nTrack has Hot Cue/Memory Cue\nAnalysis locked") == 0);
}

static void test_places(void)
{
	const struct rect cell = { 70, 20, 160, 35 };

	CHECK(track_stars_at(cell, 71) == 0 && track_stars_at(cell, 77) == 1 && track_stars_at(cell, 100) == 2 && track_stars_at(cell, 159) == 5);
	CHECK(track_button_at(cell, (struct point){ 80, 27 }) && !track_button_at(cell, (struct point){ 100, 27 }));
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_track_row: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_status();
	test_places();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "track row: all ok");
	return failures ? 1 : 0;
}
