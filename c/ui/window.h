#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// The windows of the app, with SDL 3: opening them, mouse and keyboard, the clipboard, and drawing.
// All is for the main thread, but for win_wake. Sizes and places are in pixels of the screen.
//

struct win;

enum win_event_kind {
	WIN_MOVE,			// the mouse, at x, y
	WIN_LEAVE,			// the mouse has left the window
	WIN_BUTTON,			// button, pressed, x, y
	WIN_WHEEL,			// x, y: lines, up and left are positive
	WIN_KEY,			// text: what the key gives, physical: where it is, pressed
	WIN_TEXT,			// text was typed
	WIN_COMPOSE,			// text that an input method is still working on; may be empty
	WIN_FOCUS,			// pressed: the window has the keyboard
	WIN_DROP_OVER,			// something is dragged over the window
	WIN_DROP_FILE,			// text: the path of a file that was dropped
	WIN_DROP_END,
	WIN_CLOSE,			// the user wants to close it
	WIN_CHANGED,			// size, place or state, or it must be drawn again
};

enum win_modifier {
	WIN_CTRL = 1,
	WIN_SHIFT = 2,
	WIN_ALT = 4,
};

struct win_event {
	uint32_t kind;
	uint32_t button;		// 0 left, 1 right, 2 middle, 3 and 4 the extra ones
	uint32_t modifiers;
	bool pressed;
	float x;
	float y;
	struct win *window;

	//
	// These last until the next event is asked for. Empty, never NULL.
	//
	const char *text;
	const char *physical;
};

struct win_options {
	const char *name;		// for its saved place, letters only
	const char *title;
	float w;			// in points, as the smallest and largest size
	float h;
	float min_w;
	float min_h;
	float max_w;			// 0: no limit
	float max_h;
	bool main;			// waits for the screen when it is drawn
	bool plain;			// no title bar, does not take the keyboard, and at no saved place
};

struct win_info {
	int32_t x;
	int32_t y;
	int32_t w;
	int32_t h;
	int32_t screen_w;
	int32_t screen_h;
	int32_t max_texture;
	float scale;			// pixels per point
	bool focused;
	bool minimized;
	bool maximized;
	bool fullscreen;
};

struct win_rect {
	int32_t x;
	int32_t y;
	int32_t w;
	int32_t h;
};

// As egui's.
struct win_vertex {
	float x;			// in points
	float y;
	float u;			// 0 to 1
	float v;
	uint8_t color[4];		// red, green, blue, alpha; the colours are multiplied by the alpha
};

enum win_cursor {
	WIN_CURSOR_ARROW,
	WIN_CURSOR_NONE,
	WIN_CURSOR_HAND,
	WIN_CURSOR_TEXT,
	WIN_CURSOR_CROSS,
	WIN_CURSOR_MOVE,
	WIN_CURSOR_WAIT,
	WIN_CURSOR_PROGRESS,
	WIN_CURSOR_FORBIDDEN,
	WIN_CURSOR_WIDTH,
	WIN_CURSOR_HEIGHT,
	WIN_CURSOR_NESW,
	WIN_CURSOR_NWSE,
	WIN_CURSOR_COUNT,
};

//
// Start and end
//

// `places` is the file with the places of the windows; NULL: they are not kept.
bool win_start(const char *places);
void win_stop(void);

// What went wrong last.
const char *win_error(void);

//
// Windows
//

// NULL if it cannot be opened.
struct win *win_open(const struct win_options *options);
void win_close(struct win *w);
void win_get_info(struct win *w, struct win_info *info);
void win_set_title(struct win *w, const char *title);
void win_set_icon(struct win *w, const uint8_t *rgba, int32_t width, int32_t height);

// In points.
void win_set_size(struct win *w, float width, float height);
void win_set_min_size(struct win *w, float width, float height);
void win_set_max_size(struct win *w, float width, float height);

void win_set_fullscreen(struct win *w, bool on);
void win_set_maximized(struct win *w, bool on);
void win_set_minimized(struct win *w, bool on);
void win_raise(struct win *w);

// While this is on, the size that it had before is kept for the next start, not the present one.
void win_hold_size(struct win *w, bool on);

//
// Input
//

// Waits for at most `ms` milliseconds, or without end below 0. False when nothing came.
bool win_next_event(struct win_event *event, int32_t ms);

// Ends the wait of win_next_event. For any thread, also when there are no windows.
void win_wake(void);

void win_set_cursor(enum win_cursor cursor);

// Text is being typed at this place in the window; NULL: not any more. Input methods need it.
void win_set_typing(struct win *w, const struct win_rect *at);

bool win_copy_text(const char *text);

// To be freed with win_free_text.
char *win_paste_text(void);
void win_free_text(char *text);

//
// Pictures. They belong to all windows. The colours are multiplied by the alpha.
//

bool win_picture_new(uint64_t id, int32_t width, int32_t height, const uint8_t *rgba, bool smooth);
bool win_picture_change(uint64_t id, const struct win_rect *part, const uint8_t *rgba);
void win_picture_free(uint64_t id);

//
// Drawing: begin, meshes from back to front, end.
//

// Black. False when nothing can be drawn now.
bool win_draw_begin(struct win *w);

// `scale`: pixels per point of the vertices.
bool win_draw_mesh(struct win *w, const struct win_rect *clip, uint64_t picture, const struct win_vertex *vertices, size_t vertex_count,
	const uint32_t *indices, size_t index_count, float scale);

// What was drawn, as red, green, blue, alpha. `rgba` has room for width times height pixels.
bool win_draw_read(struct win *w, uint8_t *rgba, int32_t width, int32_t height);

// Shows it.
void win_draw_end(struct win *w);
