#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// The code that tells files apart: SHA-256, as sha256sum has it
//

#define HASH_LEN 32

struct hash {
	uint32_t state[8];
	uint64_t len;
	uint8_t rest[64];		// what does not fill a block yet
};

void hash_start(struct hash *h);
void hash_add(struct hash *h, const void *data, size_t len);
void hash_end(struct hash *h, uint8_t code[HASH_LEN]);

// Of a whole file. When false, the reason is in errno.
bool hash_file(const char *path, uint8_t code[HASH_LEN]);
