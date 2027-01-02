#pragma once

#include <stdbool.h>

#include "buf.h"
#include "text.h"

//
// Letters with accents have two spellings in Unicode: as one character (NFC) or as a letter and
// separate accents (NFD). Both look the same; drives and programs differ in which they use. Bytes
// that are not UTF-8 stay as they are.
//

// Appends a text with its letters composed (NFC).
void spell_composed(struct buf *out, struct text t);

// Appends a text with its letters taken apart as HFS+ has them in names: some signs stay as they are.
void spell_apart(struct buf *out, struct text t);

// Appends a form of a path that is equal for two paths of the same file on a drive: composed, and
// with small letters.
void spell_path_key(struct buf *out, struct text path);

// Whether two paths are the same file on a drive. Sets `failed` when there is no memory to know it.
bool spell_same_path(struct text a, struct text b, bool *failed);
