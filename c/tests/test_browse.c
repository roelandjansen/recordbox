// The column browser and the scroll bar of the list of tracks. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/browse.h"
#include "../ui/scroll.h"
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

static void test_browse(void)
{
	const struct browse_row rows[] = { { T("All"), 12, true }, { T("Demo"), 5, false }, { T("A name that has no room for all of it in here"), 1234, false } };
	const struct rect r = { 10, 20, 170, 68 };
	const struct rect all = { 10, 20, 610, 170 };
	struct panel p = new_panel(50, 45);

	CHECK(browse_rows_show(&p, r, rows, 3, 7) == 8 && strncmp(s.written, "All| (12)|Demo| (5)|A name", 26) == 0);
	CHECK(strstr(s.written, "…| (1234)|") && s.ends <= r.x1);
	check_panel(&p, r, PANEL_LETTERS);
	p = new_panel(300, 45);
	CHECK(browse_rows_show(&p, r, rows, 3, 0) == UINT32_MAX);
	check_panel(&p, r, PANEL_LETTERS);
	p = new_panel(0, 0);
	browse_show(&p, all);
	CHECK(strcmp(s.written, "Genre|Artist|Album|") == 0);
	check_panel(&p, all, PANEL_LETTERS);
	CHECK(fabsf(browse_place(all, 1).x0 - 211) < 0.01f && fabsf(browse_place(all, 1).y0 - 34) < 0.01f && browse_place(all, 2).y1 == all.y1);
}

// The mouse is at y, and has pressed the button just now or before.
static bool scroll(struct scroll *b, float y, bool pressed, bool dragged)
{
	const struct rect r = { 500, 20, 512, 346 };
	const struct panel_use use = { .pressed = pressed, .dragged = dragged, .has_at = pressed || dragged, .at = { 506, y } };
	struct panel p = new_panel(506, 200);
	bool moved;

	s.use = &use;
	moved = scroll_show(&p, r, b);
	check_panel(&p, r, PANEL_LETTERS);
	return moved;
}

// The rail goes from 34 to 334, and the handle has 100 of it.
static void test_scroll(void)
{
	struct scroll b = { .top = 14, .shown = 300, .all = 900, .at = 0 };

	CHECK(!scroll(&b, 0, false, false) && b.at == 0);
	// Held at 30 from its top, it stays, and then goes with the mouse.
	CHECK(scroll(&b, 64, true, true) && fabsf(b.at) < 0.01f && fabsf(b.held - 30) < 0.01f);
	CHECK(scroll(&b, 114, false, true) && fabsf(b.at - 150) < 0.01f);
	CHECK(scroll(&b, 900, false, true) && fabsf(b.at - 600) < 0.01f);
	CHECK(scroll(&b, 264, false, true) && fabsf(b.at - 600) < 0.01f);
	CHECK(scroll(&b, 164, false, true) && fabsf(b.at - 300) < 0.01f);
	CHECK(scroll(&b, -90, false, true) && b.at == 0);
	// Beside it, its middle goes there.
	CHECK(scroll(&b, 234, true, true) && fabsf(b.at - 450) < 0.01f && fabsf(b.held - 50) < 0.01f);
	// Nothing to scroll.
	b = (struct scroll){ .top = 14, .shown = 300, .all = 200 };
	CHECK(!scroll(&b, 100, true, true) && s.controls == 0);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_browse: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_browse();
	test_scroll();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "browse and scroll: all ok");
	return failures ? 1 : 0;
}
