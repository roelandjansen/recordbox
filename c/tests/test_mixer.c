// The mixer: the texts, and what the mouse does. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/mixer.h"
#include "fake_panel.h"

static const struct rect area = { 10, 50, 260, 430 };

static struct text *text;
static int family;

static bool show(struct mixer *m, float x, float y, const struct panel_use *use, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	bool changed;

	*s = (struct seen){ .click = { area.x0 + x, area.y0 + y }, .use = use };
	changed = mixer_show(&p, area, m);
	check_panel(&p, area, PANEL_LETTERS);
	return changed;
}

static struct mixer some(uint32_t layout)
{
	struct mixer m = { .layout = layout, .gain_rest = 0.4f };

	for (int i = 0; i < MIXER_DECKS; i++)
		m.decks[i] = (struct mixer_deck){ .trim = 0.5f, .knobs = { 0.5f, 0.5f, 0.5f }, .fader = 1, .level = -10 * (float)i, .loaded = true, .gain = 0.7f, .amount = "+0.0dB", .amount_length = 6 };
	return m;
}

static void test_texts(void)
{
	struct mixer m = some(MIXER_TWO);
	struct seen s;

	CHECK(!show(&m, 200, 5, NULL, &s) && strcmp(s.written, "TRIM|HIGH|MID|LOW|CUE|TRIM|HIGH|MID|LOW|CUE|") == 0);
	m.stems = true;
	m.decks[0].stem = true;
	m.decks[1].gain_shows = true;
	CHECK(!show(&m, 200, 5, NULL, &s) && strcmp(s.written, "TRIM|VOCAL|INST|DRUMS|CUE|STEM|A-GAIN|HIGH|MID|LOW|CUE|STEM|") == 0);
	m.bass_apart = true;
	m.layout = MIXER_FOUR;
	CHECK(!show(&m, 248, 5, NULL, &s) && strncmp(s.written, "3|TRIM|HIGH|MID|LOW|CUE|STEM|1|TRIM|VOCAL|INST/BA.|DRUMS|CUE|STEM|2|A-GAIN|", 60) == 0);
	m.layout = MIXER_FOUR_HIGH;
	CHECK(!show(&m, 248, 230, NULL, &s) && strncmp(s.written, "TRIM|", 5) == 0);
}

// Every control does its own thing, and only that.
static void test_clicks(void)
{
	for (uint32_t layout = 0; layout <= MIXER_FOUR_HIGH; layout++) {
		const struct mixer_places y = mixer_places(layout);

		for (uint32_t i = 0; i < y.count; i++) {
			const struct mixer_column *x = &y.columns[i];
			struct mixer m = some(layout);
			struct mixer_deck *d = &m.decks[x->deck];
			struct seen s;

			m.stems = true;
			CHECK(show(&m, x->trim, y.trim + y.label, NULL, &s) && d->gain_shows);
			CHECK(show(&m, x->trim, y.trim + y.label, NULL, &s) && !d->gain_shows);
			for (int n = 0; n < MIXER_KNOBS; n++) {
				CHECK(show(&m, x->knobs, y.knobs[n] + y.label, NULL, &s) && d->knobs[n] < 0.01f);
				CHECK(show(&m, x->knobs, y.knobs[n] + y.label, NULL, &s) && d->knobs[n] > 0.49f);
			}
			CHECK(show(&m, x->fader, y.cue, NULL, &s) && d->cue && show(&m, x->fader, y.stem, NULL, &s) && d->stem);
			CHECK(show(&m, x->fader, (y.fader_top + y.fader_bottom) / 2, NULL, &s) && fabsf(d->fader - 0.5f) < 0.01f);
			CHECK(fabsf(d->fader_at - area.y0 - (y.fader_top + y.fader_bottom) / 2) < 0.01f);
			for (uint32_t n = 0; n < MIXER_DECKS; n++)
				CHECK(n == x->deck || (!m.decks[n].cue && !m.decks[n].stem && m.decks[n].fader > 0.99f));
		}
	}
}

static void test_knobs(void)
{
	struct mixer m = some(MIXER_TWO);
	struct panel_use use = { .dragged = true, .moved = { 5, -30 } };
	struct seen s;

	CHECK(show(&m, 27, 53, &use, &s) && fabsf(m.decks[0].knobs[0] - 0.7f) < 0.001f && m.decks[0].trim < 0.51f);
	use.fine = true;
	CHECK(show(&m, 27, 53, &use, &s) && fabsf(m.decks[0].knobs[0] - 0.72f) < 0.001f);
	use = (struct panel_use){ .double_clicked = true };
	CHECK(show(&m, 27, 53, &use, &s) && fabsf(m.decks[0].knobs[0] - 0.5f) < 0.001f);
	m.decks[0].gain_shows = true;
	CHECK(show(&m, 27, 20, &use, &s) && fabsf(m.decks[0].gain - 0.4f) < 0.001f);
	// There is no track.
	m.decks[0].gain = 0.7f;
	m.decks[0].loaded = false;
	CHECK(!show(&m, 27, 20, &use, &s) && m.decks[0].gain > 0.69f);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_mixer: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_clicks();
	test_knobs();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "mixer: all ok");
	return failures ? 1 : 0;
}
