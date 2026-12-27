#include "window_parts.h"

// The last event, whose texts the caller may still read.
static SDL_Event last;
static char typed[8];
static bool typed_waits;		// `typed` is the next event
static struct win_event typed_event;
static SDL_AtomicInt wake_waits;	// a wake event is in the queue

static uint32_t modifiers(SDL_Keymod mod)
{
	return (mod & SDL_KMOD_CTRL ? WIN_CTRL : 0) | (mod & SDL_KMOD_SHIFT ? WIN_SHIFT : 0) | (mod & SDL_KMOD_ALT ? WIN_ALT : 0);
}

static bool button(const SDL_MouseButtonEvent *b, struct win_event *e)
{
	static const uint8_t order[] = { [SDL_BUTTON_LEFT] = 0, [SDL_BUTTON_RIGHT] = 1, [SDL_BUTTON_MIDDLE] = 2, [SDL_BUTTON_X1] = 3,
		[SDL_BUTTON_X2] = 4 };

	if (b->button == 0 || b->button >= SDL_arraysize(order))
		return false;
	e->kind = WIN_BUTTON;
	e->button = order[b->button];
	e->pressed = b->down;
	e->x = b->x * win_density(e->window);
	e->y = b->y * win_density(e->window);
	return true;
}

static bool key(const SDL_KeyboardEvent *k, struct win_event *e)
{
	const char *name = key_logical(k->scancode, k->mod, typed);

	e->kind = WIN_KEY;
	e->modifiers = modifiers(k->mod);
	e->pressed = k->down;
	e->text = name;
	e->physical = key_physical(k->scancode);

	// Without a text field SDL gives no text, but some shortcuts are for a character that has no key of its own.
	if (k->down && !e->window->typing && !(k->mod & SDL_KMOD_CTRL)) {
		if (name != typed && *name && !name[1])
			SDL_strlcpy(typed, name, sizeof(typed));
		if (name == typed || (*name && !name[1])) {
			typed_event = *e;
			typed_event.kind = WIN_TEXT;
			typed_event.text = typed;
			typed_event.physical = "";
			typed_waits = true;
		}
	}
	return true;
}

// The window that an event is for; NULL if it is for none of ours.
static struct win *window_of(const SDL_Event *s)
{
	SDL_Window *w = SDL_GetWindowFromEvent(s);

	return w ? win_by_id(SDL_GetWindowID(w)) : NULL;
}

static bool translate(const SDL_Event *s, struct win_event *e)
{
	*e = (struct win_event){ .window = window_of(s), .modifiers = modifiers(SDL_GetModState()), .text = "", .physical = "" };

	if (s->type == SDL_EVENT_RENDER_DEVICE_RESET || s->type == SDL_EVENT_RENDER_TARGETS_RESET) {
		for (int i = 0; i < WINDOWS_MAX; i++) {
			if (win_all[i])
				draw_forget(win_all[i]);
		}
	}
	if (!e->window)
		return false;
	switch (s->type) {
	case SDL_EVENT_MOUSE_MOTION:
		e->kind = WIN_MOVE;
		e->x = s->motion.x * win_density(e->window);
		e->y = s->motion.y * win_density(e->window);
		return true;
	case SDL_EVENT_MOUSE_BUTTON_DOWN:
	case SDL_EVENT_MOUSE_BUTTON_UP:
		return button(&s->button, e);
	case SDL_EVENT_MOUSE_WHEEL:
		e->kind = WIN_WHEEL;
		e->x = -s->wheel.x;
		e->y = s->wheel.y;
		return true;
	case SDL_EVENT_WINDOW_MOUSE_LEAVE:
		e->kind = WIN_LEAVE;
		return true;
	case SDL_EVENT_KEY_DOWN:
	case SDL_EVENT_KEY_UP:
		return key(&s->key, e);
	case SDL_EVENT_TEXT_INPUT:
		e->kind = WIN_TEXT;
		e->text = s->text.text;
		return true;
	case SDL_EVENT_TEXT_EDITING:
		e->kind = WIN_COMPOSE;
		e->text = s->edit.text;
		return true;
	case SDL_EVENT_WINDOW_FOCUS_GAINED:
	case SDL_EVENT_WINDOW_FOCUS_LOST:
		e->kind = WIN_FOCUS;
		e->pressed = s->type == SDL_EVENT_WINDOW_FOCUS_GAINED;
		return true;
	case SDL_EVENT_DROP_POSITION:
		e->kind = WIN_DROP_OVER;
		e->x = s->drop.x * win_density(e->window);
		e->y = s->drop.y * win_density(e->window);
		return true;
	case SDL_EVENT_DROP_FILE:
		e->kind = WIN_DROP_FILE;
		e->x = s->drop.x * win_density(e->window);
		e->y = s->drop.y * win_density(e->window);
		e->text = s->drop.data ? s->drop.data : "";
		return true;
	case SDL_EVENT_DROP_COMPLETE:
		e->kind = WIN_DROP_END;
		return true;
	case SDL_EVENT_WINDOW_CLOSE_REQUESTED:
		e->kind = WIN_CLOSE;
		return true;
	default:
		if (s->type < SDL_EVENT_WINDOW_FIRST || s->type > SDL_EVENT_WINDOW_LAST)
			return false;
		e->kind = WIN_CHANGED;
		return true;
	}
}

bool win_next_event(struct win_event *event, int32_t ms)
{
	uint64_t end = ms < 0 ? 0 : SDL_GetTicks() + (uint64_t)ms;

	if (typed_waits) {
		typed_waits = false;
		*event = typed_event;
		return true;
	}
	for (;;) {
		const bool moving = win_track();
		const uint64_t now = SDL_GetTicks();
		int32_t left = -1;

		if (ms >= 0)
			left = end > now ? (int32_t)(end - now) : 0;
		// To see that a window has come to rest.
		if (moving && (left < 0 || left > 100))
			left = 100;
		if (SDL_WaitEventTimeout(&last, left)) {
			if (last.type == win_wake_event) {
				// What came after it is for the next picture too; to leave that for later would put it off more each time.
				SDL_SetAtomicInt(&wake_waits, 0);
				ms = 0;
				end = 0;
				continue;
			}
			if (translate(&last, event))
				return true;
		} else if (ms >= 0 && SDL_GetTicks() >= end) {
			return false;
		}
	}
}

void win_wake(void)
{
	SDL_Event e = { .type = win_wake_event };

	// One is enough. A playing track asks for many.
	if (SDL_SetAtomicInt(&wake_waits, 1) == 0 && !SDL_PushEvent(&e))
		SDL_SetAtomicInt(&wake_waits, 0);
}

void win_set_typing(struct win *w, const struct win_rect *at)
{
	const float density = win_density(w);

	if (at) {
		const SDL_Rect r = { (int)((float)at->x / density), (int)((float)at->y / density), (int)((float)at->w / density),
			(int)((float)at->h / density) };

		SDL_SetTextInputArea(w->window, &r, 0);
		if (!w->typing)
			w->typing = SDL_StartTextInput(w->window);
	} else if (w->typing) {
		SDL_StopTextInput(w->window);
		w->typing = false;
	}
}

bool win_copy_text(const char *text)
{
	return SDL_SetClipboardText(text);
}

char *win_paste_text(void)
{
	return SDL_GetClipboardText();
}

void win_free_text(char *text)
{
	SDL_free(text);
}
