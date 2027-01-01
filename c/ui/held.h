#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// Which keys are held, and which ones only repeat because they are. Keys are numbers below HELD_MOST, whatever they stand
// for. One struct held is for one window.
//

#define HELD_MOST 256

#define HELD_SHIFT 1u
#define HELD_CTRL 2u
#define HELD_ALT 4u

struct key_event {
	uint32_t key;
	bool pressed;
	bool again;			// filled in: it was held already
};

struct held {
	uint64_t bits[HELD_MOST / 64];
};

// What happened since the last picture, in that order.
void held_begin(struct held *k, struct key_event *events, size_t count);

bool held_now(const struct held *k, uint32_t key);

// Is it what a command with `wanted` asks for? Shift and Alt may be held as well, as some signs need them; Ctrl not.
bool held_match(uint32_t with, uint32_t wanted);
