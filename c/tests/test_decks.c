// What two decks share: the crossfader, zoom and the rest. Its argument is a font.

#include <string.h>

#include "../ui/decks.h"
#include "fake_panel.h"

static const struct rect area = { 10, 50, 1300, 425 };

static struct text *text;
static int family;

// `use`: what the mouse does there, if it is not a click.
static struct decks_use show(const struct decks *d, float x, float y, const struct panel_use *use, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	struct decks_use done;

	*s = (struct seen){ .click = { area.x0 + x, area.y0 + y }, .use = use };
	done = decks_show(&p, area, d);
	check_panel(&p, area, PANEL_LETTERS);
	return done;
}

static void test_texts(void)
{
	struct decks d = { .fader = 0.5f, .tips = true };
	struct seen s;

	CHECK(!show(&d, 300, 0, NULL, &s).moved && strcmp(s.written, "A|B|RST|") == 0 && s.controls == 5);
	d.dual = true;
	d.both = true;
	d.linked = true;
	CHECK(show(&d, 300, 0, NULL, &s).clicked == DECKS_NOTHING && s.controls == 6 && strncmp(s.tip, "Dual control", 12) == 0);
}

static void test_clicks(void)
{
	const float right = area.x1 - area.x0 - 15;
	struct decks d = { .fader = 0.5f };
	struct seen s;

	CHECK(show(&d, 90, 161, NULL, &s).clicked == DECKS_ZOOM_IN && show(&d, 90, 185, NULL, &s).clicked == DECKS_ZOOM_RESET);
	CHECK(show(&d, 90, 211, NULL, &s).clicked == DECKS_ZOOM_OUT && show(&d, right, 188, NULL, &s).clicked == DECKS_LINK);
	CHECK(show(&d, 5, 188, NULL, &s).clicked == DECKS_NOTHING);
	d.dual = true;
	CHECK(show(&d, 135, 161, NULL, &s).clicked == DECKS_ZOOM_IN && show(&d, 35, 188, NULL, &s).clicked == DECKS_BOTH);
}

static void test_fader(void)
{
	const struct decks d = { .fader = 0.5f };
	struct panel_use use = { .dragged = true, .has_at = true, .at = { 0, area.y0 + 162 + 53 * 0.25f } };
	struct decks_use done;
	struct seen s;

	done = show(&d, 38, 188, &use, &s);
	CHECK(done.moved && done.fader > 0.249f && done.fader < 0.251f);
	use.at.y = area.y0;
	CHECK(show(&d, 38, 188, &use, &s).fader == 0);
	use.at.y = area.y1;
	CHECK(show(&d, 38, 188, &use, &s).fader == 1);
	use = (struct panel_use){ .double_clicked = true };
	done = show(&d, 38, 188, &use, &s);
	CHECK(done.moved && done.fader == 0.5f);
	use = (struct panel_use){ .hovered = true };
	CHECK(!show(&d, 38, 188, &use, &s).moved);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_decks: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_clicks();
	test_fader();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "decks: all ok");
	return failures ? 1 : 0;
}
