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
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "perf pads: all ok");
	return failures ? 1 : 0;
}
