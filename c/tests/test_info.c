// What INFO shows beside the players: its texts, and what the mouse does. Its argument is a font.

#include <string.h>

#include "../ui/info.h"
#include "fake_panel.h"

#define TEXT(s) { s, sizeof(s) - 1 }

static const struct rect area = { 100, 50, 290, 269 };
static const struct info plain = { .loaded = true, .rating = 2, .color = 3, .names = { TEXT("No Color"), TEXT("Pink"), TEXT("Red"), TEXT("Orange") },
	.tags = TEXT("Deep, House"), .format = TEXT("FLAC") };

static struct text *text;
static int family;

// `x` and `y` are from the left top.
static uint32_t show(const struct info *i, float x, float y, struct seen *s)
{
	struct panel p = { .text = text, .scale = 1.5f, .families = { family, family }, .host = { s, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t clicked;

	*s = (struct seen){ .click = { area.x0 + x, area.y0 + y } };
	clicked = info_show(&p, area, i);
	if (i->loaded)
		check_panel(&p, area, PANEL_LETTERS);
	else
		mesh_free(&p.mesh);
	return clicked;
}

static void test_texts(void)
{
	struct info i = plain;
	struct seen s;

	CHECK(show(&i, -50, -50, &s) == INFO_NOTHING && strcmp(s.written, "Orange|Deep, House|") == 0 && s.controls == INFO_STARS);
	show(&i, 50, 100, &s);
	CHECK(strcmp(s.written, "Orange|Deep, House|FLAC|") == 0);
	show(&i, 50, 47, &s);
	CHECK(strcmp(s.written, "Deep, House|FLAC|") == 0 && s.controls == INFO_STARS + INFO_COLORS);
	i.tags = (struct info_text)TEXT("Deep, House, With a vocal, For late at night, Slow");
	show(&i, -50, -50, &s);
	CHECK(strstr(s.written, "…|") && strcmp(s.tip, i.tags.s) == 0 && s.ends <= area.x1 - 5);
	i.loaded = false;
	show(&i, 50, 47, &s);
	CHECK(s.written[0] == '\0' && s.controls == 0);
}

static void test_clicks(void)
{
	struct seen s;

	for (uint32_t n = 0; n < INFO_STARS; n++)
		CHECK(show(&plain, 15.75f + 16 * (float)n, 16, &s) == INFO_STAR + n);
	for (uint32_t n = 0; n < INFO_COLORS; n++)
		CHECK(show(&plain, 17 + 18 * (float)n, 47, &s) == INFO_COLOR + n);
	CHECK(show(&plain, 100, 16, &s) == INFO_NOTHING && show(&plain, 26, 47, &s) == INFO_NOTHING);
}

static void test_places(void)
{
	const struct rect row = info_color_row(area);
	const struct rect field = info_field(area);

	CHECK(row.y1 <= field.y0 && field.x1 < area.x1 && field.y1 < area.y0 + 110);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_info: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_texts();
	test_clicks();
	test_places();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "info: all ok");
	return failures ? 1 : 0;
}
