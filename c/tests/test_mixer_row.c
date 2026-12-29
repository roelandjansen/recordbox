// The row below the mixer: the texts, and what the mouse does. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/mixer_row.h"
#include "fake_panel.h"

static const struct rect area = { 10, 50, 1522, 90 };

static struct text *text;
static int family;

static bool show(struct mixer_row *m, float x, float y, const struct panel_use *use, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	bool changed;

	*s = (struct seen){ .click = { area.x0 + x, area.y0 + y }, .use = use };
	changed = mixer_row_show(&p, area, m);
	check_panel(&p, area, PANEL_LETTERS);
	return changed;
}

static struct mixer_row some(uint32_t decks)
{
	return (struct mixer_row){ .middle = area.x0 + 756, .decks = decks, .mix = 0.5f, .level = 0.5f, .fader = 0.5f, .sides = { MIXER_LEFT, MIXER_RIGHT, MIXER_LEFT, MIXER_RIGHT } };
}

static void test_texts(void)
{
	struct mixer_row m = some(2);
	struct seen s;

	CHECK(!show(&m, 5, 5, NULL, &s) && strcmp(s.written, "MIX|LEVEL|1|2|3|4|1|2|3|4|") == 0 && s.controls == 12);
	CHECK(strstr(s.tip, "No headphones output"));
	m.headphones = true;
	CHECK(!show(&m, 5, 5, NULL, &s) && strncmp(s.tip, "Headphones: MIX", 15) == 0);
}

static void test_sides(void)
{
	struct mixer_row m = some(2);
	struct seen s;

	// Off its side, to the other, and back.
	CHECK(show(&m, 640, 10, NULL, &s) && m.sides[0] == MIXER_BOTH);
	CHECK(show(&m, 830, 10, NULL, &s) && m.sides[0] == MIXER_RIGHT);
	CHECK(show(&m, 640, 10, NULL, &s) && m.sides[0] == MIXER_LEFT && m.sides[1] == MIXER_RIGHT);
	// There is no deck 4.
	CHECK(!show(&m, 675, 28, NULL, &s) && m.sides[3] == MIXER_RIGHT);
	m.decks = 4;
	CHECK(show(&m, 675, 28, NULL, &s) && m.sides[3] == MIXER_LEFT);
}

static void test_values(void)
{
	struct mixer_row m = some(2);
	struct panel_use use = { .dragged = true, .moved = { 0, -30 } };
	struct seen s;

	CHECK(!show(&m, 491, 21, &use, &s) && fabsf(m.mix - 0.7f) < 0.001f && fabsf(m.level - 0.5f) < 0.001f);
	CHECK(!show(&m, 554, 21, &use, &s) && fabsf(m.level - 0.7f) < 0.001f);
	use = (struct panel_use){ .dragged = true };
	CHECK(show(&m, 711 + 22.5f, 22, &use, &s) && fabsf(m.fader - 0.25f) < 0.001f && fabsf(m.fader_at - area.x0 - 733.5f) < 0.01f);
	use = (struct panel_use){ .clicked = true, .with_key = true };
	CHECK(show(&m, 720, 22, &use, &s) && fabsf(m.fader - 0.5f) < 0.001f);
	use = (struct panel_use){ .double_clicked = true };
	m.fader = 1;
	CHECK(show(&m, 720, 22, &use, &s) && fabsf(m.fader - 0.5f) < 0.001f);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_mixer_row: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_sides();
	test_values();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "mixer row: all ok");
	return failures ? 1 : 0;
}
