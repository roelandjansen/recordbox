// The footer, and with it what all panels are drawn with: which texts show, that they stay in their places, and what
// clicks give. Its argument is a font.

#include <string.h>

#include "../ui/footer.h"
#include "fake_panel.h"

#define LOGO 2u
#define PICTURE 3u

// Shows it once. The parts are checked, and forgotten.
static uint32_t show(struct text *t, int family, const struct footer *f, struct point click, struct seen *s)
{
	struct panel p = { .text = t, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	const struct rect r = { 0, 100, 1512, 126 };
	uint32_t done;

	*s = (struct seen){ .click = click };
	done = footer_show(&p, r, f);
	check_panel(&p, r, PICTURE);
	return done;
}

static void set(struct footer *f, uint32_t line, const char *message, const char *stop)
{
	f->line = line;
	f->message = message;
	f->message_length = strlen(message);
	f->stop = stop;
	f->stop_length = strlen(stop);
}

static void test_footer(struct text *t, int family)
{
	const struct point nowhere = { -1, -1 };
	const struct point split = { 1492, 114 };
	const struct point stop = { 1512 - 300 - 60, 113 };
	struct footer f = { .logo = LOGO, .split_picture = PICTURE, .shown = 1, .tracks = 1234, .seconds = 7384, .bytes = 12949999999 };
	struct seen s;
	char words[400] = "";

	set(&f, FOOTER_QUIET, "", "");
	CHECK(show(t, family, &f, split, &s) == 0);
	CHECK(strcmp(s.written, "1234 Tracks, 2 hours 3 minutes, 12.9 GB|") == 0 && s.controls == 0);

	f.split = true;
	CHECK(show(t, family, &f, split, &s) == FOOTER_SPLIT && s.tip[0] == '\0');
	CHECK(show(t, family, &f, nowhere, &s) == 0);
	f.tips = true;
	f.split_picture = PANEL_COLORS;
	CHECK(show(t, family, &f, nowhere, &s) == 0 && strncmp(s.tip, "Split Screen: ", 14) == 0);
	f.split = false;

	f.bytes = 949999999;
	f.seconds = -1;
	set(&f, FOOTER_WORK, "Analyzing 1 of 2", "Stop Analyzing");
	CHECK(show(t, family, &f, stop, &s) == FOOTER_STOP);
	CHECK(strcmp(s.written, "1234 Tracks, 0 hours 0 minutes, 0.9 GB|Stop Analyzing|Analyzing 1 of 2|") == 0);
	CHECK(show(t, family, &f, split, &s) == 0);
	set(&f, FOOTER_MESSAGE, "Done", "Stop Analyzing");
	CHECK(show(t, family, &f, stop, &s) == 0 && strstr(s.written, "Stop") == NULL);

	// Too long: cut before what is at its right, and the tip has all of it.
	while (strlen(words) < 330)
		strcat(words, "wide words ");
	for (uint32_t line = FOOTER_MESSAGE; line <= FOOTER_WORK; line++) {
		set(&f, line, words, "");
		CHECK(show(t, family, &f, nowhere, &s) == 0 && strstr(s.written, "…") && s.ends <= 1204.5f);
		CHECK(strncmp(s.tip, words, sizeof(s.tip) - 1) == 0);
	}
	set(&f, FOOTER_WORK, words, "Stop");
	show(t, family, &f, nowhere, &s);
	CHECK(strstr(s.written, "…") && strstr(s.written, "Stop|"));
}

int main(int argc, char **argv)
{
	struct text *t = text_new();
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	if (!t || !data) {
		printf("test_footer: which font?\n");
		return 1;
	}
	test_footer(t, text_add_family(t, &(struct text_face){ .data = data, .scale = 1 }, 1));
	text_free(t);
	free(data);
	printf("%s\n", failures ? "FAILED" : "footer: all ok");
	return failures ? 1 : 0;
}
