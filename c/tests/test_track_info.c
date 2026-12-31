// The Information window and the Playlist Palette. Its argument is a font.

#include "../ui/track_info.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

#define T(s) { s, sizeof(s) - 1 }

static struct panel new_panel(float x, float y, bool light)
{
	s = (struct seen){ .click = { x, y } };
	return (struct panel){ .text = text, .scale = 1.25f, .light = light, .families = { family, family, family, family },
		.host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

static void window(void)
{
	const struct rect r = { 100, 50, 545, 650 };
	const float x[] = { 0, 140, 300, 450, 528 };

	for (uint32_t i = 0; i < 5; i++) {
		struct panel p = new_panel(x[i], 69, i % 2);

		CHECK(track_info_show(&p, r, 1, true) == (enum track_info_done)i);
		CHECK(!strcmp(s.written, "Summary|Info|Artwork|") && !strcmp(s.tip, "Reload Tags"));
		check_panel(&p, r, PANEL_LETTERS);
	}
}

static void summary(void)
{
	struct track_summary t = { .picture = 0, .texts = { T("Night Drive"), T(""), T("Demo") }, .rows = { T("00:47"), T("MP3 File") }, .tracks = 1 };
	const struct rect r = { 10, 10, 452, 400 };
	struct panel p = new_panel(0, 0, false);

	CHECK(track_summary_width(&p, &t) > 171 + 8 + 20);
	for (uint32_t which = 0; which < 3; which++) {
		const struct rect at = track_summary_text(r, which);

		for (uint32_t tracks = 0; tracks < 3; tracks++)
			for (uint32_t typing = 0; typing < 4; typing++) {
				t.tracks = tracks;
				t.typing = typing;
				t.picture = tracks;
				p = new_panel(at.x0 + 5, at.y0 + 5, tracks % 2);
				CHECK(track_summary_show(&p, r, &t) == (tracks && typing != which + 1 ? which + 1 : 0));
				CHECK((strstr(s.written, "Night Drive|") == NULL) == (typing == 1));
				CHECK((strstr(s.written, "2 tracks selected|") != NULL) == (tracks == 2));
				check_panel(&p, r, 2);
			}
	}
}

static void slots(void)
{
	const struct rect r = { 0, 100, 900, 124 };
	const struct palette a = { { { true, T("Warm up"), 12, true }, { true, T("A very long name of a playlist that has no room here"), 3, false } }, true, true };

	for (uint32_t i = 0; i < PALETTE_SLOTS; i++) {
		const struct rect at = palette_place(r, i);
		struct panel p = new_panel(at.x0 + 10, at.y0 + 3, i % 2);

		CHECK(at.x0 > r.x0 && at.x1 < r.x1);
		CHECK(palette_show(&p, r, &a) == i + 1);
		CHECK(!strncmp(s.written, "Playlist Palette|1|Warm up|12|2|A very", 38) && strstr(s.written, "|4|not assigned|"));
		check_panel(&p, r, PANEL_LETTERS);
	}
}

int main(int argc, char **argv)
{
	uint8_t *font = argc > 1 ? read_file(argv[1]) : NULL;

	if (!font) {
		printf("usage: test_track_info FONT\n");
		return 1;
	}
	text = text_new();
	family = text_add_family(text, &(struct text_face){ .data = font, .scale = 1 }, 1);
	window();
	summary();
	slots();
	text_free(text);
	free(font);
	printf("%s\n", failures ? "FAILED" : "track info: all ok");
	return failures > 0;
}
