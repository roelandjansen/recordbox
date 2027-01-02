#pragma once

#include <stdint.h>

#include "buf.h"

//
// Dates and times where the computer is. A time is in milliseconds since the start of 1970 in UTC.
//

int64_t dates_now(void);

// Adds a time the way `format` says, which is as for strftime(). Names, and AM and PM, are English.
void dates_write(struct buf *out, const char *format, int64_t time);

// Counts days: 1 is the first day of the year 1. 0 when the time cannot be.
int64_t dates_day(int64_t time);
