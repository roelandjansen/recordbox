#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "text.h"

//
// The numbers in a file of torch.save(model.state_dict()): a zip file with a pickle, and a file for each list of
// numbers. Only what such a file needs is read; nothing in it is run.
//

struct tensor {
	struct text name;
	size_t shape[4];
	size_t rank;
	const uint8_t *data;	// floats of 4 bytes, little-endian
	size_t count;
};

struct tensors {
	struct tensor *list;
	size_t count;
};

// The names and the numbers are in `file`. Tensors of other types are left out. On an error `why` tells what
// is wrong. The struct can be freed in any case.
bool tensors_read(const uint8_t *file, size_t len, struct tensors *out, const char **why);
void tensors_free(struct tensors *t);

// NULL when there is none of this name.
const struct tensor *tensors_find(const struct tensors *t, struct text name);
