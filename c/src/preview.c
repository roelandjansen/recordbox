#include "preview.h"

#include <string.h>

void preview_fill(struct preview *p, float *out, size_t len, size_t channels, uint32_t rate)
{
	const double step = (double)p->rate / (double)(rate ? rate : 1);

	if (!len)
		return;
	memset(out, 0, len * sizeof(*out));
	if (!p->playing || !channels)
		return;
	if (!(p->at >= 0))
		p->at = 0;
	for (; len; out += channels, len -= channels) {
		const float *s;
		size_t i;
		float part;
		float left;
		float right;

		if (p->frames < 2 || p->at >= (double)(p->frames - 1)) {
			p->playing = false;
			return;
		}
		i = (size_t)p->at;
		part = (float)(p->at - (double)i);
		s = p->samples + 2 * i;
		left = s[0] * (1 - part) + s[2] * part;
		right = s[1] * (1 - part) + s[3] * part;
		if (channels > len)
			channels = len;
		if (channels == 1) {
			out[0] = 0.5f * (left + right) * p->gain;
		} else {
			out[0] = left * p->gain;
			out[1] = right * p->gain;
		}
		p->at += step;
	}
}
