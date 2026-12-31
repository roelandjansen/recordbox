// The window of a dialog, the settings of Automix and the filter. Its argument is a font.

#include <math.h>

#include "../ui/automix_settings.h"
#include "../ui/dialog.h"
#include "../ui/filter.h"
#include "../ui/sheet.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct panel new_panel(float x, float y)
{
	s = (struct seen){ .click = { x, y } };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family, family, family },
		.host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

#define T(s) s, sizeof(s) - 1

static const struct rect SCREEN = { 0, 0, 1000, 700 };

static void places(void)
{
	const struct dialog d = { T("Property"), { 30, 30, 30, 255 }, 16, true, true };
	const struct dialog plain = { NULL, 0, { 30, 30, 30, 255 }, 0, false, false };
	const struct point in = dialog_inside(&d, (struct point){ 100, 50 });
	const struct rect r = dialog_around(&d, (struct point){ 100, 50 }, (struct point){ 300, 200 });
	const struct point room = dialog_room(&d, SCREEN);
	const struct rect most = dialog_around(&d, (struct point){ 0, 0 }, room);
	const struct point small = dialog_room(&d, (struct rect){ 0, 0, 20, 20 });
	const struct rect flat = dialog_around(&plain, (struct point){ 5, 5 }, (struct point){ 40, 30 });

	CHECK(in.x == 117 && in.y == 118);
	CHECK(r.x0 == 100 && r.y0 == 50 && r.x1 == 434 && r.y1 == 335);
	CHECK(most.x1 == 1000 && most.y1 == 700);
	CHECK(small.x == 0 && small.y == 0);
	CHECK(flat.x1 == 47 && flat.y1 == 37);

	const struct point middle = dialog_middle(SCREEN, (struct point){ 301, 200 });
	const struct point large = dialog_middle(SCREEN, (struct point){ 1200, 900 });

	CHECK(middle.x == 350 && middle.y == 250);
	CHECK(large.x == 0 && large.y == 0);
}

static void pulling(void)
{
	const struct rect r = { 100, 100, 400, 300 };
	const struct point least = { 150, 90 };
	uint32_t sides, all = 0;

	for (uint32_t n = 0; n < DIALOG_GRIPS; n++) {
		const struct rect g = dialog_grip(r, n, &sides);

		CHECK(g.x1 > g.x0 && g.y1 > g.y0 && sides);
		CHECK(!(sides & DIALOG_LEFT) || (g.x0 < 100 && g.x1 > 100 && g.x1 < 400));
		CHECK(!(sides & DIALOG_RIGHT) || (g.x0 > 100 && g.x0 < 400 && g.x1 > 400));
		CHECK(!(sides & DIALOG_TOP) || (g.y0 < 100 && g.y1 > 100 && g.y1 < 300));
		CHECK(!(sides & DIALOG_BOTTOM) || (g.y0 > 100 && g.y0 < 300 && g.y1 > 300));
		all |= sides;
	}
	CHECK(all == 15);
	(void)dialog_grip(r, DIALOG_GRIPS, &sides);
	CHECK(sides == 0);

	struct rect to = dialog_pulled(r, DIALOG_RIGHT | DIALOG_BOTTOM, (struct point){ 500.4f, 350 }, least, SCREEN);

	CHECK(to.x0 == 100 && to.y0 == 100 && to.x1 == 500 && to.y1 == 350);
	to = dialog_pulled(r, DIALOG_LEFT | DIALOG_TOP, (struct point){ 390, 290 }, least, SCREEN);
	CHECK(to.x0 == 250 && to.y0 == 210 && to.x1 == 400 && to.y1 == 300);
	to = dialog_pulled(r, DIALOG_LEFT | DIALOG_BOTTOM, (struct point){ -50, 900 }, least, SCREEN);
	CHECK(to.x0 == 0 && to.y0 == 100 && to.x1 == 400 && to.y1 == 700);
	to = dialog_pulled(r, DIALOG_RIGHT, (struct point){ 20, 20 }, least, SCREEN);
	CHECK(to.x1 == 250 && to.y0 == 100 && to.y1 == 300);
}

static void window(void)
{
	struct dialog d = { T("Property"), { 30, 30, 30, 255 }, 16, true, true };
	const struct rect r = { 100, 50, 434, 335 };
	struct mesh back = { 0 };
	const struct paint paint = { &back, 1.5f };

	dialog_back_show(&paint, r, &d, false);
	CHECK(!back.failed && back.index_count > 0);
	for (size_t i = 0; i < back.vertex_count; i++)
		CHECK(back.vertices[i].x > 99 && back.vertices[i].x < 453 && back.vertices[i].y > 49 && back.vertices[i].y < 364);
	mesh_free(&back);

	// The cross is in the middle of the bar's height, as far from its right end.
	for (int n = 0; n < 3; n++) {
		struct panel p = new_panel(n == 0 ? 408 : 200, 76);

		d.closes = n != 2;
		CHECK(dialog_show(&p, r, &d, 0, 0) == (n == 0));
		CHECK(!strcmp(s.written, "Property|"));
		CHECK(s.controls == (n != 2));
		check_panel(&p, r, PANEL_LETTERS);
	}

	// A title that is too long has less room, and one without a bar has none.
	struct panel p = new_panel(0, 0);
	const struct rect narrow = { 100, 50, 190, 200 };
	const struct dialog longer = { T("A title that is a good deal longer than that"), d.ground, 16, true, false };

	CHECK(dialog_least(&p, &longer) > 200 && dialog_least(&p, &d) > 40);
	CHECK(!dialog_show(&p, narrow, &longer, 0, 0));
	CHECK(s.ends > 0 && s.ends < 190 - 22);
	check_panel(&p, narrow, PANEL_LETTERS);
	p = new_panel(0, 0);
	d.title = NULL;
	CHECK(dialog_least(&p, &d) == 0);
	for (uint32_t sides = 0; sides < 16; sides++) {
		CHECK(!dialog_show(&p, r, &d, sides, sides ? 1 : 0) && s.controls == 0);
		check_panel(&p, r, PANEL_COLORS);
		p = new_panel(0, 0);
	}
}

static void automix(void)
{
	const struct rect r = { 20, 30, 20 + AUTOMIX_SETTINGS_WIDTH, 30 + AUTOMIX_SETTINGS_HEIGHT };

	for (enum automix_setting n = 0; n <= AUTOMIX_SETTINGS; n++) {
		const struct rect a = automix_setting_place(r, n);
		struct panel p = n < AUTOMIX_SETTINGS ? new_panel((a.x0 + a.x1) / 2, (a.y0 + a.y1) / 2) : new_panel(0, 0);
		const bool on[AUTOMIX_CROSSFADE] = { n == 0, true, false };

		CHECK(a.x0 > r.x0 && a.y0 > r.y0 && a.x1 < r.x1 && a.y1 < r.y1);
		CHECK(automix_settings_show(&p, r, on) == (n == AUTOMIX_CROSSFADE ? AUTOMIX_SETTINGS : n));
		CHECK(s.controls == 4 && strstr(s.written, "Automix settings|Repeat playback|Random playback|"));
		check_panel(&p, r, PANEL_LETTERS);
	}
}

static void filter(void)
{
	const struct rect stars = { 10, 10, 10 + FILTER_STARS_WIDTH, 26 }, colors = { 10, 10, 10 + FILTER_COLORS_WIDTH, 24 };
	struct filter_colors f = { .names = { { T("Pink") } } };

	for (uint32_t i = 0; i <= FILTER_STARS; i++) {
		struct panel p = new_panel(i ? 17 + 13 * (float)(i - 1) : 0, 18);

		CHECK(filter_stars_show(&p, stars, i) == i);
		check_panel(&p, stars, PANEL_COLORS);
	}
	for (uint32_t i = 0; i < FILTER_COLORS; i++)
		f.colors[i] = (struct color){ (uint8_t)(20 * i), 200, 90, 255 };
	for (uint32_t i = 0; i <= FILTER_COLORS; i++) {
		struct panel p = new_panel(i ? 17 + 19 * (float)(i - 1) : 0, 18);

		CHECK(filter_colors_show(&p, colors, &f) == i);
		CHECK(!strcmp(s.tip, "Pink"));
		check_panel(&p, colors, PANEL_COLORS);
		f.chosen[i % FILTER_COLORS] = true;
	}
}

int main(int argc, char **argv)
{
	uint8_t *font = argc > 1 ? read_file(argv[1]) : NULL;

	if (!font) {
		printf("usage: test_dialog FONT\n");
		return 1;
	}
	text = text_new();
	family = text_add_family(text, &(struct text_face){ .data = font, .scale = 1 }, 1);
	places();
	pulling();
	window();
	automix();
	filter();
	text_free(text);
	free(font);
	printf("%s\n", failures ? "FAILED" : "dialog: all ok");
	return failures > 0;
}
