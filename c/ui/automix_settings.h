#pragma once

#include "panel.h"

//
// The settings of Automix, which are in a dialog without a title. The program draws the list to choose from over them.
//

#define AUTOMIX_SETTINGS_WIDTH 504.0f
#define AUTOMIX_SETTINGS_HEIGHT 266.0f

enum automix_setting {
	AUTOMIX_REPEAT,
	AUTOMIX_RANDOM,
	AUTOMIX_DOUBLE_CLICK,
	AUTOMIX_CROSSFADE,		// the list
	AUTOMIX_OK,
	AUTOMIX_SETTINGS
};

// Where the one with this number is, in r, where all of them are.
struct rect automix_setting_place(struct rect r, enum automix_setting which);

// `on`: the first three. Returns the one that was clicked, or AUTOMIX_SETTINGS.
enum automix_setting automix_settings_show(struct panel *p, struct rect r, const bool on[AUTOMIX_CROSSFADE]);
