#pragma once

#include "buf.h"
#include "text.h"

// Appends a text as it is compared and searched: small letters without accents, and each letter in its simplest form
// (as in Unicode's NFKD), so that "cafe" finds "CAFÉ".
void fold_text(struct buf *out, struct text t);
