// MIX POINT LINK: places, texts, and what the mouse does. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/mix_link.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct panel fresh(float x, float y, struct panel_use *use)
{
	s = (struct seen){ .click = { x, y }, .use = use };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

#define T(s) { s, sizeof(s) - 1 }

static struct mix_link some(void)
{
	const struct mix_deck deck = { true, true, 200, 50, -1, -1 };
	struct mix_link m = { .decks = { deck, deck }, .deck_count = 2, .times = true, .view = 40, .span = 80, .guide = T("Click it."), .tips = true };

	m.decks[0].out = 65;
	m.decks[1].in = 3.5;
	m.out = 1;
	m.in = 2;
	return m;
}

// At x and y of the panel.
static struct mix_link_use link_at(struct mix_link *m, float w, float x, float y, struct panel_use *use)
{
	const struct rect r = { 10, 20, 10 + w, 20 + mix_link_height(m->deck_count, m->times) };
	struct panel p = fresh(10 + x, 20 + y, use);
	const struct mix_link_use used = mix_link_show(&p, r, m);

	check_panel(&p, r, PANEL_LETTERS);
	return used;
}

static void test_buttons(void)
{
	const struct { float x; uint32_t id; } row[] = { { 50, MIX_SET_IN }, { 110, MIX_SET_OUT }, { 176, MIX_BACK }, { 211, MIX_ON }, { 273, MIX_SILENT }, { 310, MIX_EDIT },
		{ 375, MIX_MOVE }, { 480, MIX_LINK }, { 600, MIX_NOTHING } };
	struct mix_link m = some();

	for (size_t i = 0; i < sizeof(row) / sizeof(row[0]); i++)
		CHECK(link_at(&m, 1100, row[i].x, 14, NULL).clicked == row[i].id);
	CHECK(strcmp(s.written, "MIX IN|MIX OUT|EDIT|MIX POINT LINK|00:40|00:53|01:07|01:20|01:33|01:46|1|A|2|B|MIX IN :|DECK2    0:03|MIX OUT :|DECK1    1:05|Click it.|") == 0);
	// Only a point that is there can be taken away.
	CHECK(link_at(&m, 1100, 38, 108, NULL).clicked == MIX_NOTHING && link_at(&m, 1100, 72, 108, NULL).clicked == MIX_MARK_OUT);
	CHECK(link_at(&m, 1100, 38, 177, NULL).clicked == MIX_MARK_IN + 1 && link_at(&m, 1100, 72, 177, NULL).clicked == MIX_NOTHING);
	CHECK(link_at(&m, 1100, 170, 226, NULL).clicked == MIX_CLEAR_IN && link_at(&m, 1100, 354, 226, NULL).clicked == MIX_CLEAR_OUT);
	m.in = m.out = 0;
	CHECK(link_at(&m, 1100, 170, 226, NULL).clicked == MIX_NOTHING && !strstr(s.written, "DECK"));
}

static void test_overview(void)
{
	struct mix_link m = some();
	struct mix_link_use used = link_at(&m, 1100, 100 + 500, 40, NULL);

	// What was clicked comes to the middle of the lanes.
	CHECK(used.moved && used.on_times && fabs(m.view - 60) < 0.01);
	link_at(&m, 1100, 101, 40, NULL);
	CHECK(m.view == 0);
	link_at(&m, 1100, 1099, 40, NULL);
	CHECK(fabs(m.view - 159.8) < 0.01);
	used = link_at(&m, 1100, 600, 60, NULL);
	CHECK(!used.moved && used.on_times && !link_at(&m, 1100, 600, 100, NULL).on_times);
	// Without a track there is none.
	m.decks[0] = m.decks[1] = (struct mix_deck){ .in = -1, .out = -1 };
	used = link_at(&m, 1100, 600, 40, NULL);
	CHECK(!used.moved && !used.on_times);
}

// However narrow the window is, all of it is inside. A guide is broken into two lines, or one that is whole in its tip.
static void test_places(void)
{
	static const char guide[] = "The track can be set to start playing automatically. Click the button for it.";
	struct mix_link m = some();

	for (uint32_t count = 2; count <= 4; count += 2) {
		for (int times = 0; times < 2; times++) {
			const struct rect r = { 0, 0, 1000, mix_link_height(count, times) };

			for (uint32_t i = 0; i < count; i++) {
				const struct rect a = mix_lane_place(r, i, count, times);

				CHECK(a.x0 == 100 && a.x1 == 1000 && a.y0 >= (times ? 71 : 28) && a.y1 <= r.y1 - 28);
				CHECK(!i || a.y0 == mix_lane_place(r, i - 1, count, times).y1);
			}
			m.deck_count = count;
			m.times = times;
			link_at(&m, 540, -50, -50, NULL);
		}
	}
	m = some();
	m.guide = (struct fx_text){ guide, sizeof(guide) - 1 };
	link_at(&m, 560, 450, 226, NULL);
	CHECK(strstr(s.written, "…") && strcmp(s.tip, guide) == 0);
	link_at(&m, 700, 450, 226, NULL);
	CHECK(!strstr(s.written, "…") && strcmp(s.tip, guide) != 0);
}

static struct mix_lane_use lane_at(const struct mix_lane *l, float x, float y, struct panel_use *use)
{
	const struct rect r = { 100, 50, 1100, 119 };
	struct panel p = fresh(100 + x, 50 + y, use);
	const struct mix_lane_use used = mix_lane_show(&p, r, l);

	check_panel(&p, r, PANEL_LETTERS);
	return used;
}

static void test_lane(void)
{
	const struct mix_beat beats[] = { { 20, true }, { 20.5, false }, { 21, false } };
	const struct mix_cue cues[] = { { 30, { 255, 0, 0, 255 } }, { 30.8, { 0, 255, 0, 255 } } };
	struct mix_lane l = { .view = 10, .scale = 10, .beats = beats, .beat_count = 3, .cues = cues, .cue_count = 2, .cue = 60, .in = 32, .out = -1, .silent = 12, .position = 25,
		.bars = T("-1.2Bars") };
	struct panel_use drag = { .dragged = true, .moved = { -12, 3 } };
	struct mix_lane_use used = lane_at(&l, 300, 35, NULL);

	CHECK(strcmp(s.written, "[|-1.2Bars|") == 0);
	CHECK(used.clicked && !used.on_cue && fabs(used.at - 40) < 0.001);
	// The nearest cue, on its sign only: at the top, and the current one at the bottom.
	used = lane_at(&l, 203, 4, NULL);
	CHECK(used.clicked && used.on_cue && used.at == 30);
	used = lane_at(&l, 205, 4, NULL);
	CHECK(used.on_cue && used.at == 30.8);
	CHECK(!lane_at(&l, 203, 35, NULL).on_cue && !lane_at(&l, 220, 4, NULL).on_cue);
	used = lane_at(&l, 503, 66, NULL);
	CHECK(used.on_cue && used.at == 60);
	CHECK(lane_at(&l, 300, 35, &drag).moved == 0);
	l.moves = true;
	used = lane_at(&l, 300, 35, &drag);
	CHECK(!used.clicked && used.moved == -12);
	CHECK(!lane_at(&l, 300, 35, NULL).clicked);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_mix_link: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_buttons();
	test_overview();
	test_places();
	test_lane();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "mix point link: all ok");
	return failures ? 1 : 0;
}
