// The waveform of the app: sines in each band, single samples at the edges of a column, and odd rates.

#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/waveform.h"

#define PI 3.14159265358979323846

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

// The columns are in memory of exactly their size, for the sanitizers.
static struct waveform_column *make(const float *x, size_t count, double rate, size_t columns)
{
	struct waveform_column *w = malloc(columns * sizeof(*w) + (columns == 0));

	CHECK(waveform_columns(count, rate) == columns);
	waveform_make(x, count, rate, w);
	return w;
}

static bool near(int a, double b)
{
	return fabs(a - b) <= 2;
}

static void test_bands(void)
{
	static const double freqs[3] = { 50, 700, 9000 };

	for (int band = 0; band < 3; band++) {
		float *x = malloc(48000 * sizeof(*x));
		struct waveform_column *w;

		for (int i = 0; i < 48000; i++)
			x[i] = (float)(0.4 * sin(2 * PI * freqs[band] * i / 48000));
		w = make(x, 48000, 48000, 150);
		// A column is shorter than a wave of 50 Hz, so look at three.
		for (int i = 100; i < 148; i += 3) {
			uint8_t peak[4] = { 0 };
			double mean[4] = { 0 };

			for (int j = i; j < i + 3; j++) {
				for (int k = 0; k < 4; k++) {
					peak[k] = w[j].peak[k] > peak[k] ? w[j].peak[k] : peak[k];
					mean[k] += w[j].mean[k] * w[j].mean[k] / 3.0;
				}
			}
			CHECK(near(peak[0], 102) && near((int)sqrt(mean[0]), 0.4 * sqrt(0.5) * 510));
			CHECK(peak[1 + band] > 90 && peak[1 + band] <= 104);
			CHECK(peak[1 + (band + 1) % 3] < 35 && peak[1 + (band + 2) % 3] < 35);
		}
		free(w);
		free(x);
	}
}

// Kept from the Rust code of the app.
static void test_edges(void)
{
	static const uint8_t want[3][8] = { { 255, 2, 38, 154, 37, 3, 10, 30 }, { 96, 1, 18, 172, 11, 1, 4, 20 }, { 64, 0, 2, 38, 128, 0, 3, 77 } };
	static const uint8_t late[2][8] = { { 255, 0, 2, 194, 22, 0, 0, 17 }, { 0, 0, 8, 105, 0, 0, 15, 211 } };
	float *x = calloc(589, sizeof(*x));
	struct waveform_column *w;

	x[0] = 1;
	x[293] = -0.75f;
	x[294] = 0.375f;
	x[588] = 0.25f;
	w = make(x, 589, 44100, 3);
	CHECK(memcmp(w, want, sizeof(want)) == 0);
	free(w);
	free(x);
	// 63 columns are 34230 samples, but by the division that sample is still in the 63rd.
	x = calloc(34232, sizeof(*x));
	x[34230] = 1;
	w = make(x, 34232, 81500, 64);
	CHECK(memcmp(w + 62, late, sizeof(late)) == 0);
	free(w);
	free(x);
}

static void test_odd(void)
{
	static const float loud[4] = { 3, -INFINITY, NAN, 0.5f };
	struct waveform_column *w;

	free(make(NULL, 0, 44100, 0));
	free(make(NULL, 0, 0, 0));
	CHECK(waveform_columns(100, 0) == 0 && waveform_columns(100, -1) == 0 && waveform_columns(100, NAN) == 0);
	waveform_make(loud, 4, 0, NULL);
	// Too loud, or no numbers at all.
	w = make(loud, 4, 44100, 1);
	CHECK(w[0].peak[0] == 255 && w[0].mean[0] == 255);
	free(w);
	// Fewer samples than columns.
	w = make(loud, 1, 50, 3);
	CHECK(w[0].peak[0] == 255 && w[1].peak[0] == 0 && w[2].mean[0] == 0);
	free(w);
}

int main(void)
{
	test_bands();
	test_edges();
	test_odd();
	printf("waveform: %s\n", failures ? "FAILED" : "ok");
	return failures != 0;
}
