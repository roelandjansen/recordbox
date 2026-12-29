// The pads for PAD FX, SAMPLER and SEQ. CALL: their texts and places, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/perf_play.h"
#include "fake_panel.h"

#define TEXT(s) { (s), sizeof(s) - 1 }

static struct text *text;
static int family;
static const struct rect area = { 100, 50, 459, 137 };
static struct seen s;

static struct panel begin(float x, float y)
{
	s = (struct seen){ .click = { area.x0 + x, area.y0 + y } };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

static uint32_t effects(const struct fx_pad *f, enum play_form form, float x, float y)
{
	struct panel p = begin(x, y);
	const uint32_t done = fx_pads_show(&p, area, form, f);

	check_panel(&p, area, PANEL_LETTERS);
	return done;
}

static uint32_t row(const struct fx_row *f, bool right, float x)
{
	const struct rect r = { area.x0, area.y0, area.x0 + 126, area.y0 + 17 };
	struct panel p = begin(x, 8);
	const uint32_t done = fx_row_show(&p, r, right, f);

	check_panel(&p, r, PANEL_LETTERS);
	return done;
}

static void test_effects(void)
{
	const struct fx_row f = { .bank = 1 };
	const struct fx_row second = { .second = true };
	struct fx_pad pads[PLAY_PADS];

	for (int i = 0; i < PLAY_PADS; i++)
		pads[i] = (struct fx_pad){ .name = TEXT("ECHO"), .value = TEXT("1/2"), .tip = TEXT("ECHO\nBEAT: 1/2"), .lit = i == 1 };
	pads[2].release = true;
	pads[3].value = (struct play_text){ 0 };
	CHECK(effects(pads, PLAY_LIST, 50, 10) == PLAY_PAD && strncmp(s.written, "1/2|ECHO|1/2|ECHO|R|1/2|ECHO|ECHO|1/2|", 38) == 0 && strcmp(s.tip, "ECHO\nBEAT: 1/2") == 0);
	CHECK(effects(pads, PLAY_LIST, 250, 70) == PLAY_PAD + 7 && effects(pads, PLAY_LIST, 50, 20) == PLAY_NOTHING);
	CHECK(effects(pads, PLAY_LOW, 250, 60) == PLAY_PAD + 7);
	// A long name ends before the value.
	pads[0].name = (struct play_text)TEXT("AN EFFECT WHOSE NAME IS TOO LONG");
	effects(pads, PLAY_LIST, 50, 10);
	CHECK(strstr(s.written, "|…|"));

	CHECK(row(&f, false, 10) == PLAY_BANK && row(&f, false, 40) == PLAY_BANK + 1 && row(&f, false, 74) == PLAY_EDIT && row(&f, false, 100) == PLAY_PAGE);
	CHECK(strcmp(s.written, "1|2|1 - 8|") == 0 && row(&second, true, 120) == PLAY_BANK && row(&second, true, 20) == PLAY_PAGE && strcmp(s.written, "1|2|9 - 16|") == 0);
}

static void test_sampler(void)
{
	struct sampler_pad pads[PLAY_PADS] = { [0] = { .name = TEXT("Horn") }, [1] = { .name = TEXT("a sample with a name that does not fit") }, [7] = { .off = true } };
	struct panel p = begin(50, 30);

	CHECK(sampler_pads_show(&p, area, PLAY_LIST, 9, pads) == PLAY_PAD + 1);
	CHECK(strncmp(s.written, "9|Horn|10|a sample", 18) == 0 && strstr(s.written, "|…|11|12|13|14|15|16|") && strcmp(s.tip, "a sample with a name that does not fit") == 0);
	check_panel(&p, area, PANEL_LETTERS);
	p = begin(250, 70);
	CHECK(sampler_pads_show(&p, area, PLAY_LIST, 1, pads) == PLAY_NOTHING);
	check_panel(&p, area, PANEL_LETTERS);
}

static uint32_t sequences(const struct sequence_pad *l, float x, float y)
{
	// 160 high, as in two columns of decks.
	const struct rect r = { area.x0, area.y0, area.x0 + 269, area.y0 + 160 };
	struct panel p = begin(x, y);
	const uint32_t done = sequence_pads_show(&p, r, PLAY_COLUMN, l);

	check_panel(&p, r, PANEL_LETTERS);
	return done;
}

static void test_sequences(void)
{
	struct sequence_pad pads[PLAY_PADS];

	for (int i = 0; i < PLAY_PADS; i++)
		pads[i] = (struct sequence_pad){ .name = TEXT("Beat"), .bars = 1, .saved = i == 7 };
	pads[1].bars = 4;
	CHECK(sequences(pads, 50, 10) == PLAY_PAD && strncmp(s.written, "P1|Beat|1Bar|P2|Beat|4Bars|P3|", 30) == 0);
	CHECK(sequences(pads, 260, 10) == PLAY_PAD && sequences(pads, 50, 157) == PLAY_PAD + 7);
	CHECK(sequences(pads, 260, 149) == PLAY_DELETE + 7 && strcmp(s.tip, "Delete selected sequence") == 0);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_perf_play: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_effects();
	test_sampler();
	test_sequences();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "perf play: all ok");
	return failures ? 1 : 0;
}
