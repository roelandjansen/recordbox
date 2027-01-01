#pragma once

#include "text.h"

// The key that a name such as "Am", "F#", "Ebm", "C major", "8A" or "1m" stands for: 0 to 11 is 1A to 12A (minor),
// 12 to 23 is 1B to 12B (major); -1 when it is no key.
int key_from_name(struct text name);
