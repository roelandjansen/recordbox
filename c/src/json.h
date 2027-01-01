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

// Any number, as the nearest one that there is. Not one that is too large, or has hundreds of digits.
bool json_number(struct json *in, double *out);
bool json_float(struct json *in, float *out);

bool json_null(struct json *in);

// Skips a value of any kind.
bool json_skip(struct json *in);

// Reads an object: calls `field` for each name, to read the value.
bool json_object(struct json *in, bool (*field)(void *context, struct text name, struct json *in), void *context);

// Reads a list: calls `item` for each, to read it.
bool json_list(struct json *in, bool (*item)(void *context, struct json *in), void *context);

//
// Writing
//

void json_write_text(struct buf *out, struct text t);
void json_write_whole(struct buf *out, int64_t n);
void json_write_bool(struct buf *out, bool on);

// With as few digits as give the same number again. One that is not finite becomes null.
void json_write_number(struct buf *out, double n);
void json_write_float(struct buf *out, float n);
