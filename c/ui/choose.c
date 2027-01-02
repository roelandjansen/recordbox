#include "choose.h"

#include <SDL3/SDL.h>

#include "window.h"

#define FILTERS_MAX 8

// The answer can come in another thread.
static SDL_SpinLock lock;
static enum choose_state state;
static char *answer;
static size_t answer_len;

// SDL wants the filters to stay until the answer is there.
static SDL_DialogFileFilter filters[FILTERS_MAX];
static int filter_count;

static void finish(enum choose_state how, char *text, size_t len)
{
	SDL_LockSpinlock(&lock);
	if (state == CHOOSE_WAITS) {
		state = how;
		answer = text;
		answer_len = len;
		text = NULL;
	}
	SDL_UnlockSpinlock(&lock);
	SDL_free(text);
	win_wake();
}

static void SDLCALL answered(void *data, const char *const *files, int filter)
{
	size_t len = 0;
	char *text;

	(void)data;
	(void)filter;
	if (!files) {
		text = SDL_strdup(SDL_GetError());
		finish(CHOOSE_FAILED, text, text ? SDL_strlen(text) : 0);
		return;
	}
	for (size_t i = 0; files[i]; i++)
		len += SDL_strlen(files[i]) + 1;
	if (!len) {
		finish(CHOOSE_CANCELLED, NULL, 0);
		return;
	}
	text = SDL_malloc(len);
	if (!text) {
		finish(CHOOSE_FAILED, NULL, 0);
		return;
	}
	len = 0;
	for (size_t i = 0; files[i]; i++) {
		const size_t n = SDL_strlen(files[i]) + 1;

		SDL_memcpy(text + len, files[i], n);
		len += n;
	}
	finish(CHOOSE_DONE, text, len);
}

static void free_filters(void)
{
	for (int i = 0; i < filter_count; i++) {
		SDL_free((void *)(uintptr_t)filters[i].name);
		SDL_free((void *)(uintptr_t)filters[i].pattern);
	}
	filter_count = 0;
}

static bool copy_filters(const struct choose_options *o)
{
	free_filters();
	for (size_t i = 0; i < o->filter_count && i < FILTERS_MAX; i++) {
		SDL_DialogFileFilter *const f = &filters[filter_count++];

		f->name = SDL_strdup(o->filters[i].name);
		f->pattern = SDL_strdup(o->filters[i].endings);
		if (!f->name || !f->pattern)
			return false;
	}
	return true;
}

// The folder ends with a "/", or its last part would be taken for a file. The name cannot have one in it.
static char *location(const struct choose_options *o)
{
	const size_t n = SDL_strlen(o->folder);
	const bool save = o->kind == CHOOSE_SAVE;
	char *s = NULL;

	if (SDL_asprintf(&s, "%s%s%s", o->folder, n && o->folder[n - 1] != '/' ? "/" : "", save ? o->name : "") < 0)
		return NULL;
	for (char *c = s + SDL_strlen(s) - (save ? SDL_strlen(o->name) : 0); *c; c++) {
		if (*c == '/')
			*c = '_';
	}
	return s;
}

bool choose_start(const struct choose_options *o)
{
	static const SDL_FileDialogType types[] = { SDL_FILEDIALOG_OPENFILE, SDL_FILEDIALOG_OPENFILE, SDL_FILEDIALOG_OPENFOLDER, SDL_FILEDIALOG_SAVEFILE };
	SDL_Window *const window = SDL_GetKeyboardFocus();
	SDL_PropertiesID p;
	char *at;
	bool free_now;

	SDL_LockSpinlock(&lock);
	free_now = state == CHOOSE_NONE;
	SDL_UnlockSpinlock(&lock);
	if (!free_now || o->kind > CHOOSE_SAVE || !copy_filters(o))
		return false;
	at = location(o);
	p = SDL_CreateProperties();
	if (!at || !p) {
		SDL_free(at);
		SDL_DestroyProperties(p);
		return false;
	}
	SDL_SetStringProperty(p, SDL_PROP_FILE_DIALOG_TITLE_STRING, o->title);
	if (*at)
		SDL_SetStringProperty(p, SDL_PROP_FILE_DIALOG_LOCATION_STRING, at);
	if (window)
		SDL_SetPointerProperty(p, SDL_PROP_FILE_DIALOG_WINDOW_POINTER, window);
	if (filter_count) {
		SDL_SetPointerProperty(p, SDL_PROP_FILE_DIALOG_FILTERS_POINTER, filters);
		SDL_SetNumberProperty(p, SDL_PROP_FILE_DIALOG_NFILTERS_NUMBER, filter_count);
	}
	SDL_SetBooleanProperty(p, SDL_PROP_FILE_DIALOG_MANY_BOOLEAN, o->kind == CHOOSE_FILES);
	SDL_LockSpinlock(&lock);
	state = CHOOSE_WAITS;
	SDL_UnlockSpinlock(&lock);
	// (It can be answered before this returns.)
	SDL_ShowFileDialogWithProperties(types[o->kind], answered, NULL, p);
	SDL_DestroyProperties(p);
	SDL_free(at);
	return true;
}

bool choose_ready(void)
{
	bool ready;

	SDL_LockSpinlock(&lock);
	ready = state != CHOOSE_NONE && state != CHOOSE_WAITS;
	SDL_UnlockSpinlock(&lock);
	return ready;
}

enum choose_state choose_result(char **text, size_t *len)
{
	enum choose_state now;

	*text = NULL;
	*len = 0;
	SDL_LockSpinlock(&lock);
	now = state;
	if (now != CHOOSE_NONE && now != CHOOSE_WAITS) {
		*text = answer;
		*len = answer_len;
		answer = NULL;
		state = CHOOSE_NONE;
	}
	SDL_UnlockSpinlock(&lock);
	return now;
}

void choose_free(char *text)
{
	SDL_free(text);
}
