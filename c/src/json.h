#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// The parts of JSON files. Each function that reads returns false when something else is there; the
// place it is at then does not matter any more.
//

struct json {
	const uint8_t *at;
	const uint8_t *end;
};

// Skips white space, and tells whether that was all.
bool json_end(struct json *in);

// Skips one character, and the white space around it.
bool json_take(struct json *in, char c);

// Appends the text to `out`, which is NULL to skip it.
bool json_text(struct json *in, struct buf *out);

bool json_bool(struct json *in, bool *out);

// A whole number without a fraction or an exponent.
bool json_whole(struct json *in, int64_t min, int64_t max, int64_t *out);

// Skips a value of any kind.
bool json_skip(struct json *in);

// Reads an object: calls `field` for each name, to read the value.
bool json_object(struct json *in, bool (*field)(void *context, struct text name, struct json *in), void *context);

//
// Writing
//

void json_write_text(struct buf *out, struct text t);
