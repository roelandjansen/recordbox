#include "theme.h"

#include <stdatomic.h>

// app/src/theme.rs reads and sets it too.
atomic_bool theme_light;

bool theme_is_light(void)
{
	return atomic_load_explicit(&theme_light, memory_order_relaxed);
}

bool theme_set_light(bool light)
{
	return atomic_exchange_explicit(&theme_light, light, memory_order_relaxed);
}

struct color theme_color(enum theme_color color, bool light)
{
	static const uint32_t colors[THEME_COLOR_COUNT][2] = {
#define COLOR(name, dark, light) [THEME_##name] = { dark, light },
#define FIXED(name, rgb) [THEME_##name] = { rgb, rgb },
#include "theme_list.h"
	};

	return color_rgb(colors[color][light]);
}

float theme_size(enum theme_size size)
{
	static const float sizes[THEME_SIZE_COUNT] = {
#define SIZE(name, points) [THEME_##name] = (float)points,
#include "theme_list.h"
	};

	return sizes[size];
}

struct color theme_gray(uint32_t rgb, bool light)
{
	static const struct {
		uint32_t last;
		uint32_t rgb;
	} grays[] = {
#define GRAYS(last, light) { last, light },
#include "theme_list.h"
	};
	const uint32_t r = rgb >> 16 & 0xff;
	const uint32_t g = rgb >> 8 & 0xff;
	const uint32_t b = rgb & 0xff;
	const uint32_t low = r < g ? (r < b ? r : b) : (g < b ? g : b);
	const uint32_t high = r > g ? (r > b ? r : b) : (g > b ? g : b);
	size_t i = 0;

	if (!light || high - low > 6)
		return color_rgb(rgb);
	while ((r + g + b) / 3 > grays[i].last)
		i++;
	return color_rgb(grays[i].rgb);
}
