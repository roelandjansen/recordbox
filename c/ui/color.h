#pragma once

#include "mesh.h"

#define COLOR_NONE ((struct color){ 0 })

// From 0xRRGGBB.
struct color color_rgb(uint32_t rgb);

// White of this opacity.
struct color color_white(uint8_t alpha);

bool color_same(struct color a, struct color b);

// `t` from 0 (all of a) to 1 (all of b), mixed as light.
struct color color_mix(struct color a, struct color b, float t);

// Opacity times `t`, up to 1, as light.
struct color color_fade(struct color c, float t);

// All four values times `t`: opacity as the eye sees it.
struct color color_dim(struct color c, float t);

// A grey of the dark appearance as 0xRRGGBB, or what stands for it in the light one.
struct color color_gray(uint32_t rgb, bool light);
