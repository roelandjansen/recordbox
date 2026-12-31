// The names of the columns: what the mouse does, and which texts show. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/columns.h"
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

static const struct rect ROW = { 10, 20, 700, 34 };

static const struct columns_item ITEMS[] = {
	{ 0, T(""), 60 }, { 7, T("Track Title"), 120 }, { 3, T("Artist"), 100 }, { 9, T("BPM"), 80 }, { 5, T("A long name"), 40 },
};

static struct columns_use used(const struct columns *c, const struct panel_use *use, float x, float y)
{
	struct panel p = new_panel(ROW.x0 + x, ROW.y0 + y);
	struct columns_use u;

	s.use = use;
	u = columns_show(&p, ROW, c);
	check_panel(&p, ROW, PANEL_LETTERS);
	return u;
}

static void test_clicks(void)
{
	struct columns c = { ITEMS, 5, 2, true, true, false };
	struct columns_use u = used(&c, NULL, 100, 7);

	CHECK(u.clicked == 1 && !u.filter && u.moved == COLUMNS_NONE && u.marked == COLUMNS_NONE && u.resized == COLUMNS_NONE && !u.over_edge);
	CHECK(strncmp(s.written, "Track Title|Artist|BPM|A", 24) == 0 && strstr(s.written, "…|"));
	CHECK(s.controls == 9);
	u = used(&c, NULL, 15, 7);
	CHECK(u.filter && u.clicked == COLUMNS_NONE);
	u = used(&c, NULL, 45, 7);
	CHECK(!u.filter && u.clicked == COLUMNS_NONE);
	c.attributes = false;
	CHECK(!used(&c, NULL, 15, 7).filter);
	u = used(&c, NULL, 180, 7);
	CHECK(u.over_edge && fabsf(u.edge_shows) < 1.01f);
	u = used(&c, NULL, 600, 7);
	CHECK(u.clicked == COLUMNS_NONE && !u.over_edge);
}

// Column 1 (from 60 to 180) is held, and the mouse goes to x.
static struct columns_use move(float x, float y, bool let_go)
{
	const struct panel_use held = { .dragged = !let_go, .let_go = let_go, .has_at = true, .at = { ROW.x0 + x, ROW.y0 + y } };
	const struct columns c = { ITEMS, 5, 2, true, true, false };

	return used(&c, &held, 100, 7);
}

static void test_move(void)
{
	struct columns_use u = move(200, 7, false);

	CHECK(u.marked == 2 && fabsf(u.mark - (ROW.x0 + 180)) < 0.01f && u.moved == COLUMNS_NONE);
	u = move(270, 7, false);
	CHECK(u.marked == 3 && fabsf(u.mark - (ROW.x0 + 280)) < 0.01f);
	u = move(270, 7, true);
	CHECK(u.marked == COLUMNS_NONE && u.moved == 1 && u.before == 3);
	u = move(395, 7, true);
	CHECK(u.moved == 1 && u.before == 5);
	// Beside itself, on itself, over the first one, after the last one, and below the row.
	CHECK(move(200, 7, true).moved == COLUMNS_NONE && move(120, 7, true).moved == COLUMNS_NONE && move(30, 7, true).moved == COLUMNS_NONE);
	CHECK(move(500, 7, true).moved == COLUMNS_NONE && move(270, 40, true).moved == COLUMNS_NONE && move(270, 40, false).marked == COLUMNS_NONE);
}

static void test_edge(void)
{
	const struct columns c = { ITEMS, 5, COLUMNS_NONE, false, false, false };
	struct panel_use held = { .dragged = true, .has_at = true, .at = { ROW.x0 + 400, ROW.y0 + 7 }, .moved = { 15, 0 }, .hover = 1 };
	// Only the edge of the last one is there.
	struct columns_use u = used(&c, &held, 402, 7);

	CHECK(u.resized == 4 && fabsf(u.width - 55) < 0.01f && u.resize_done == COLUMNS_NONE && u.over_edge && fabsf(u.edge - (ROW.x0 + 400)) < 0.01f);
	held.moved.x = -900;
	CHECK(fabsf(used(&c, &held, 402, 7).width - 24) < 0.01f);
	held.moved.x = 9000;
	CHECK(fabsf(used(&c, &held, 402, 7).width - 800) < 0.01f);
	held = (struct panel_use){ .let_go = true };
	u = used(&c, &held, 402, 7);
	CHECK(u.resize_done == 4 && u.resized == COLUMNS_NONE);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_columns: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_clicks();
	test_move();
	test_edge();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "columns: all ok");
	return failures ? 1 : 0;
}
