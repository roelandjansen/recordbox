// The row above the list of tracks: places, texts, and what the mouse does. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/list_title.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct panel new_panel(float x, float y)
{
	s = (struct seen){ .click = { x, y } };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

#define T(s) { s, sizeof(s) - 1 }

static uint32_t used(const struct list_title *t, float width, float x, float y)
{
	const struct rect r = { 10, 20, 10 + width, 46 };
	struct panel p = new_panel(r.x0 + x, r.y0 + y);
	const uint32_t clicked = list_title_show(&p, r, t);

	check_panel(&p, r, PANEL_LETTERS);
	return clicked;
}

static void test_wide(void)
{
	struct list_title t = { .title = T("Collection (4 Tracks)"), .tips = true, .target = T("MASTER"), .target_tip = T("What it does") };
	const struct rect field = list_title_field((struct rect){ 10, 20, 1244, 46 }, false);

	CHECK(fabsf(field.x0 - 1048) < 0.01f && fabsf(field.x1 - 1224) < 0.01f && fabsf(field.y0 - 21) < 0.01f && fabsf(field.y1 - 45) < 0.01f);
	CHECK(used(&t, 1234, 750, 13) == LIST_TITLE_TRAFFIC && strcmp(s.tip, "Display sub-browser window.") == 0);
	CHECK(strcmp(s.written, "Collection (4 Tracks)|MASTER|") == 0);
	CHECK(used(&t, 1234, 802, 13) == LIST_TITLE_TARGET);
	CHECK(used(&t, 1234, 838, 13) == LIST_TITLE_VIEW && used(&t, 1234, 876, 13) == LIST_TITLE_VIEW + LIST_TITLE_ART_ALL);
	CHECK(used(&t, 1234, 935, 13) == LIST_TITLE_VIEW + LIST_TITLE_COLUMNS && used(&t, 1234, 973, 13) == LIST_TITLE_VIEW + LIST_TITLE_SUB);
	CHECK(used(&t, 1234, 1015, 13) == LIST_TITLE_SCOPE && used(&t, 1234, 289, 13) == LIST_TITLE_NOTHING);
	t.folders = t.traffic = true;
	t.title = (struct fx_text)T("A playlist whose name is much too long for the part that it has here");
	CHECK(used(&t, 1234, 289, 13) == LIST_TITLE_FOLDERS && strstr(s.written, "…|MASTER"));
	t.idle = true;
	CHECK(used(&t, 1234, 838, 13) == LIST_TITLE_NOTHING && !strstr(s.written, "MASTER"));
}

// Everything has a place in the row, or none.
static void test_narrow(void)
{
	struct list_title t = { .title = T("Collection (4 Tracks)"), .target = T("MASTER") };

	for (float width = 130; width < 1600; width += 7) {
		for (int sub = 0; sub < 2; sub++) {
			const struct rect r = { 10, 20, 10 + width, 46 };
			const struct rect f = list_title_field(r, sub);

			CHECK(f.x1 > f.x0 && (f.x1 <= r.x1 + 0.01f || f.x0 >= r.x1));
			CHECK(width < 560 || f.x1 <= r.x1 + 0.01f);
			t.sub = sub;
			used(&t, width, 0, 0);
		}
	}
	t.sub = true;
	CHECK(used(&t, 700, 0, 0) == LIST_TITLE_NOTHING && strcmp(s.written, "Collection (4 Tracks)|") == 0);
	CHECK(s.controls == 3);
}

static void test_palette(void)
{
	const struct rect r = { 0, 300, 1512, 900 };
	struct panel p = new_panel(1499.5f, 314);

	CHECK(list_title_palette_show(&p, r, false, true) == LIST_TITLE_PALETTE && s.tip[0]);
	check_panel(&p, r, PANEL_LETTERS);
	p = new_panel(1400, 314);
	CHECK(list_title_palette_show(&p, r, true, true) == LIST_TITLE_NOTHING);
	check_panel(&p, r, PANEL_LETTERS);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_list_title: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_wide();
	test_narrow();
	test_palette();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "list title: all ok");
	return failures ? 1 : 0;
}
