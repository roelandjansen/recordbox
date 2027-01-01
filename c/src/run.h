#pragma once

#include "buf.h"

//
// Other programs
//

// Runs a program that is on PATH to its end, without input. `args` begins with its name and ends with NULL. `out` and
// `error` get what it writes; what goes to NULL is dropped. Returns its exit status, 128 and more when a signal ended
// it, or -1 when it can not be run, with the reason in errno.
int run_program(const char *const args[], struct buf *out, struct buf *error);
