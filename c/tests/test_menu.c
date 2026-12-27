// Which menu is open and where. The app's tests play thousands of random events to egui's menus and to these.

#include <stdio.h>

#include "../ui/menu.h"
#include "../ui/theme.h"

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

enum { FILE_MENU = 1, VIEW_MENU, ITEM_A, ITEM_B, ROW, OTHER_ROW };

static const struct rect file_title = { 0, 0, 40, 20 };
static const struct rect view_title = { 40, 0, 80, 20 };
static const struct rect item_a = { 0, 30, 90, 50 };
static const struct rect item_b = { 0, 50, 90, 70 };

static struct menu_mouse at(float x, float y)
{
	return (struct menu_mouse){ .at = { x, y }, .has_at = true, .over = true, .screen = { 0, 0, 300, 200 } };
}

static void title(struct menu *m, uint64_t id, bool clicked, bool hovered, const struct menu_mouse *mouse)
{
	menu_title(m, id, id == FILE_MENU ? file_title : view_title, clicked, hovered, 7, 2, mouse);
}

static void test_bar(void)
{
	struct menu m = { 0 };
	struct menu_mouse mouse = at(50, 10);

	// Hovering opens nothing before a click.
	title(&m, VIEW_MENU, false, true, &mouse);
	CHECK(!menu_panel(&m, 0, VIEW_MENU));
	title(&m, VIEW_MENU, true, true, &mouse);
	CHECK(menu_panel(&m, 0, VIEW_MENU) && !menu_panel(&m, 0, FILE_MENU) && !menu_panel(&m, 1, VIEW_MENU));
	CHECK(m.panels[0].area.x0 == 33 && m.panels[0].area.y0 == 22);
	menu_drawn(&m, 0, (struct rect){ 33, 22, 133, 122 });
	menu_end(&m, &mouse);
	CHECK(m.count == 1);

	// Now it does.
	mouse = at(10, 10);
	title(&m, FILE_MENU, false, true, &mouse);
	title(&m, VIEW_MENU, false, false, &mouse);
	CHECK(menu_panel(&m, 0, FILE_MENU) && !menu_panel(&m, 0, VIEW_MENU));
	menu_drawn(&m, 0, (struct rect){ 0, 22, 100, 122 });

	// A press in it, and then one elsewhere.
	mouse = at(50, 60);
	mouse.pressed = mouse.left_down = true;
	title(&m, FILE_MENU, false, false, &mouse);
	CHECK(m.count == 1);
	mouse.at.x = 200;
	title(&m, FILE_MENU, false, false, &mouse);
	CHECK(m.count == 0);

	// A second click, Escape, and something chosen.
	title(&m, FILE_MENU, true, true, &mouse);
	title(&m, FILE_MENU, true, true, &mouse);
	CHECK(m.count == 0);
	title(&m, FILE_MENU, true, true, &mouse);
	mouse.escape = true;
	title(&m, FILE_MENU, false, true, &mouse);
	CHECK(m.count == 0);
	mouse.escape = false;
	title(&m, FILE_MENU, true, true, &mouse);
	m.chosen = true;
	menu_end(&m, &mouse);
	CHECK(m.count == 0 && !m.chosen);
}

static void test_beside(void)
{
	struct menu m = { 0 };
	struct menu_mouse mouse = at(10, 40);

	// No menu, so nothing beside it.
	CHECK(!menu_item_opens(&m, 0, ITEM_A, item_a, true, true, 7, 2, &mouse) && m.count == 0);

	title(&m, FILE_MENU, true, true, &mouse);
	menu_drawn(&m, 0, (struct rect){ 0, 22, 100, 122 });
	CHECK(!menu_item_opens(&m, 0, ITEM_A, item_a, true, true, 7, 2, &mouse));
	CHECK(menu_panel(&m, 1, ITEM_A) && m.panels[1].area.x0 == 102 && m.panels[1].area.y0 == 23);
	menu_drawn(&m, 1, (struct rect){ 102, 23, 200, 123 });

	// On its way there, over the next item.
	mouse = at(60, 55);
	mouse.moving = true;
	mouse.direction = (struct point){ 0.96f, 0.28f };
	CHECK(menu_item_opens(&m, 0, ITEM_A, item_a, false, true, 7, 2, &mouse));
	CHECK(menu_item_opens(&m, 0, ITEM_B, item_b, true, true, 7, 2, &mouse));
	CHECK(menu_panel(&m, 1, ITEM_A));

	// In it, also at its next level.
	mouse = at(150, 60);
	CHECK(!menu_item_opens(&m, 0, ITEM_A, item_a, false, false, 7, 2, &mouse) && menu_panel(&m, 1, ITEM_A));
	CHECK(!menu_item_opens(&m, 1, ITEM_B, item_b, true, true, 7, 2, &mouse) && menu_panel(&m, 2, ITEM_B) && m.panels[2].area.x0 == 202);

	// Another item of the first one closes both.
	mouse = at(60, 55);
	CHECK(!menu_item_opens(&m, 0, ITEM_B, item_b, true, true, 7, 2, &mouse));
	CHECK(menu_panel(&m, 1, ITEM_B) && m.count == 2);
	// And one that opens nothing.
	mouse = at(60, 100);
	CHECK(!menu_item_opens(&m, 0, ITEM_B, item_b, false, true, 7, 2, &mouse) && m.count == 1);

	// Never more than there is room for.
	for (uint32_t i = 0; i < 2 * MENU_PANELS; i++)
		menu_item_opens(&m, i, ITEM_B, item_b, true, true, 7, 2, &mouse);
	CHECK(m.count == MENU_PANELS);
}

static void test_right(void)
{
	struct menu m = { 0 };
	struct menu_mouse mouse = at(120, 80);

	menu_right(&m, ROW, true, true, &mouse);
	CHECK(menu_panel(&m, 0, ROW) && m.panels[0].area.x0 == 120 && m.panels[0].area.y0 == 80);
	menu_drawn(&m, 0, (struct rect){ 120, 80, 220, 180 });
	// Under the menu nothing happens.
	mouse = at(150, 100);
	mouse.pressed = true;
	menu_right(&m, OTHER_ROW, true, true, &mouse);
	CHECK(menu_panel(&m, 0, ROW));
	// On another row its own menu comes, whichever is asked first.
	mouse = at(20, 30);
	mouse.pressed = true;
	menu_right(&m, OTHER_ROW, true, true, &mouse);
	menu_right(&m, ROW, false, false, &mouse);
	CHECK(menu_panel(&m, 0, OTHER_ROW));
	menu_right(&m, OTHER_ROW, false, false, &(struct menu_mouse){ .pressed = true });
	CHECK(m.count == 1);
	mouse = at(250, 30);
	mouse.pressed = true;
	menu_right(&m, OTHER_ROW, false, false, &mouse);
	CHECK(m.count == 0);
}

// The color in the middle of an item's face.
static struct color face(bool open, bool selected, float hovered, float pressed)
{
	struct mesh mesh = { 0 };
	const struct paint p = { &mesh, 1 };
	const struct menu_item item = { .open = open, .selected = selected };
	struct color c = COLOR_NONE;

	menu_item_face(&p, &item, item_a, hovered, pressed, false);
	if (mesh.index_count > 0)
		c = mesh.vertices[mesh.indices[0]].color;
	mesh_free(&mesh);
	return c;
}

static void test_face(void)
{
	const struct color hover = theme_color(THEME_HOVER, false);
	const struct color blue = theme_color(THEME_BLUE, false);

	CHECK(color_same(face(false, false, 0, 0), COLOR_NONE));
	CHECK(color_same(face(false, false, 1, 0), hover) && color_same(face(true, false, 1, 0), hover));
	CHECK(color_same(face(true, false, 0, 0), theme_color(THEME_MENU_OPEN, false)));
	CHECK(color_same(face(false, false, 1, 1), blue) && color_same(face(false, true, 0, 0), blue) && color_same(face(false, true, 1, 0), blue));
}

int main(void)
{
	test_bar();
	test_beside();
	test_right();
	test_face();
	if (failures)
		return 1;
	printf("menu: ok\n");
	return 0;
}
