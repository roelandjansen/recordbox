// The pages, tabs, lists and drawings of Preferences. Its argument is a font.

#include "../ui/prefs_parts.h"
#include "../ui/prefs_side.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

#define T(s) { s, sizeof(s) - 1 }

static struct panel new_panel(float x, float y, bool light)
{
	s = (struct seen){ .click = { x, y } };
	return (struct panel){ .text = text, .scale = 1.25f, .light = light, .families = { family, family, family, family },
		.host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

static void side(void)
{
	const struct rect r = { 10, 20, 810, 820 };
	struct prefs_page pages[PREFS_CLOUD + 1];
	const struct prefs_tab tabs[] = { { T("Deck"), { 0 } }, { T("Mixer"), { 0 } }, { T("DVS"), T("Not on Linux") } };
	const struct prefs_side all = { pages, PREFS_CLOUD + 1, 2, tabs, 3, 1 };
	const struct rect search = prefs_search_place(r);

	CHECK(search.x0 > r.x0 && search.x1 < r.x0 + 160 && search.y1 > search.y0);
	for (uint32_t i = 0; i <= PREFS_CLOUD; i++)
		pages[i] = (struct prefs_page){ (enum prefs_sign)i, T("Page"), { 0 } };
	pages[4].why = (struct fx_text)T("No");

	for (uint32_t i = 0; i <= PREFS_CLOUD; i++) {
		struct panel p = new_panel(100, 20 + 56 + 33 * (float)i + 10, i % 2);

		// (The fake mouse does not know that a page cannot be opened, other than by its senses.)
		CHECK(prefs_side_show(&p, r, &all) == (i == 4 ? 0 : prefs_page_control(i)));
		CHECK(s.controls == PREFS_CLOUD + 1 + 3 && strstr(s.written, "Page|"));
		check_panel(&p, r, PANEL_LETTERS);
	}
	for (uint32_t i = 0; i < 3; i++) {
		struct panel p = new_panel(0, 0, false);
		float x = 10 + 164;

		for (uint32_t n = 0; n < i; n++)
			x += panel_label_size(&p, false, 14, tabs[n].name.text, tabs[n].name.length).x + 8;
		p = new_panel(x + 6, 30, false);
		CHECK(prefs_side_show(&p, r, &all) == (i == 2 ? 0 : prefs_tab_control(2, i)));
		check_panel(&p, r, PANEL_LETTERS);
	}

	// Tabs without room are left out.
	struct panel p = new_panel(0, 0, false);
	const struct rect narrow = { 0, 0, 200, 500 };

	CHECK(prefs_side_show(&p, narrow, &all) == 0 && strstr(s.written, "Deck|") && !strstr(s.written, "Mixer|"));
	check_panel(&p, narrow, PANEL_LETTERS);
}

static void order(void)
{
	const struct rect r = { 5, 5, 5 + PREFS_ORDER_WIDTH, 5 + PREFS_ORDER_HEIGHT };
	const struct point at[] = { { 0, 0 }, { 314, 231 }, { 314, 261 }, { 462, 456 }, { 488, 456 } };

	for (int can = 0; can < 2; can++) {
		const struct prefs_order o = { { "Inactive Categories", "Active Categories" }, can, can, can, can };

		for (int i = 0; i < 5; i++) {
			struct panel p = new_panel(i ? 5 + at[i].x : -9, 5 + at[i].y, i % 2);

			CHECK(prefs_order_show(&p, r, &o) == (can ? (enum prefs_order_done)i : PREFS_ORDER_NOTHING));
			CHECK(!strncmp(s.written, "Inactive Categories|Active Categories|", 38));
			check_panel(&p, r, PANEL_LETTERS);
		}
	}
	for (uint32_t list = 0; list < 2; list++) {
		const struct rect a = prefs_order_list(r, list);

		CHECK(a.x0 > r.x0 && a.x1 < r.x1 && a.y0 > r.y0 && a.y1 < r.y1);
	}
	CHECK(prefs_order_list(r, 0).x1 < prefs_order_list(r, 1).x0);
}

static void rows(void)
{
	const struct prefs_name names[] = { { "GENRE", 5, false, false }, { "ARTIST", 6, true, false },
		{ "A NAME THAT IS A GOOD DEAL LONGER THAN THE LIST IS WIDE, SO THAT IT ENDS SOONER", 79, false, true } };
	const struct prefs_key keys[] = { { 900, "Player", 6, NULL, 0, NULL, 0, true, true, false }, { 1, "Play", 4, "Space", 5, "Tip", 3, false, true, false },
		{ 2, "Cue", 3, "Press a key", 11, "Tip", 3, false, false, true }, { 901, "Browse", 6, NULL, 0, NULL, 0, false, true, false } };
	const struct rect r = { 5, 5, 205, 65 }, k = { 5, 5, 500, 5 + 4 * PREFS_KEY_HEIGHT };

	for (uint32_t i = 0; i < 4; i++) {
		struct panel p = new_panel(i ? 50 : -9, 5 + 20 * (float)i - 10, i % 2);

		CHECK(prefs_names_show(&p, r, names, 3) == i);
		CHECK(!strncmp(s.written, "GENRE|ARTIST|A NAME", 19) && s.ends < 201);
		check_panel(&p, r, PANEL_LETTERS);
	}
	for (int fixed = 0; fixed < 2; fixed++) {
		for (uint32_t i = 0; i < 5; i++) {
			struct panel p = new_panel(i ? 400 : -9, 5 + 24 * (float)i - 10, i % 2);
			const bool head = i == 1 || i == 4;

			CHECK(prefs_keys_show(&p, k, keys, 4, fixed) == (!i || (fixed && !head) ? 0 : i));
			CHECK(!strcmp(s.written, "Player|Play|Space|Cue|Press a key|Browse|") && !strcmp(s.tip, "Tip"));
			check_panel(&p, k, PANEL_LETTERS);
		}
	}
}

static void inside(struct mesh *m, struct rect r)
{
	CHECK(!m->failed && m->index_count > 0);
	for (size_t i = 0; i < m->vertex_count; i++)
		CHECK(m->vertices[i].x > r.x0 - 1.5f && m->vertices[i].x < r.x1 + 1.5f && m->vertices[i].y > r.y0 - 1.5f && m->vertices[i].y < r.y1 + 1.5f);
	mesh_free(m);
}

static void drawings(void)
{
	const struct color c = { 255, 255, 255, 255 };
	const struct point at = { 30, 40 };
	struct mesh m = { 0 };
	const struct paint paint = { &m, 1.5f };

	for (int i = -1; i <= 5; i++) {
		prefs_knob(&paint, at, 0.25f * (float)i, i % 2, i > 2);
		inside(&m, (struct rect){ 30, 40, 90, 90 });
	}
	for (uint32_t kind = 0; kind < 3; kind++) {
		prefs_curve(&paint, at, kind, c);
		inside(&m, (struct rect){ 30, 25, 54, 40 });
	}
	for (int sharp = 0; sharp < 2; sharp++) {
		prefs_crossfade(&paint, at, sharp, c);
		inside(&m, (struct rect){ 30, 40, 50, 51 });
	}
	prefs_signal(&paint, at, false);
	inside(&m, (struct rect){ 30, 40, 324, 262 });
	prefs_turntable(&paint, at, true);
	inside(&m, (struct rect){ 30, 40, 180, 173 });
	prefs_channel(&paint, at, false);
	inside(&m, (struct rect){ 20, 30, 40, 50 });
	prefs_jog(&paint, at, false);
	inside(&m, (struct rect){ 30, 40, 130, 140 });
	prefs_color(&paint, (struct rect){ 30, 40, 110, 62 }, c, true);
	inside(&m, (struct rect){ 30, 40, 110, 62 });
}

int main(int argc, char **argv)
{
	uint8_t *font = argc > 1 ? read_file(argv[1]) : NULL;

	if (!font) {
		printf("usage: test_prefs FONT\n");
		return 1;
	}
	text = text_new();
	family = text_add_family(text, &(struct text_face){ .data = font, .scale = 1 }, 1);
	side();
	order();
	rows();
	drawings();
	text_free(text);
	free(font);
	printf("%s\n", failures ? "FAILED" : "prefs: all ok");
	return failures > 0;
}
