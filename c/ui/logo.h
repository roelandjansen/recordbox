#pragma once

#include <stdbool.h>
#include <stdint.h>

#include "mesh.h"

//
// The logo: the word in one colour, with the sign of the program at its left. It is 616 x 83 units large.
//

#define LOGO_ASPECT (616.0f / 83.0f)

// Fills width x height pixels, premultiplied. False: there is no memory for it.
bool logo_draw(uint8_t *rgba, int width, int height, struct color word);
