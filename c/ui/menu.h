#pragma once

#include <stdint.h>

#include "paint.h"
#include "text.h"

//
// Menus: which one is open and where, with the menus that open beside its items, and how the items look. The rules are
// those of egui 0.31, see app/THIRD-PARTY-NOTICES.md.
//
// One struct menu is for a whole menu bar, as only one of its menus can be open, and one is for all menus that the right
// button opens. An open menu is a list of panels: the menu itself, then the one that an item of it opened, and so on.
//

#define MENU_PANELS 16

struct menu_panel {
	uint64_t id;			// what opened it: a title, what was clicked, or an item
	struct rect area;		// its left top is where it was asked to be; the rest is known once it was drawn
};

// Set to zero, it is closed.
struct menu {
	struct menu_panel panels[MENU_PANELS];
	uint32_t count;
	bool chosen;			// something was chosen, so it closes
};

// The mouse, and Escape, in this picture.
struct menu_mouse {
	struct point at;
	bool has_at;
	bool over;			// it is over this window
	bool pressed;			// a button went down
	bool left_down;
	bool moving;
	struct point direction;		// of length 1, or 0
	bool escape;
	struct rect screen;
};

//
// Called for each thing that opens a menu, before menu_panel
//

// A title in a menu bar. A click opens or closes its menu; once one is open, hovering opens the others. `margin` is
// what the menu has around its items, `gap` the room under the title.
void menu_title(struct menu *m, uint64_t id, struct rect title, bool clicked, bool hovered, float margin, float gap,
	const struct menu_mouse *mouse);

// Something with a menu under the right button.
void menu_right(struct menu *m, uint64_t id, bool hovered, bool right_clicked, const struct menu_mouse *mouse);

// An item of panel `level` (0: the menu itself) that opens a menu beside it. `inside`: the mouse is over that panel. True:
// draw again soon, as the mouse is on its way to the open menu, which then stays.
bool menu_item_opens(struct menu *m, uint32_t level, uint64_t id, struct rect item, bool hovered, bool inside, float margin, float gap,
	const struct menu_mouse *mouse);

//
// Drawing it
//

// The panel at `level`, if this is what opened it; else NULL.
const struct menu_panel *menu_panel(const struct menu *m, uint32_t level, uint64_t id);

// Where it came to be, as it is moved to stay on the screen.
void menu_drawn(struct menu *m, uint32_t level, struct rect area);

// After the menu at level 0 was drawn.
void menu_end(struct menu *m, const struct menu_mouse *mouse);

//
// Items
//

struct menu_item {
	const char *label;
	size_t label_length;
	const char *key;		// shown at the right, such as "Ctrl+Z"
	size_t key_length;
	int family;			// of fonts
	float size;			// of the letters
	struct color color;		// of the label; COLOR_NONE: as other texts
	struct point pad;		// around the texts
	float gap;			// between them
	float min_height;
	bool arrow;			// it opens a menu
	bool open;			// and that is open
	bool selected;
};

// `room` is how wide it may be: a longer label is broken into lines. 0: any width.
struct point menu_item_size(struct text *t, float scale, const struct menu_item *item, float room);

// What is behind the texts. `hovered` and `pressed` go from 0 to 1.
void menu_item_face(const struct paint *p, const struct menu_item *item, struct rect r, float hovered, float pressed, bool light);

// The texts, which show the picture of the letters, so not with other things in one mesh. `room` as before. Returns where
// the label is.
struct rect menu_item_text(struct text *t, const struct paint *p, const struct menu_item *item, struct rect r, float room, bool light);
