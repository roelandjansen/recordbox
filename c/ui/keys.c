#include "window_parts.h"

// Keys that give no character. The names are egui's.
static const char *special(SDL_Keycode key)
{
	static const char *const functions[] = {
		"F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
		"F13", "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24",
	};

	if (key >= SDLK_F1 && key <= SDLK_F12)
		return functions[key - SDLK_F1];
	if (key >= SDLK_F13 && key <= SDLK_F24)
		return functions[12 + key - SDLK_F13];
	switch (key) {
	case SDLK_DOWN: return "Down";
	case SDLK_LEFT: return "Left";
	case SDLK_RIGHT: return "Right";
	case SDLK_UP: return "Up";
	case SDLK_ESCAPE: return "Escape";
	case SDLK_TAB:
	case SDLK_LEFT_TAB: return "Tab";
	case SDLK_BACKSPACE: return "Backspace";
	case SDLK_RETURN:
	case SDLK_KP_ENTER: return "Enter";
	case SDLK_INSERT: return "Insert";
	case SDLK_DELETE: return "Delete";
	case SDLK_HOME: return "Home";
	case SDLK_END: return "End";
	case SDLK_PAGEUP: return "PageUp";
	case SDLK_PAGEDOWN: return "PageDown";
	case SDLK_COPY: return "Copy";
	case SDLK_CUT: return "Cut";
	case SDLK_PASTE: return "Paste";
	default: return "";
	}
}

// The number pad: with Num Lock, or for the keys that do not change, and without it.
static const char *pad(SDL_Scancode code, bool numbers)
{
	static const char *const digits[] = { "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "." };
	static const char *const other[] = { "End", "Down", "PageDown", "Left", "", "Right", "Home", "Up", "PageUp", "Insert", "Delete" };

	if (code >= SDL_SCANCODE_KP_1 && code <= SDL_SCANCODE_KP_PERIOD)
		return numbers ? digits[code - SDL_SCANCODE_KP_1] : other[code - SDL_SCANCODE_KP_1];
	switch (code) {
	case SDL_SCANCODE_KP_DIVIDE: return "/";
	case SDL_SCANCODE_KP_MULTIPLY: return "*";
	case SDL_SCANCODE_KP_MINUS: return "-";
	case SDL_SCANCODE_KP_PLUS: return "+";
	case SDL_SCANCODE_KP_EQUALS: return "=";
	default: return NULL;
	}
}

const char *key_physical(SDL_Scancode code)
{
	// In the order of SDL's codes, from the one of A.
	static const char *const row[] = {
		"A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
		"1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "Enter", "Escape", "Backspace", "Tab", "Space",
		"-", "=", "[", "]", "\\", "\\", ";", "'", "`", ",", ".", "/",
	};
	const char *name = pad(code, true);

	if (name)
		return name;
	if (code >= SDL_SCANCODE_A && code < SDL_SCANCODE_A + SDL_arraysize(row))
		return row[code - SDL_SCANCODE_A];
	// The rest is the same on all keyboards.
	return special(SDL_SCANCODE_TO_KEYCODE(code));
}

const char *key_logical(SDL_Scancode code, SDL_Keymod mod, char room[8])
{
	const char *name = pad(code, (mod & SDL_KMOD_NUM) != 0);
	const SDL_Keycode key = SDL_GetKeyFromScancode(code, mod, false);
	char *end;

	if (name)
		return name;
	name = special(key);
	if (*name || key < 0x20 || key > 0x10ffff)
		return name;
	end = SDL_UCS4ToUTF8(key, room);
	*end = '\0';
	return room;
}
