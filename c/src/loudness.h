#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// How loud music is as a whole: the integrated loudness of EBU R128 (ITU-R BS.1770), for two channels.
//

struct loudness;

// NULL without memory.
struct loudness *loudness_new(uint32_t rate);
void loudness_free(struct loudness *l);

// Adds music, `frames` samples for each channel, interleaved. It can be given in pieces of any size. False without memory.
bool loudness_feed(struct loudness *l, const float *samples, size_t frames);

// In LUFS. Minus infinity for silence, and for less than 0.4 s.
double loudness_level(const struct loudness *l);

// The largest sample of both channels, without its sign.
float loudness_peak(const struct loudness *l);
