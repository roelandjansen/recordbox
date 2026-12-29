// The pads of a deck in PERFORMANCE: their texts, scrolling, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/perf_pads.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static const struct rect area = { 100, 50, 459, 137 };
static struct seen s;
static float scrolled;

static struct panel begin(float x, float y)
{
	s = (struct seen){ .click = { area.x0 + x, area.y0 + y } };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

static uint32_t hot(const struct hot_pads *h, float x, float y, float wheel)
{
	struct panel p = begin(x, y);
	uint32_t done;

	p.wheel.y = wheel;
	done = hot_pads_show(&p, area, h, &scrolled);
	CHECK(!p.cut);
	check_panel(&p, area, PANEL_LETTERS);
	return done;
}

static void test_list(void)
{
	struct hot_pads h = { .form = PADS_LIST, .loaded = true };

	h.pads[1] = (struct hot_pad){ .set = true, .start = 75.9, .comment = "in", .comment_length = 2 };
	h.pads[8] = (struct hot_pad){ .set = true, .loop = true, .comment = "a rather long comment for this pad", .comment_length = 34 };
	scrolled = 0;
	CHECK(hot(&h, 50, 10, 0) == PADS_PAD && strcmp(s.written, "A|B|01:15|in|C|D|E|F|G|H|") == 0);
	CHECK(hot(&h, 50, 30, 0) == PADS_PAD + 1 && hot(&h, 161, 30, 0) == PADS_DELETE + 1 && hot(&h, 250, 70, 0) == PADS_PAD + 7);
	// The mouse at its end scrolls by one view; the bar is below the pads.
	CHECK(hot(&h, 350, 85, 0) == PADS_NOTHING && scrolled == 1);
	CHECK(hot(&h, 50, 10, 0) == PADS_PAD + 8 && strncmp(s.written, "I|00:00|a rather", 16) == 0 && strstr(s.written, "|…|"));
	CHECK(strcmp(s.tip, "Clear a Hot Cue.") == 0 && strstr(s.written, "|P|") && !strstr(s.written, "|H|"));
	// The wheel.
	CHECK(hot(&h, 50, 70, 100) == PADS_PAD + 7 && scrolled > 0.7f && scrolled < 0.75f);
	hot(&h, 50, 70, 1000);
	CHECK(scrolled == 0);
	hot(&h, 50, -20, -100);
	CHECK(scrolled == 0);
	// Its comment is in a field.
	h.writing = 2;
	CHECK(hot(&h, 50, 10, 0) == PADS_PAD && strcmp(s.written, "A|B|01:15|C|D|E|F|G|H|") == 0);
	CHECK(hot_pads_field((struct rect){ 0, 0, 178, 19 }, PADS_LIST).x0 == 66 && hot_pads_field((struct rect){ 0, 0, 90, 19 }, PADS_LIST).x0 == 2);
	h.writing = 0;
	// Without a track nothing happens, and one that is chosen cannot be deleted.
	h.choose = true;
	h.chosen = 2;
	CHECK(hot(&h, 161, 30, 0) == PADS_PAD + 1);
	h.loaded = false;
	CHECK(hot(&h, 161, 30, 0) == PADS_NOTHING);
}

static void test_forms(void)
{
	struct hot_pads h = { .form = PADS_COLUMN, .loaded = true };

	scrolled = 0;
	CHECK(hot(&h, 50, 30, 0) == PADS_PAD + 1 && strcmp(s.written, "A|B|C|D|E|") == 0);
	h.form = PADS_GRID;
	CHECK(hot(&h, 350, 70, 0) == PADS_PAD + 7 && strcmp(s.written, "A|B|C|D|E|F|G|H|") == 0);
	scrolled = 1;
	CHECK(hot(&h, 10, 10, 0) == PADS_PAD + 8);
}

static void test_mode(void)
{
	const struct rect r = { area.x0, area.y0, area.x0 + 70, area.y0 + 20 };
	struct panel p = begin(10, 10);

	CHECK(pads_mode_show(&p, r, "HOT CUE", 7, true) && strcmp(s.tip, "Displays the PAD mode.") == 0);
	check_panel(&p, r, PANEL_LETTERS);
	p = begin(90, 10);
	CHECK(!pads_mode_show(&p, r, "ACT. CENSOR", 11, false) && s.tip[0] == 0 && s.ends < r.x1 - 13);
	check_panel(&p, r, PANEL_LETTERS);
}

static uint32_t labels(const struct label_pads *l, float x, float y)
{
	struct panel p = begin(x, y);
	const uint32_t done = label_pads_show(&p, area, l, &scrolled);

	check_panel(&p, area, PANEL_LETTERS);
	return done;
}

static void test_labels(void)
{
	struct label_pads l = { .form = PADS_LIST, .loaded = true, .size = 10, .count = 10 };

	for (int i = 0; i < 10; i++)
		l.pads[i] = (struct label_pad){ .label = "0123456789" + i, .length = 1, .lit = i == 2, .edge = i == 3 };
	scrolled = 0;
	CHECK(labels(&l, 250, 30) == PADS_PAD + 5 && strcmp(s.written, "0|1|2|3|4|5|6|7|") == 0);
	l.form = PADS_GRID;
	l.page = true;
	l.count = 8;
	l.pads[6].label = NULL;
	l.pads[7] = (struct label_pad){ .label = "KEY\nSYNC", .length = 8 };
	CHECK(labels(&l, 350, 70) == PADS_PAD + 7 && strcmp(s.written, "0|1|2|3|4|5|SYNC|KEY|") == 0);
	CHECK(labels(&l, 230, 70) == PADS_NOTHING && s.controls == 7);
	l.loaded = false;
	CHECK(labels(&l, 350, 70) == PADS_NOTHING);
}

static uint32_t jumps(const struct jump_pads *j, float x, float y)
{
	struct panel p = begin(x, y);
	const uint32_t done = jump_pads_show(&p, area, j, &scrolled);

	check_panel(&p, area, PANEL_LETTERS);
	return done;
}

static void test_jumps(void)
{
	struct jump_pads j = { .form = PADS_LIST, .loaded = true };

	scrolled = 0;
	CHECK(jumps(&j, 30, 10) == PADS_PAD && jumps(&j, 130, 10) == PADS_PAD + 1 && jumps(&j, 330, 70) == PADS_PAD + 15);
	CHECK(strcmp(s.written, "FINE|1/8|1/4|1/2|1|2|4|8|") == 0);
	j.form = PADS_GRID;
	j.first = 10;
	CHECK(jumps(&j, 230, 10) == PADS_PAD + 22 && strcmp(s.written, "64|128|") == 0 && jumps(&j, 30, 70) == PADS_NOTHING);
}

static void test_below(void)
{
	const struct rect r = { area.x0, area.y0, area.x0 + 65, area.y0 + 18 };
	struct panel p = begin(10, 10);

	CHECK(pads_pages_show(&p, r, false, true, "PAGE 1", 6, true) == PADS_NOTHING && strcmp(s.tip, "PAGE 1") == 0);
	mesh_free(&p.mesh);
	p = begin(36, 10);
	CHECK(pads_pages_show(&p, r, false, true, "PAGE 1", 6, false) == PADS_ON && s.tip[0] == 0);
	mesh_free(&p.mesh);
	p = begin(10, 10);
	CHECK(pads_keys_show(&p, r, false, false, 'C', true) == PADS_EDIT && strcmp(s.written, "C|") == 0);
	check_panel(&p, r, PANEL_LETTERS);
	p = begin(10, 10);
	CHECK(pads_keys_show(&p, r, true, true, 0, true) == PADS_CUE && strcmp(s.written, "---|") == 0);
	check_panel(&p, r, PANEL_LETTERS);
}

static void test_user(void)
{
	struct label_pads l = { .form = PADS_LIST, .loaded = true, .size = 10, .count = 16 };

	for (int i = 0; i < 16; i++)
		l.pads[i] = (struct label_pad){ .label = "4", .length = 1, .arrow = i == 1 ? -1 : 0, .off = i == 2 };
	l.pads[0] = (struct label_pad){ .label = "00:01:500", .length = 9, .cue = 'C', .set = true };
	l.pads[3] = (struct label_pad){ .label = "", .cue = 'D' };
	scrolled = 0;
	CHECK(labels(&l, 50, 10) == PADS_PAD && strcmp(s.written, "C|00:01:500|4|4|D|4|4|4|4|") == 0);
	CHECK(labels(&l, 50, 50) == PADS_NOTHING && labels(&l, 50, 70) == PADS_PAD + 3);
}

static uint32_t memory(const struct memory_pads *m, float x, float y)
{
	struct panel p = begin(x, y);
	const uint32_t done = memory_pads_show(&p, area, m, &scrolled);

	check_panel(&p, area, PANEL_LETTERS);
	return done;
}

static void test_memory(void)
{
	struct memory_pads m = { .form = PADS_LIST, .count = 8 };

	m.pads[0] = (struct hot_pad){ .set = true, .start = 61.2345, .comment = "in", .comment_length = 2 };
	m.pads[4] = (struct hot_pad){ .set = true, .loop = true, .comment = "a rather long comment for this pad", .comment_length = 34 };
	scrolled = 0;
	CHECK(memory(&m, 50, 10) == PADS_PAD && strncmp(s.written, "01:01:235|in|00:00:000|a", 24) == 0 && strstr(s.written, "|…|"));
	CHECK(memory(&m, 161, 10) == PADS_DELETE && memory(&m, 341, 10) == PADS_DELETE + 4 && memory(&m, 50, 30) == PADS_NOTHING);
}

static void test_eight(void)
{
	struct label_pads l = { .form = PADS_LIST, .page = true, .loaded = true, .size = 10, .count = 8 };

	for (int i = 0; i < 8; i++)
		l.pads[i] = (struct label_pad){ .label = "12345678" + i, .length = 1, .held = i == 2 };
	l.pads[1].corner = "1/2";
	l.pads[1].corner_length = 3;
	CHECK(labels(&l, 250, 75) == PADS_PAD + 7 && strcmp(s.written, "1|2|1/2|3|4|5|6|7|8|") == 0);
	// All of the last one shows.
	l.form = PADS_COLUMN;
	CHECK(labels(&l, 250, 76) == PADS_NOTHING && labels(&l, 250, 84) == PADS_PAD + 7);
}

static uint32_t slicer(const struct slicer_row *l, float x)
{
	const struct rect r = { area.x0, area.y0, area.x0 + 194, area.y0 + 18 };
	struct panel p = begin(x, 9);
	const uint32_t done = slicer_row_show(&p, r, l, true);

	check_panel(&p, r, PANEL_LETTERS);
	return done;
}

static uint32_t censor(float x)
{
	const struct rect r = { area.x0, area.y0, area.x0 + 120, area.y0 + 18 };
	struct panel p = begin(x, 9);
	const uint32_t done = censor_row_show(&p, r, true);

	// (It has no text, so check_panel is not for it.)
	CHECK(!p.mesh.failed && p.part_count == 1);
	mesh_free(&p.mesh);
	return done;
}

static void test_rows(void)
{
	const struct slicer_row l = { .length = { "8", 1, false, true }, .roll = { "1/2", 3, true, false } };

	CHECK(slicer(&l, 10) == PADS_LOOP && strcmp(s.written, "8|1/2|") == 0 && s.controls == 7);
	CHECK(slicer(&l, 37) == PADS_SHIFT_BACK && slicer(&l, 58) == PADS_SHIFT_ON);
	CHECK(slicer(&l, 80) == PADS_NOTHING && slicer(&l, 120) == PADS_LONGER && slicer(&l, 100) == PADS_NOTHING);
	CHECK(slicer(&l, 140) == PADS_ROLL_SHORTER && slicer(&l, 185) == PADS_NOTHING);
	CHECK(censor(10) == PADS_BACK && censor(50) == PADS_ON && censor(80) == PADS_SHORTER && censor(107) == PADS_LONGER && censor(68) == PADS_NOTHING);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_perf_pads: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_list();
	test_forms();
	test_mode();
	test_labels();
	test_eight();
	test_rows();
	test_user();
	test_memory();
	test_jumps();
	test_below();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "perf pads: all ok");
	return failures ? 1 : 0;
}
