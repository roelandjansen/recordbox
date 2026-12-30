// The PAD EDITOR: places, texts, and what the mouse does. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/pad_editor.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct pad_editor_use used(const struct pad_editor *e, float x, float y)
{
	const struct rect r = { 10, 20, 650, 598 };
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
	struct pad_editor_use u;

	s = (struct seen){ .click = { r.x0 + x, r.y0 + y } };
	u = pad_editor_show(&p, r, e);
	check_panel(&p, r, PANEL_LETTERS);
	return u;
}

#define T(s) { s, sizeof(s) - 1 }

static void test_controls(void)
{
	struct pad_editor e = { .own = true };

	CHECK(fabsf(pad_editor_size().x - 640) < 0.01f && fabsf(pad_editor_size().y - 578) < 0.01f);
	CHECK(used(&e, 20, 15).clicked == PAD_EDITOR_TAB && used(&e, 200, 15).clicked == PAD_EDITOR_TAB + 1);
	CHECK(used(&e, 30, 90).clicked == PAD_EDITOR_MODE && !used(&e, 30, 90).list);
	CHECK(used(&e, 480, 130).clicked == PAD_EDITOR_MODE + 7 && !used(&e, 480, 130).list);
	CHECK(used(&e, 610, 130).clicked == PAD_EDITOR_MODE + 7 && used(&e, 610, 130).list);
	CHECK(used(&e, 30, 210).clicked == PAD_EDITOR_TEMPLATES);
	CHECK(used(&e, 30, 250).clicked == PAD_EDITOR_PAD && used(&e, 610, 550).clicked == PAD_EDITOR_PAD + 15);
	CHECK(used(&e, 170, 250).clicked == PAD_EDITOR_NOTHING);
	// Those of another mode cannot be changed.
	e.own = false;
	CHECK(used(&e, 30, 210).clicked == PAD_EDITOR_NOTHING && used(&e, 30, 250).clicked == PAD_EDITOR_NOTHING);
}

static void test_texts(void)
{
	struct pad_editor e = { .own = true, .mode = 1 };

	e.modes[0] = (struct fx_text)T("HOT CUE");
	e.modes[1] = (struct fx_text)T("USER 1");
	e.pads[0] = (struct pad_editor_pad){ T("BEAT JUMP"), T("-4") };
	e.pads[15] = (struct pad_editor_pad){ T("A NAME THAT IS MUCH TOO LONG FOR IT"), T("A") };
	used(&e, 0, 300);
	CHECK(strncmp(s.written, "ASSIGN 1|ASSIGN 2|PERFORMANCE MODE|PERFORMANCE PADS|HOT CUE|USER 1|TEMPLATES|BEAT JUMP|-4|A NAME", 96) == 0);
	CHECK(!strstr(s.written, "FOR IT") && strstr(s.written, "…|A|"));
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_pad_editor: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_controls();
	test_texts();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "pad editor: all ok");
	return failures ? 1 : 0;
}
