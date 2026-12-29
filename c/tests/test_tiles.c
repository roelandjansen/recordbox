// The columns of tiles beside the browser: which ones there are, what a click gives, and the tips.

#include <string.h>

#include "../ui/tiles.h"
#include "fake_panel.h"

#define ALL ((1u << SOURCES) - 1)

static const struct rect column = { 0, 300, 37, 900 };

static uint32_t show_sources(const struct sources *s, float x, float y, struct seen *seen)
{
	struct panel p = { .scale = 1.5f, .host = { seen, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t clicked;

	*seen = (struct seen){ .click = { x, y } };
	clicked = sources_show(&p, column, s);
	// (All in colours, but for the picture of iTunes.)
	CHECK(!p.mesh.failed && p.mesh.index_count > 0 && p.part_count == (s->itunes ? 3 : 1));
	mesh_free(&p.mesh);
	return clicked;
}

static uint32_t show_sides(const struct sides *s, struct rect r, float y, struct seen *seen)
{
	struct panel p = { .scale = 1, .host = { seen, react, tip, ease, mouse_in, wrote, glide, slide } };
	uint32_t clicked;

	*seen = (struct seen){ .click = { r.x0 + 12, y } };
	clicked = sides_show(&p, r, s);
	CHECK(!p.mesh.failed && p.mesh.index_count > 0);
	mesh_free(&p.mesh);
	return clicked;
}

static void test_sources(void)
{
	struct sources s = { .shown = ALL, .lit = 1, .tips = true };
	struct seen seen;

	for (uint32_t n = 0; n < SOURCES; n++) {
		CHECK(show_sources(&s, 16, 334 + 20 * (float)n, &seen) == n + 1);
		CHECK(seen.controls == SOURCES + 1);
	}
	CHECK(strcmp(seen.tip, "Sync rekordbox Library Now") == 0);
	CHECK(show_sources(&s, 20, 880, &seen) == SOURCES_SYNC);
	CHECK(show_sources(&s, 16, 700, &seen) == 0);
	s.syncing = true;
	CHECK(show_sources(&s, 20, 880, &seen) == 0);

	// Without some, the others move up. More bits than there are sources do no harm.
	s = (struct sources){ .shown = 1u << ICON_ITUNES | 1u << ICON_RECORDINGS | 1u << 20, .lit = UINT32_MAX, .itunes = 2 };
	CHECK(show_sources(&s, 16, 354, &seen) == ICON_RECORDINGS + 1);
	CHECK(seen.controls == 3 && seen.tip[0] == '\0');

	s = (struct sources){ .shown = ALL, .sub_browser = true, .tips = true };
	CHECK(show_sources(&s, 14, 312, &seen) == ICON_COLLECTION + 1);
	CHECK(show_sources(&s, 20, 880, &seen) == 0);
	CHECK(seen.controls == SOURCES && strcmp(seen.tip, "Recordings") == 0);
}

static void test_sides(void)
{
	struct sides s = { .shown = SIDE_RELATED, .automix = true, .tips = true };
	struct seen seen;

	for (uint32_t n = SIDE_MY_TAG; n <= SIDE_AUTOMIX; n++)
		CHECK(show_sides(&s, column, 300 + 186 + 34 * (float)(n - 1), &seen) == n);
	CHECK(seen.controls == 6 && strcmp(seen.tip, "Display Automix window.") == 0);
	s.automix = false;
	CHECK(show_sides(&s, column, 300 + 186 + 34 * 5, &seen) == SIDE_NONE);
	CHECK(seen.controls == 5 && strcmp(seen.tip, "Display sub-browser window.") == 0);
	// A low window.
	CHECK(show_sides(&s, (struct rect){ 0, 0, 25, 100 }, 50, &seen) == SIDE_MY_TAG);
}

static void test_icons(void)
{
	struct mesh mesh = { 0 };
	const struct paint p = { &mesh, 2 };
	const struct color color = color_rgb(0xffffff);

	for (uint32_t i = 0; i < ICON_COUNT; i++) {
		const size_t before = mesh.vertex_count;

		icon_draw(&p, (struct rect){ 10, 10, 28, 28 }, (enum icon)i, color, COLOR_NONE);
		CHECK(mesh.vertex_count > before);
	}
	for (size_t i = 0; i < mesh.vertex_count; i++)
		CHECK(mesh.vertices[i].x > 9 && mesh.vertices[i].x < 29 && mesh.vertices[i].y > 9 && mesh.vertices[i].y < 29);
	mesh_free(&mesh);
	icon_draw(&p, (struct rect){ 10, 10, 28, 28 }, ICON_COUNT, color, COLOR_NONE);
	paint_ellipse(&p, (struct point){ 5, 5 }, (struct point){ 0, 3 }, color);
	CHECK(mesh.vertex_count == 0);
}

int main(void)
{
	test_sources();
	test_sides();
	test_icons();
	printf("%s\n", failures ? "FAILED" : "tiles: all ok");
	return failures ? 1 : 0;
}
