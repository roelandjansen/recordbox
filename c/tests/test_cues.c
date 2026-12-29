// The panel of the cues: its texts, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/cues.h"
#include "fake_panel.h"

#define COMMENT(s) .comment = (s), .comment_length = sizeof(s) - 1

static const struct rect area = { 100, 50, 306, 306 };

static struct text *text;
static int family;

// `x` and `y` are from the left top.
static uint32_t show(const struct cues *c, float x, float y, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t clicked;

	*s = (struct seen){ .click = { area.x0 + x, area.y0 + y } };
	clicked = cues_show(&p, area, c);
	check_panel(&p, area, PANEL_LETTERS);
	return clicked;
}

static void test_tabs(void)
{
	struct cues c = { .tab = CUES_TAB_INFO, .tips = true };
	struct seen s;

	for (int low = 0; low < 2; low++) {
		c.low = low;
		for (uint32_t i = 0; i < CUES_TAB_COUNT; i++)
			CHECK(show(&c, 40 + 64 * (float)i, low ? 170 : 239, &s) == CUES_OPEN + i);
		CHECK(s.controls == 3 && strcmp(s.written, "MEMORY|HOT CUE|INFO|") == 0 && strcmp(s.tip, "Show INFO Panel") == 0);
	}
}

static void test_memory(void)
{
	struct cues c = { .tab = CUES_TAB_MEMORY, .tips = true };
	struct seen s;

	c.cues[0] = (struct cue){ .set = true, .start = 61.2344, COMMENT("break") };
	c.cues[1] = (struct cue){ .set = true, .loop = true, .active = true, .start = -1 };
	for (int low = 0; low < 2; low++) {
		const float pitch = low ? 15 : 22;
		const float first = 6 + pitch / 2;

		c.low = low;
		CHECK(show(&c, 60, first, &s) == CUES_ROW && show(&c, 188, first, &s) == CUES_DELETE);
		CHECK(show(&c, 95, first, &s) == CUES_ROW && show(&c, 95, first + pitch, &s) == CUES_ACTIVE + 1);
		CHECK(strcmp(s.tip, "Set Active Loop") == 0 && s.controls == 8);
		CHECK(show(&c, 60, first + 2 * pitch, &s) == CUES_NOTHING);
		CHECK(strcmp(s.written, "MEMORY|HOT CUE|INFO|01:01:234|break|00:00:000|∞|") == 0);
	}
	c.writing = 1;
	show(&c, 0, 0, &s);
	CHECK(!strstr(s.written, "break"));
}

static void test_hot(void)
{
	struct cues c = { .tab = CUES_TAB_HOT };
	struct seen s;

	for (int i = 0; i < CUES_MEMORY; i++)
		c.cues[i] = (struct cue){ .set = i != 1, .start = 59.99 + 60 * i };
	c.cues[7].comment = "a comment that is much too long for the panel at the right";
	c.cues[7].comment_length = strlen(c.cues[7].comment);
	CHECK(show(&c, 60, 19, &s) == CUES_ROW && show(&c, 181, 19, &s) == CUES_DELETE && show(&c, 60, 46, &s) == CUES_NOTHING);
	CHECK(show(&c, 60, 208, &s) == CUES_ROW + 7 && s.controls == 3 + 7 * 2);
	CHECK(strstr(s.written, "|A|00:59|B|C|02:59|") && strstr(s.written, "…|") && strcmp(s.tip, c.cues[7].comment) == 0);
}

// The field is in its row, and left of the cross.
static void test_field(void)
{
	for (int low = 0; low < 2; low++) {
		const struct rect list = cues_list(area, low);

		for (uint32_t i = 0; i < CUES_HOT; i++) {
			for (int tab = CUES_TAB_MEMORY; tab <= CUES_TAB_HOT; tab++) {
				const struct rect f = cues_field(area, (enum cues_tab)tab, low, i);

				CHECK(f.x0 > list.x0 && f.x1 < list.x1 && f.y0 > list.y0 && f.y1 < list.y1 && f.y1 - f.y0 >= 11);
			}
		}
	}
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_cues: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_tabs();
	test_memory();
	test_hot();
	test_field();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "cues: all ok");
	return failures ? 1 : 0;
}
