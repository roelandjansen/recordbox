#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"

//
// UTF-8 text with its length, without a terminating NUL. A zeroed struct is an empty text.
//

struct text {
	const char *s;
	size_t len;
};

// The text of a string literal.
#define TEXT(literal) ((struct text){ (literal), sizeof(literal) - 1 })

bool text_equal(struct text a, struct text b);

// The same but for upper and lower case, in the Latin, Greek and Cyrillic alphabets.
bool text_same_letters(struct text a, struct text b);

// Appends a text with small letters for the capitals of these alphabets.
void text_fold(struct buf *out, struct text t);

// Empty, or nothing but white space.
bool text_blank(struct text t);

// Number of characters, and the first `max` of them.
size_t text_chars(struct text t);
struct text text_clip(struct text t, size_t max);

// The last part of a path; empty for "", "/" and "..".
struct text text_file_name(struct text path);

uint32_t text_hash(struct text t);

// Without white space at the start and the end.
struct text text_trim(struct text t);

bool text_starts_with(struct text t, struct text start);
bool text_ends_with(struct text t, struct text end);

// What is behind the last dot of a file name. A dot at the start does not begin an extension; `s`
// is NULL when there is none.
struct text text_extension(struct text name);
