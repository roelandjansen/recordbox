// The demo loops, and listening to a track from the list

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/demo.h"
#include "../src/preview.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static bool near(float a, double b)
{
	return fabs((double)a - b) < 1e-5;
}

static void check_demo(void)
{
	size_t count = 0;

	for (const struct demo_loop *d; (d = demo_loop(count)); count++) {
		const uint32_t rate = 11025;
		const size_t frames = demo_frames(d, rate);
		float *const a = malloc(frames * sizeof(*a));
		float *const b = malloc(frames * sizeof(*b));
		float peak = 0;
		double beat = 0;
		double between = 0;

		demo_make(d, rate, a);
		demo_make(d, rate, b);
		for (size_t i = 0; i < frames; i++)
			peak = fmaxf(peak, fabsf(a[i]));
		// A kick is louder than what comes before the next beat.
		for (size_t i = 0; i < rate / 20; i++) {
			beat += fabs((double)a[i]);
			between += fabs((double)a[(size_t)(60 / d->tempo * rate) - 1 - i]);
		}
		CHECK(memcmp(a, b, frames * sizeof(*a)) == 0 && near(peak, tanh(0.89)) && beat > 2 * between);
		CHECK(strlen(d->name) > 10 && a[frames - 1] == 0);
		free(a);
		free(b);
	}
	CHECK(count == 4);
}

static void check_preview(void)
{
	// (In memory of just that size, for the sanitizers.)
	float *const samples = malloc(2 * 1000 * sizeof(*samples));
	float *const out = malloc(4001 * sizeof(*out));
	struct preview p = { .samples = samples, .frames = 1000, .rate = 22050, .at = 100, .gain = 2, .playing = true };

	for (int i = 0; i < 1000; i++) {
		samples[2 * i] = (float)i / 1000;
		samples[2 * i + 1] = -(float)i / 1000;
	}
	preview_fill(&p, out, 400, 2, 44100);
	CHECK(p.at == 200 && near(out[0], 0.2) && near(out[1], -0.2) && near(out[2], 0.201));
	// The third and later channels are silent; one has the middle of left and right.
	p.at = 500;
	preview_fill(&p, out, 8, 4, 22050);
	CHECK(near(out[0], 1) && near(out[1], -1) && out[2] == 0 && out[3] == 0 && near(out[4], 1.002) && p.at == 502);
	preview_fill(&p, out, 4, 1, 22050);
	CHECK(near(out[0], 0) && p.at == 506);
	// Up to the end, also with a piece that is no whole frame; then silence.
	preview_fill(&p, out, 4001, 3, 44100);
	CHECK(!p.playing && p.at == 999 && out[4000] == 0 && out[3999] == 0);
	p.at = 3;
	preview_fill(&p, out, 16, 2, 44100);
	CHECK(out[0] == 0 && p.at == 3);
	p.playing = true;
	preview_fill(&p, out, 16, 0, 44100);
	preview_fill(&p, out, 0, 2, 44100);
	preview_fill(&p, out, 1, 2, 0);
	CHECK(p.playing && out[0] == 0);
	for (size_t frames = 0; frames < 2; frames++) {
		struct preview none = { .samples = samples, .frames = frames, .rate = 44100, .gain = 1, .playing = true };

		preview_fill(&none, out, 16, 2, 44100);
		CHECK(!none.playing && out[15] == 0);
	}
	free(samples);
	free(out);
}

int main(void)
{
	check_demo();
	check_preview();
	printf("%s (sounds)\n", failures ? "failed" : "ok");
	return failures != 0;
}
