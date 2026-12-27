#pragma once

#include "color.h"

//
// The colours and sizes of the app, in the dark and the light appearance. They are listed in theme_list.h.
//

enum theme_color {
#define COLOR(name, dark, light) THEME_##name,
#define FIXED(name, rgb) THEME_##name,
#include "theme_list.h"
	THEME_COLOR_COUNT
};

// Sizes in points: THEME_TEXT_BODY and so on.
enum theme_size {
#define SIZE(name, points) THEME_##name,
#include "theme_list.h"
	THEME_SIZE_COUNT
};

struct color theme_color(enum theme_color color, bool light);

float theme_size(enum theme_size size);

// A grey of the dark appearance as 0xRRGGBB, or what stands for it in the light one. Real colours stay as they are.
struct color theme_gray(uint32_t rgb, bool light);

//
// The appearance that is drawn now, for all windows. For any thread.
//

bool theme_is_light(void);

// Returns what it was. What is always dark, such as a selected row, sets it for a moment and then puts it back.
bool theme_set_light(bool light);
