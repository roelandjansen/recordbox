#pragma once

#include "fx_parts.h"

//
// The PAD EDITOR: which mode each of the eight mode buttons of a controller is for, and what the pads of a mode do. The
// program opens the lists. Its colours are the same in both appearances.
//

#define PAD_EDITOR_TABS 2
#define PAD_EDITOR_MODES 8
#define PAD_EDITOR_PADS 16

// The numbers of the controls. Those of tab, mode or pad n are the first one of each kind, and n.
enum pad_editor_control {
	PAD_EDITOR_NOTHING,
	PAD_EDITOR_TEMPLATES,
	PAD_EDITOR_TAB = 2,
	PAD_EDITOR_MODE = 8,
	PAD_EDITOR_PAD = 16,
};

struct pad_editor_pad {
	struct fx_text name;		// what it is for
	struct fx_text value;
};

struct pad_editor {
	uint32_t tab;			// from 0, as `mode`
	uint32_t mode;
	struct fx_text modes[PAD_EDITOR_MODES];
	struct pad_editor_pad pads[PAD_EDITOR_PADS];
	bool own;			// the pads of this mode can be changed
};

struct pad_editor_use {
	uint32_t clicked;
	bool list;			// it is a mode, and its list is wanted
};

struct point pad_editor_size(void);

struct pad_editor_use pad_editor_show(struct panel *p, struct rect r, const struct pad_editor *e);
