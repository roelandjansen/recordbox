#include "demo.h"

#include <math.h>
#include <string.h>

#define TAU (2.0 * 3.14159265358979323846)

static const struct demo_loop loops[] = {
	{ .name = "Demo Loop 1 - Night Drive", .tempo = 124, .root = 9, .minor = true, .bars = 24 },
	{ .name = "Demo Loop 2 - Warehouse", .tempo = 128, .root = 0, .minor = true, .bars = 24 },
	{ .name = "Demo Loop 3 - Sunrise", .tempo = 120, .root = 7, .minor = false, .bars = 20 },
	{ .name = "Demo Loop 4 - Breaks", .tempo = 132, .root = 2, .minor = true, .breaks = true, .bars = 24 },
};

const struct demo_loop *demo_loop(size_t number)
{
	return number < sizeof(loops) / sizeof(loops[0]) ? &loops[number] : NULL;
}

static double beat_of(const struct demo_loop *d)
{
	return 60 / d->tempo;
}

size_t demo_frames(const struct demo_loop *d, uint32_t rate)
{
	return (size_t)(((double)d->bars * 4 * beat_of(d) + 1) * (double)rate);
}

struct sound {
	float *out;
	size_t frames;
	double rate;
	uint32_t seed;				// of the noise
};

static float noise(struct sound *s)
{
	s->seed ^= s->seed << 13;
	s->seed ^= s->seed >> 17;
	s->seed ^= s->seed << 5;
	return (float)s->seed / (float)UINT32_MAX * 2 - 1;
}

static void add(struct sound *s, size_t at, float v)
{
	if (at < s->frames)
		s->out[at] += v;
}

static size_t frame_at(const struct sound *s, double seconds)
{
	return (size_t)(seconds * s->rate);
}

static double note(int midi)
{
	return 440 * pow(2, ((double)midi - 69) / 12);
}

static void add_kick(struct sound *s, double when, double loud)
{
	const size_t from = frame_at(s, when);

	for (size_t i = 0; i < frame_at(s, 0.25); i++) {
		const double t = (double)i / s->rate;
		// (Its tone falls from 140 to 50.)
		const double turn = TAU * (50 * t + 90.0 / 30 * (1 - exp(-t * 30)));

		add(s, from + i, (float)(loud * 0.8 * exp(-t * 9) * sin(turn)));
	}
}

static void add_noise(struct sound *s, double when, double takes, double fall, float loud)
{
	const size_t from = frame_at(s, when);

	for (size_t i = 0; i < frame_at(s, takes); i++)
		add(s, from + i, noise(s) * loud * (float)exp(-(double)i / (fall * s->rate)));
}

static void add_bass(struct sound *s, double when, double takes, double tone)
{
	const size_t from = frame_at(s, when);
	const size_t count = (size_t)(takes * s->rate * 0.9);

	for (size_t i = 0; i < count; i++) {
		const double t = (double)i / s->rate;
		const double v = sin(TAU * tone * t) * 0.5 + sin(2 * TAU * tone * t) * 0.15;

		add(s, from + i, (float)(v * exp(-t * 6) * 0.35));
	}
}

static void add_pad(struct sound *s, double when, double takes, double tone, int voice)
{
	const size_t from = frame_at(s, when);

	for (size_t i = 0; i < frame_at(s, takes); i++) {
		const double t = (double)i / s->rate;
		const double loud = fmin(t * 8, 1) * fmax(1 - t / takes, 0);

		add(s, from + i, (float)(sin(TAU * tone * t + voice) * 0.06 * loud));
	}
}

void demo_make(const struct demo_loop *d, uint32_t rate, float *out)
{
	static const int minor_way[] = { 0, 5, 0, 7 };
	static const int major_way[] = { 0, 5, 7, 0 };
	const int chord[] = { 0, d->minor ? 3 : 4, 7 };
	struct sound s = { .out = out, .frames = demo_frames(d, rate), .rate = (double)rate, .seed = 12345 + (uint32_t)d->root };
	const double beat = beat_of(d);
	float peak = 1e-6f;

	memset(out, 0, s.frames * sizeof(*out));
	for (size_t k = 0; k < d->bars * 4; k++) {
		const size_t bar = k / 4;
		const double when = (double)k * beat;
		const int root = 36 + d->root + (d->minor ? minor_way : major_way)[bar % 4];
		// The second half of the second eight bars
		const bool quiet = bar / 8 == 1 && d->bars > 16 && bar % 8 >= 4;

		if (!quiet || (d->breaks && k % 4 != 1))
			add_kick(&s, when, k % 4 == 0 ? 1 : 0.85);
		add_noise(&s, when + beat / 2, 0.04, 0.008, 0.18f);
		if (k % 2 == 1 && !quiet)
			add_noise(&s, when, 0.12, 0.03, 0.22f);
		for (int i = 1; i < 4; i++)
			add_bass(&s, when + (double)i * beat / 4, beat / 4, note(root));
		for (int i = 0; i < 3 && k % 4 == 0; i++)
			add_pad(&s, when, 4 * beat, note(root + 24 + chord[i]), i);
	}
	for (size_t i = 0; i < s.frames; i++)
		peak = fmaxf(peak, fabsf(out[i]));
	for (size_t i = 0; i < s.frames; i++)
		out[i] = tanhf(out[i] / peak * 0.89f);
}
