#include "color.h"

#include <math.h>

struct color color_rgb(uint32_t rgb)
{
	return (struct color){ (uint8_t)(rgb >> 16), (uint8_t)(rgb >> 8), (uint8_t)rgb, 255 };
}

bool color_same(struct color a, struct color b)
{
	return a.r == b.r && a.g == b.g && a.b == b.b && a.a == b.a;
}

// To a whole number, within the range.
static uint8_t whole(float v)
{
	v += 0.5f;
	if (!(v > 0))
		return 0;
	return v >= 255 ? 255 : (uint8_t)v;
}

// sRGB to light, 0 to 1.
static float light_of(uint8_t s)
{
	return s <= 10 ? (float)s / 3294.6f : powf(((float)s + 14.025f) / 269.025f, 2.4f);
}

static uint8_t from_light(float l)
{
	if (l <= 0)
		return 0;
	if (l <= 0.0031308f)
		return whole(3294.6f * l);
	return l <= 1 ? whole(269.025f * powf(l, 1.0f / 2.4f) - 14.025f) : 255;
}

struct color color_white(uint8_t alpha)
{
	const float a = (float)alpha / 255.0f;
	const uint8_t v = from_light(a);

	return (struct color){ v, v, v, whole(a * 255.0f) };
}

struct color color_mix(struct color a, struct color b, float t)
{
	if (t <= 0 || color_same(a, b))
		return a;
	if (t >= 1)
		return b;

	const float r = light_of(a.r);
	const float g = light_of(a.g);
	const float c = light_of(a.b);
	const float o = (float)a.a / 255.0f;

	return (struct color){
		from_light(r + (light_of(b.r) - r) * t),
		from_light(g + (light_of(b.g) - g) * t),
		from_light(c + (light_of(b.b) - c) * t),
		whole((o + ((float)b.a / 255.0f - o) * t) * 255.0f),
	};
}

struct color color_fade(struct color c, float t)
{
	if (t >= 1)
		return c;
	if (t <= 0)
		return COLOR_NONE;
	return (struct color){ from_light(t * light_of(c.r)), from_light(t * light_of(c.g)), from_light(t * light_of(c.b)),
		whole(t * ((float)c.a / 255.0f) * 255.0f) };
}

struct color color_dim(struct color c, float t)
{
	return (struct color){ whole((float)c.r * t), whole((float)c.g * t), whole((float)c.b * t), whole((float)c.a * t) };
}

struct color color_gray(uint32_t rgb, bool light)
{
	// What most of the colours of rekordbox with the nearest dark grey turn into, see app/src/theme.rs.
	static const struct {
		uint32_t last;
		uint32_t rgb;
	} ramp[] = {
		{ 0x1b, 0xffffff }, { 0x23, 0xf0f0f0 }, { 0x2d, 0xc8c8c8 }, { 0x3f, 0xbebebe }, { 0x4f, 0xc8c8c8 }, { 0x5c, 0x787878 },
		{ 0x6e, 0x000000 }, { 0x79, 0x787878 }, { 0xa4, 0x000000 }, { 0xb8, 0x9b9b9b }, { 0xd4, 0x323232 }, { 0xff, 0x000000 },
	};
	const uint32_t r = rgb >> 16 & 0xff;
	const uint32_t g = rgb >> 8 & 0xff;
	const uint32_t b = rgb & 0xff;
	const uint32_t low = r < g ? (r < b ? r : b) : (g < b ? g : b);
	const uint32_t high = r > g ? (r > b ? r : b) : (g > b ? g : b);
	size_t i = 0;

	// Real colours stay as they are.
	if (!light || high - low > 6)
		return color_rgb(rgb);
	while ((r + g + b) / 3 > ramp[i].last)
		i++;
	return color_rgb(ramp[i].rgb);
}
