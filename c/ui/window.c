#define _DEFAULT_SOURCE

#include "window_parts.h"

#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

// A place counts once the window has been there for this long. A window that is made as large as the
// screen gets its new size a moment before it is known to be maximized.
#define SETTLED_MS 500

struct win *win_all[WINDOWS_MAX];
uint32_t win_wake_event;

static struct places places;
static char *places_path;
static SDL_Cursor *cursors[WIN_CURSOR_COUNT];

//
// Start and end
//

// An X server that can be reached: DISPLAY is set and, for one on this computer (":0"), its socket is there.
static bool x11_there(void)
{
	const char *display = getenv("DISPLAY");
	char socket[64];

	if (!display || !*display)
		return false;
	if (display[0] != ':')
		return true;
	snprintf(socket, sizeof(socket), "/tmp/.X11-unix/X%d", atoi(display + 1));
	return access(socket, F_OK) == 0;
}

// X11 whenever it is there, on a Wayland desktop its XWayland, as wfba2 does: only X11 lets a program place its
// windows. Desktops often set the driver to wayland for all programs, so that does not count as a wish of the user;
// PREPDECK_WAYLAND does.
static bool want_x11(void)
{
	const char *set = getenv("SDL_VIDEO_DRIVER");
	const char *wayland = getenv("PREPDECK_WAYLAND");

	if (!set || !*set)
		set = getenv("SDL_VIDEODRIVER");
	if (set && *set && SDL_strcasecmp(set, "wayland") != 0)
		return false;
	return !(wayland && strcmp(wayland, "1") == 0) && x11_there();
}

bool win_start(const char *path)
{
	bool ok;

	SDL_SetAppMetadata("recordbox", NULL, "recordbox");
	// Ctrl-C ends the app at once, as before.
	SDL_SetHint(SDL_HINT_NO_SIGNAL_HANDLERS, "1");
	SDL_SetHint(SDL_HINT_QUIT_ON_LAST_WINDOW_CLOSE, "0");
	// A click on a window that has no focus also does what it is for.
	SDL_SetHint(SDL_HINT_MOUSE_FOCUS_CLICKTHROUGH, "1");
	SDL_SetHint(SDL_HINT_VIDEO_ALLOW_SCREENSAVER, "1");
	// The fields show what an input method is working on; its list of candidates is its own.
	SDL_SetHint(SDL_HINT_IME_IMPLEMENTED_UI, "composition");

	if (want_x11())
		SDL_SetHintWithPriority(SDL_HINT_VIDEO_DRIVER, "x11", SDL_HINT_OVERRIDE);
	ok = SDL_Init(SDL_INIT_VIDEO);
	if (!ok && want_x11()) {
		SDL_ResetHint(SDL_HINT_VIDEO_DRIVER);
		ok = SDL_Init(SDL_INIT_VIDEO);
	}
	if (!ok)
		return false;

	win_wake_event = SDL_RegisterEvents(1);
	places = (struct places){ 0 };
	places_path = path ? SDL_strdup(path) : NULL;
	if (places_path)
		places_load(&places, places_path);
	return win_wake_event != 0;
}

void win_stop(void)
{
	for (int i = 0; i < WINDOWS_MAX; i++)
		win_close(win_all[i]);
	draw_stop();
	for (int i = 0; i < WIN_CURSOR_COUNT; i++) {
		SDL_DestroyCursor(cursors[i]);
		cursors[i] = NULL;
	}
	SDL_free(places_path);
	places_path = NULL;
	SDL_Quit();
}

const char *win_error(void)
{
	return SDL_GetError();
}

//
// Places
//

static bool now_at(const struct win *w, struct place *p)
{
	const SDL_WindowFlags flags = SDL_GetWindowFlags(w->window);

	if (flags & (SDL_WINDOW_FULLSCREEN | SDL_WINDOW_MAXIMIZED | SDL_WINDOW_MINIMIZED))
		return false;
	*p = w->kept;
	p->maximized = false;
	// On Wayland SDL makes the place up.
	p->positioned = strcmp(SDL_GetCurrentVideoDriver(), "wayland") != 0 && SDL_GetWindowPosition(w->window, &p->x, &p->y);
	if (!p->positioned) {
		p->x = 0;
		p->y = 0;
	}
	return w->hold || SDL_GetWindowSize(w->window, &p->w, &p->h);
}

static void keep(struct win *w, const struct place *p)
{
	const struct place *old = places_find(&places, p->name);

	w->kept = *p;
	if (old && places_same(old, p))
		return;
	places_set(&places, p);
	if (places_path && !places_save(&places, places_path))
		SDL_Log("the places of the windows cannot be written to %s", places_path);
}

static bool track(struct win *w)
{
	const uint64_t now = SDL_GetTicks() + 1;
	const bool settled = w->seen_at != 0 && now - w->seen_at >= SETTLED_MS;
	struct place p;

	if (!w->keep)
		return false;
	if (settled && !places_same(&w->seen, &w->kept))
		keep(w, &w->seen);
	if (now_at(w, &p)) {
		if (w->seen_at == 0 || !places_same(&p, &w->seen)) {
			w->seen = p;
			w->seen_at = now;
		}
		return !places_same(&w->seen, &w->kept);
	}
	w->seen_at = 0;
	if (((SDL_GetWindowFlags(w->window) & SDL_WINDOW_MAXIMIZED) != 0) != w->kept.maximized) {
		p = w->kept;
		p.maximized = !p.maximized;
		keep(w, &p);
	}
	return false;
}

bool win_track(void)
{
	bool moving = false;

	for (int i = 0; i < WINDOWS_MAX; i++) {
		if (win_all[i] && track(win_all[i]))
			moving = true;
	}
	return moving;
}

void win_hold_size(struct win *w, bool on)
{
	struct place p;

	if (on && !w->hold && w->keep && now_at(w, &p))
		keep(w, &p);
	w->hold = on;
}

static bool reachable(const struct place *p)
{
	struct screen screens[16];
	size_t used = 0;
	int count = 0;
	SDL_DisplayID *ids = SDL_GetDisplays(&count);

	for (int i = 0; i < count && used < SDL_arraysize(screens); i++) {
		SDL_Rect r;

		if (SDL_GetDisplayUsableBounds(ids[i], &r))
			screens[used++] = (struct screen){ r.x, r.y, r.w, r.h };
	}
	SDL_free(ids);
	return places_reachable(p, screens, used);
}

//
// Windows
//

struct win *win_by_id(SDL_WindowID id)
{
	for (int i = 0; i < WINDOWS_MAX; i++) {
		if (win_all[i] && SDL_GetWindowID(win_all[i]->window) == id)
			return win_all[i];
	}
	return NULL;
}

float win_density(struct win *w)
{
	const float density = SDL_GetWindowPixelDensity(w->window);

	return density > 0 ? density : 1;
}

static float scale_of(struct win *w)
{
	const float scale = SDL_GetWindowDisplayScale(w->window);

	return scale > 0 ? scale : 1;
}

// Points to the units that SDL sets sizes in.
static int units(struct win *w, float points)
{
	return (int)SDL_lroundf(points * scale_of(w) / win_density(w));
}

static int clamp(int value, int min, int max)
{
	if (max > 0 && value > max)
		value = max;
	return value < min ? min : value;
}

struct win *win_open(const struct win_options *o)
{
	const struct place *old = o->plain ? NULL : places_find(&places, o->name);
	int slot = 0;
	int width;
	int height;
	struct win *w;

	while (slot < WINDOWS_MAX && win_all[slot])
		slot++;
	if (slot == WINDOWS_MAX) {
		SDL_SetError("too many windows");
		return NULL;
	}
	w = calloc(1, sizeof(*w));
	if (!w) {
		SDL_OutOfMemory();
		return NULL;
	}
	w->slot = slot;
	w->window = SDL_CreateWindow(o->title, (int)o->w, (int)o->h,
		SDL_WINDOW_HIDDEN | SDL_WINDOW_RESIZABLE | SDL_WINDOW_HIGH_PIXEL_DENSITY | (o->plain ? SDL_WINDOW_BORDERLESS : 0));
	w->renderer = w->window ? SDL_CreateRenderer(w->window, NULL) : NULL;
	if (!w->renderer) {
		SDL_DestroyWindow(w->window);
		free(w);
		return NULL;
	}
	win_all[slot] = w;

	if (o->main) {
		const int version = SDL_GetVersion();

		fprintf(stderr, "recordbox: windows with SDL %d.%d.%d, %s, drawn with %s\n", SDL_VERSIONNUM_MAJOR(version), SDL_VERSIONNUM_MINOR(version),
			SDL_VERSIONNUM_MICRO(version), SDL_GetCurrentVideoDriver(), SDL_GetRendererName(w->renderer));
	}

	// Only the main window waits for the screen: two that do would each get half of the pictures.
	SDL_SetRenderVSync(w->renderer, o->main ? 1 : 0);
	win_set_min_size(w, o->min_w, o->min_h);
	win_set_max_size(w, o->max_w, o->max_h);
	width = units(w, o->w);
	height = units(w, o->h);
	if (old) {
		width = clamp(old->w, units(w, o->min_w), units(w, o->max_w));
		height = clamp(old->h, units(w, o->min_h), units(w, o->max_h));
	}
	SDL_SetWindowSize(w->window, width, height);
	if (old && old->positioned && reachable(old))
		SDL_SetWindowPosition(w->window, old->x, old->y);
	if (old && old->maximized)
		SDL_MaximizeWindow(w->window);

	w->keep = !o->plain;
	SDL_strlcpy(w->kept.name, o->name, sizeof(w->kept.name));
	w->kept.w = width;
	w->kept.h = height;
	if (old)
		w->kept = *old;

	SDL_SetHint(SDL_HINT_WINDOW_ACTIVATE_WHEN_SHOWN, o->plain ? "0" : "1");
	SDL_ShowWindow(w->window);
	return w;
}

void win_close(struct win *w)
{
	struct place p;

	if (!w)
		return;
	if (w->keep && now_at(w, &p))
		keep(w, &p);
	draw_forget(w);
	win_all[w->slot] = NULL;
	SDL_DestroyRenderer(w->renderer);
	SDL_DestroyWindow(w->window);
	free(w);
}

void win_get_info(struct win *w, struct win_info *info)
{
	const SDL_WindowFlags flags = SDL_GetWindowFlags(w->window);
	const SDL_DisplayMode *mode = SDL_GetCurrentDisplayMode(SDL_GetDisplayForWindow(w->window));
	const float density = win_density(w);

	*info = (struct win_info){
		.scale = scale_of(w),
		.focused = (flags & SDL_WINDOW_INPUT_FOCUS) != 0,
		.minimized = (flags & SDL_WINDOW_MINIMIZED) != 0,
		.maximized = (flags & SDL_WINDOW_MAXIMIZED) != 0,
		.fullscreen = (flags & SDL_WINDOW_FULLSCREEN) != 0,
	};
	SDL_GetWindowSizeInPixels(w->window, &info->w, &info->h);
	if (SDL_GetWindowPosition(w->window, &info->x, &info->y)) {
		info->x = (int)((float)info->x * density);
		info->y = (int)((float)info->y * density);
	}
	if (mode) {
		info->screen_w = (int)((float)mode->w * mode->pixel_density);
		info->screen_h = (int)((float)mode->h * mode->pixel_density);
	}
	info->max_texture = (int)SDL_GetNumberProperty(SDL_GetRendererProperties(w->renderer), SDL_PROP_RENDERER_MAX_TEXTURE_SIZE_NUMBER, 0);
	if (info->max_texture <= 0)
		info->max_texture = 8192;
}

void win_set_title(struct win *w, const char *title)
{
	SDL_SetWindowTitle(w->window, title);
}

void win_set_icon(struct win *w, const uint8_t *rgba, int32_t width, int32_t height)
{
	// SDL only reads the pixels.
	SDL_Surface *s = SDL_CreateSurfaceFrom(width, height, SDL_PIXELFORMAT_RGBA32, (void *)(uintptr_t)rgba, width * 4);

	SDL_SetWindowIcon(w->window, s);
	SDL_DestroySurface(s);
}

void win_set_size(struct win *w, float width, float height)
{
	SDL_SetWindowSize(w->window, units(w, width), units(w, height));
}

void win_set_min_size(struct win *w, float width, float height)
{
	SDL_SetWindowMinimumSize(w->window, units(w, width), units(w, height));
}

void win_set_max_size(struct win *w, float width, float height)
{
	SDL_SetWindowMaximumSize(w->window, units(w, width), units(w, height));
}

void win_set_fullscreen(struct win *w, bool on)
{
	SDL_SetWindowFullscreen(w->window, on);
}

void win_set_maximized(struct win *w, bool on)
{
	if (on)
		SDL_MaximizeWindow(w->window);
	else
		SDL_RestoreWindow(w->window);
}

void win_set_minimized(struct win *w, bool on)
{
	if (on)
		SDL_MinimizeWindow(w->window);
	else
		SDL_RestoreWindow(w->window);
}

void win_raise(struct win *w)
{
	SDL_RaiseWindow(w->window);
}

void win_set_cursor(enum win_cursor cursor)
{
	static const SDL_SystemCursor system[WIN_CURSOR_COUNT] = {
		[WIN_CURSOR_ARROW] = SDL_SYSTEM_CURSOR_DEFAULT,
		[WIN_CURSOR_HAND] = SDL_SYSTEM_CURSOR_POINTER,
		[WIN_CURSOR_TEXT] = SDL_SYSTEM_CURSOR_TEXT,
		[WIN_CURSOR_CROSS] = SDL_SYSTEM_CURSOR_CROSSHAIR,
		[WIN_CURSOR_MOVE] = SDL_SYSTEM_CURSOR_MOVE,
		[WIN_CURSOR_WAIT] = SDL_SYSTEM_CURSOR_WAIT,
		[WIN_CURSOR_PROGRESS] = SDL_SYSTEM_CURSOR_PROGRESS,
		[WIN_CURSOR_FORBIDDEN] = SDL_SYSTEM_CURSOR_NOT_ALLOWED,
		[WIN_CURSOR_WIDTH] = SDL_SYSTEM_CURSOR_EW_RESIZE,
		[WIN_CURSOR_HEIGHT] = SDL_SYSTEM_CURSOR_NS_RESIZE,
		[WIN_CURSOR_NESW] = SDL_SYSTEM_CURSOR_NESW_RESIZE,
		[WIN_CURSOR_NWSE] = SDL_SYSTEM_CURSOR_NWSE_RESIZE,
	};

	if (cursor == WIN_CURSOR_NONE) {
		SDL_HideCursor();
		return;
	}
	if (cursor >= WIN_CURSOR_COUNT)
		cursor = WIN_CURSOR_ARROW;
	if (!cursors[cursor])
		cursors[cursor] = SDL_CreateSystemCursor(system[cursor]);
	SDL_SetCursor(cursors[cursor]);
	SDL_ShowCursor();
}
