// The rows of the trees: places and texts. Its argument is a font.

#include <string.h>

#include "../ui/tree.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

#define T(s) { s, sizeof(s) - 1 }

static void shown(const struct tree_row *t, float width)
{
	const struct rect r = { 10, 20, 10 + width, 35 };
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };

	s = (struct seen){ .click = { 20, 25 } };
	tree_row_show(&p, r, t);
	CHECK(s.controls == 1);
	// (A wheel is larger than the row.)
	check_panel(&p, (struct rect){ r.x0, r.y0, r.x1, r.y1 + 4 }, PANEL_LETTERS);
}

static void test_signs(void)
{
	for (int look = TREE_BRANCH; look <= TREE_COLUMN; look++) {
		for (int sign = TREE_NONE; sign <= TREE_CAPTURE; sign++) {
			struct tree_row t = { (enum tree_look)look, (enum tree_sign)sign, 0, T("A list"), 12, false, false };

			shown(&t, 300);
			CHECK(strcmp(s.written, look == TREE_COLUMN && (sign == TREE_FOLDER_OPEN || sign == TREE_FOLDER_CLOSED) ? "A list|" : "A list|12|") == 0);
			t.selected = true;
			t.count = -1;
			shown(&t, 300);
			CHECK(strcmp(s.written, "A list|") == 0);
		}
	}
}

static void test_long(void)
{
	struct tree_row t = { TREE_BRANCH, TREE_LIST, 20, T("A list with a name that is long"), 345, false, true };

	// The count ends 30 before the edge, moves to the edge if the name needs that, and then the name is cut off.
	shown(&t, 400);
	CHECK(strcmp(s.written, "A list with a name that is long|345|") == 0);
	CHECK(s.ends < 410 - 30);
	for (float width = 260; width > 120; width -= 1) {
		shown(&t, width);
		CHECK(s.ends <= 10 + width - 5.9f && s.ends >= 10 + width - 31);
	}
	shown(&t, 120);
	CHECK(strstr(s.written, "…|345|") && !strstr(s.written, "long"));
	CHECK(s.ends > 130 - 8 && s.ends < 130 - 5);
	// One without a name.
	t.name = (struct fx_text){ 0 };
	t.count = 0;
	shown(&t, 120);
	CHECK(strcmp(s.written, "0|") == 0);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_tree: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_signs();
	test_long();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "tree: all ok");
	return failures ? 1 : 0;
}
