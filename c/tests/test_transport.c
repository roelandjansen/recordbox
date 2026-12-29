// The column of buttons at the left of the player: its texts, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/transport.h"
#include "fake_panel.h"

static const struct rect area = { 10, 50, 90, 306 };

static struct text *text;
static int family;

// `x` and `y` are from the left top.
static struct transport_use show(const struct transport *t, float x, float y, const struct panel_use *use, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	struct transport_use done;

	*s = (struct seen){ .click = { area.x0 + x, area.y0 + y }, .use = use };
	done = transport_show(&p, area, t);
	check_panel(&p, area, PANEL_LETTERS);
	return done;
}

static void test_buttons(void)
{
	static const struct {
		float x;
		float y;
		uint32_t id;
	} buttons[] = {
		{ 25, 35, TRANSPORT_PREVIOUS }, { 55, 35, TRANSPORT_NEXT }, { 25, 81, TRANSPORT_BACK }, { 55, 81, TRANSPORT_FORWARD },
		{ 40, 111, TRANSPORT_LENGTH }, { 40, 214, TRANSPORT_PLAY }, { 40, 60, TRANSPORT_NOTHING }, { 40, 250, TRANSPORT_NOTHING },
	};
	struct transport t = { .jump = "4Beats", .jump_length = 6, .tips = true };
	struct seen s;

	for (int on = 0; on < 2; on++) {
		t.loaded = t.playing = t.cue_lit = on;
		for (size_t i = 0; i < sizeof(buttons) / sizeof(buttons[0]); i++) {
			const struct transport_use done = show(&t, buttons[i].x, buttons[i].y, NULL, &s);

			CHECK(done.clicked == buttons[i].id && !done.cue_pressed);
		}
		CHECK(s.controls == 7 && strcmp(s.written, "4Beats|CUE|") == 0 && strcmp(s.tip, "Play/Pause") == 0);
	}
	t.tips = false;
	show(&t, 0, 0, NULL, &s);
	CHECK(s.tip[0] == '\0');
}

static void test_cue(void)
{
	const struct transport t = { .loaded = true, .jump = "", .tips = true };
	struct panel_use use = { .hovered = true, .held = true, .pressed = true };
	struct transport_use done;
	struct seen s;

	done = show(&t, 40, 164, &use, &s);
	CHECK(done.cue_pressed && done.cue_held && done.clicked == TRANSPORT_NOTHING);
	use.pressed = false;
	done = show(&t, 40, 164, &use, &s);
	CHECK(!done.cue_pressed && done.cue_held);
	use = (struct panel_use){ .clicked = true };
	done = show(&t, 40, 164, &use, &s);
	CHECK(!done.cue_pressed && !done.cue_held && done.clicked == TRANSPORT_NOTHING);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_transport: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_buttons();
	test_cue();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "transport: all ok");
	return failures ? 1 : 0;
}
