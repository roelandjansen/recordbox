#pragma once

#include <stdbool.h>
#include <stdint.h>

#include "text.h"

//
// Numbers that people or other programs wrote. White space around them does not matter.
//

// A whole number, also with a sign or zeros before it.
bool text_whole(struct text t, int64_t *out);

// Any number; 0 when it is none. The sign between it and its fraction can be a comma.
double text_number(struct text t);

// The same, but tells when it is none.
bool text_read_number(struct text t, double *out);

// "5:30", "1:02:03" or seconds, in seconds
double text_time(struct text t);
