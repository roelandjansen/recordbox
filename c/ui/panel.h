#pragma once

#include "label.h"
#include "menu.h"
#include "react.h"
#include "text.h"
#include "theme.h"

//
// What a part of the window is drawn with, when all of it is in C: shapes, texts and pictures, one over the other in the
// order in which they are made, and controls. A panel is a function that gets one of these and a plain struct with what
// it shows, and returns what the user did.
//

// 0: no picture, only colours. Numbers from 2 on are pictures that the program has.
#define PANEL_COLORS 0u
#define PANEL_LETTERS 1u

#define PANEL_PARTS 192

enum panel_font {
	PANEL_FONT,			// of the browser
	PANEL_FONT_BOLD,
	PANEL_FONT_DIALOG,		// of the dialogs and of Preferences
	PANEL_FONT_DIALOG_BOLD,
	PANEL_FONT_COUNT
};

// The triangles from here to the next part show this picture, and if `cut` nothing outside of `inside`.
struct panel_part {
	uint32_t picture;
	uint32_t start;			// in the indices of the mesh
	bool cut;
	struct rect inside;
};

// What the user does with a control.
struct panel_use {
	bool hovered;
	bool held;			// a button was pressed on it, and still is
	bool pressed;			// just now; also when it was let go in the same moment, and with the keyboard
	bool clicked;			// with the left button or the keyboard
	bool menu;			// clicked with the right button
	bool double_clicked;
	bool dragged;
	bool let_go;			// it was dragged until now
	bool fine;			// Shift is held: what is turned or pushed goes a tenth as far
	bool with_key;			// Shift, Ctrl or Alt is held
	bool has_at;			// something was done with it, at this place
	struct point at;
	struct point moved;		// while it is dragged: since the last picture
	float hover;			// from 0 to 1, as it lights up under the mouse or while it is dragged, and
	float press;			// as it is pressed, and
	float active;			// as it is pressed, clicked, or has the keyboard
};

// What goes on and off softly, besides what is in struct panel_use.
enum panel_ease {
	PANEL_EASE_HOVER,		// as something lights up under the mouse, for a control that can be dragged
	PANEL_EASE_NEAR,		// the same, for what shows while the mouse is near
	PANEL_EASE_STATE,		// a button that stays on
	PANEL_EASE_SELECT,		// a row that is chosen
};

// What the program does for its panels. `id` is the number that the panel gave the control; `data` is the panel's.
struct panel_host {
	void *data;
	struct panel_use (*react)(void *data, uint32_t id, struct rect area, uint32_t senses);
	void (*tip)(void *data, uint32_t id, const char *s, size_t length);
	float (*ease)(void *data, uint32_t id, enum panel_ease how, bool on);
	bool (*mouse_in)(void *data, struct rect area);
	void (*wrote)(void *data, struct rect area, struct color color, const char *s, size_t length);	// can be NULL
	float (*glide)(void *data, uint32_t id, float value, float far);
	bool (*slide)(void *data, uint32_t id, struct rect area, float from, float to, bool across, float *value);
};

struct panel {
	//
	// Set by the program
	//
	struct text *text;
	float scale;			// pixels per point
	bool light;			// the appearance
	int families[PANEL_FONT_COUNT];	// as text_add_family gave them
	struct panel_host host;
	struct point wheel;		// how far the mouse wheel has turned since the last picture, in points

	//
	// What was drawn. Zero at first; mesh_free is for the program.
	//
	struct mesh mesh;
	struct panel_part parts[PANEL_PARTS];
	uint32_t part_count;

	//
	// See panel_cut
	//
	bool cut;
	struct rect inside;
};

struct panel_text {
	enum panel_font font;
	float size;
	struct color color;
};

//
// Drawing
//

struct color panel_color(const struct panel *p, enum theme_color color);

// From here on only what is inside of r shows, and only that of a control can be used. NULL: all of it again.
void panel_cut(struct panel *p, const struct rect *r);

// For what paint.h and marks.h draw.
struct paint panel_paint(struct panel *p);

void panel_rect(struct panel *p, struct rect r, struct color fill);

// A title or an item of a menu. `hover` and `active` as in struct panel_use.
void panel_menu_item(struct panel *p, const struct menu_item *item, struct rect r, float hover, float active);

// Inside of r.
void panel_outline(struct panel *p, struct rect r, float width, struct color color);

// All of the picture; white leaves its colours as they are. PANEL_COLORS: nothing.
void panel_picture(struct panel *p, uint32_t picture, struct rect r, struct color tint);

// The same for a photo, whose edges are hard.
void panel_photo(struct panel *p, uint32_t picture, struct rect r, struct color tint);

// Only the part of it that is in r, if all of it is at `whole`.
void panel_photo_part(struct panel *p, uint32_t picture, struct rect r, struct rect whole, struct color tint);

// `align`: which place of the text is at `at`: 0 is its left or top, 0.5 its middle, 1 its right or bottom. Returns where it is.
struct rect panel_write(struct panel *p, const struct panel_text *t, struct point at, struct point align, const char *s, size_t length);

// With more room between the letters.
struct rect panel_write_spaced(struct panel *p, const struct panel_text *t, float spacing, struct point at, struct point align, const char *s, size_t length);

float panel_width(struct panel *p, const struct panel_text *t, const char *s, size_t length);

// How much room it takes.
struct point panel_size(struct panel *p, const struct panel_text *t, const char *s, size_t length);

// In one line from the left of r to its right, and in the middle of its height; "…" is in place of what does not fit.
// Returns whether something does not.
bool panel_write_in(struct panel *p, const struct panel_text *t, struct rect r, const char *s, size_t length);

// The same, but broken into lines as long as all of them have room in r.
bool panel_write_lines(struct panel *p, const struct panel_text *t, struct rect r, const char *s, size_t length);

//
// Controls
//

struct panel_use panel_react(struct panel *p, uint32_t id, struct rect area, uint32_t senses);

// Shows while the mouse rests on it. After panel_react for the same control.
void panel_tip(struct panel *p, uint32_t id, const char *s, size_t length);

// From 0 to 1: how much of `on` shows now. Each control has one of each kind.
float panel_ease(struct panel *p, uint32_t id, enum panel_ease how, bool on);

// Whether the mouse is there, also if a control is in between.
bool panel_mouse_in(struct panel *p, struct rect r);

// Where the value of a control shows now: it goes softly to one that is at least so far off, and at once to a nearer one.
float panel_glide(struct panel *p, uint32_t id, float value, float far);

// For a fader, after panel_react with this area. Its value is 0 at the place `from` and 1 at `to`, from left to right if
// `across`, otherwise from top to bottom. Returns whether the mouse has moved it.
bool panel_slide(struct panel *p, uint32_t id, struct rect area, float from, float to, bool across, float *value);

//
// Texts as Preferences has them, see label.h
//

struct point panel_label_size(struct panel *p, bool bold, float height, const char *s, size_t length);

// Returns where it is.
struct rect panel_label(struct panel *p, bool bold, float height, struct color color, struct rect box, enum label_place place, const char *s, size_t length);
