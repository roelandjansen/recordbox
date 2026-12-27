// The steps are those of librosa's cqt() with hop_length 8820, 24 bins per octave and fmin 65: a filter
// for each band, in the frequency domain; the low octaves on a signal of half and a quarter of the rate.
// Then the logarithm of one more than the magnitude, without the last two columns.

#include "key_spectrum.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "fft.h"

#define PI 3.14159265358979323846

#define HOP 8820
#define OCTAVE 24
#define LOWEST 65.0
#define OCTAVES 5
#define ALL_BANDS (KEY_BANDS + 2 * KEY_MARGIN)

// The part of a filter that is left out, as its smallest numbers together.
#define LEFT_OUT 0.01f

void key_samples_free(struct key_samples *s)
{
	free(s->data);
	*s = (struct key_samples){ 0 };
}

void key_spectrum_free(struct key_spectrum *s)
{
	free(s->data);
	*s = (struct key_spectrum){ 0 };
}

//
// One channel at 44.1 kHz
//

#define CROSSINGS 6.0
#define ROLLOFF 0.99

// The resampler of torchaudio with its defaults: a sinc of 6 zero crossings with a Hann window. The
// rates are divided by what they have in common. `x` has nothing but silence before and after it.
static bool resample(const float *x, size_t len, size_t from, size_t to, struct key_samples *out)
{
	const double base = (double)(from < to ? from : to) * ROLLOFF;
	const size_t width = (size_t)ceil(CROSSINGS * (double)from / base);
	const size_t taps = 2 * width + from;
	float *row = malloc((2 * width + 1) * sizeof(*row));

	// Rounded up, without a product that can be too large.
	out->count = len / from * to + (len % from * to + from - 1) / from;
	out->data = calloc(out->count ? out->count : 1, sizeof(*out->data));
	if (!row || !out->data) {
		free(row);
		key_samples_free(out);
		return false;
	}
	for (size_t i = 0; i < to && i < out->count; i++) {
		// In single precision, as torchaudio has it.
		const double phase = (double)(-(float)i / (float)to);
		const size_t start = (size_t)floor(-phase * (double)from);
		const size_t end = start + 2 * width + 1 < taps ? start + 2 * width + 1 : taps;

		for (size_t j = start; j < end; j++) {
			const double at = (phase + ((double)j - (double)width) / (double)from) * base;
			const double t = at < -CROSSINGS ? -CROSSINGS : at > CROSSINGS ? CROSSINGS : at;
			const double w = cos(t * PI / CROSSINGS / 2);
			const double sinc = t == 0 ? 1 : sin(t * PI) / (t * PI);

			row[j - start] = (float)(sinc * (w * w * (base / (double)from)));
		}
		for (size_t at = i, block = 0; at < out->count; at += to, block++) {
			const size_t offset = block * from + start;
			const size_t skip = width > offset ? width - offset : 0;
			const size_t head = offset > width ? offset - width : 0;
			float sum = 0;

			for (size_t j = skip; j < end - start && head + j - skip < len; j++)
				sum += x[head + j - skip] * row[j];
			out->data[at] = sum;
		}
	}
	free(row);
	return true;
}

static float *mix(const float *samples, size_t count, unsigned channels)
{
	float *mono = malloc((count ? count : 1) * sizeof(*mono));

	if (!mono)
		return NULL;
	if (channels <= 1) {
		if (count)
			memcpy(mono, samples, count * sizeof(*mono));
		return mono;
	}
	for (size_t i = 0; i < count; i++) {
		float sum = 0;

		for (unsigned c = 0; c < channels; c++)
			sum += samples[i * channels + c];
		mono[i] = sum / (float)channels;
	}
	return mono;
}

bool key_mono(const float *samples, size_t count, unsigned channels, uint32_t rate, struct key_samples *out)
{
	float *mono = mix(samples, count, channels);
	uint32_t a = rate;
	uint32_t b = KEY_RATE;
	bool made;

	*out = (struct key_samples){ 0 };
	if (!mono)
		return false;
	if (rate == 0 || rate == KEY_RATE) {
		*out = (struct key_samples){ mono, count };
		return true;
	}
	while (b) {
		const uint32_t rest = a % b;

		a = b;
		b = rest;
	}
	made = resample(mono, count, rate / a, KEY_RATE / a, out);
	free(mono);
	return made;
}

//
// Half the rate, with a low-pass of 389 numbers: a sinc with a Kaiser window. The two constants make
// it the filter that librosa uses for this, the 2:1 filter of soxr with quality HQ, but for differences of the
// size of its rounding.
//

#define HALF_REACH 194
#define HALF_TAPS (2 * HALF_REACH + 1)
#define HALF_CUTOFF 0.239217956986
#define HALF_BETA 12.9738178928

// The transform it is done with, and how many samples that gives each time.
#define HALF_FFT 4096
#define HALF_STEP (HALF_FFT - 2 * HALF_REACH)

static double bessel_i0(double x)
{
	const double q = x * x / 4;
	double sum = 1;
	double term = 1;

	for (double k = 1; term >= sum * 1e-17; k++) {
		term *= q / (k * k);
		sum += term;
	}
	return sum;
}

struct half_filter {
	struct fft fft;
	float re[HALF_FFT];
	float im[HALF_FFT];
};

static bool half_filter_init(struct half_filter *f)
{
	double taps[HALF_TAPS];
	double sum = 0;
	float in[HALF_FFT] = { 0 };
	const float zero[HALF_FFT] = { 0 };

	if (!fft_init(&f->fft, HALF_FFT))
		return false;
	for (int i = 0; i < HALF_TAPS; i++) {
		const double r = 2.0 * i / (HALF_TAPS - 1) - 1;
		const double window = bessel_i0(HALF_BETA * sqrt(fmax(1 - r * r, 0))) / bessel_i0(HALF_BETA);
		const double a = 2 * HALF_CUTOFF * (i - HALF_REACH);

		taps[i] = 2 * HALF_CUTOFF * (a == 0 ? 1 : sin(PI * a) / (PI * a)) * window;
		sum += taps[i];
	}
	for (int i = 0; i < HALF_TAPS; i++)
		in[i] = (float)(taps[i] / sum);
	fft_run(&f->fft, in, zero, f->re, f->im);
	// What is not done by the inverse transform goes in here.
	for (size_t i = 0; i < HALF_FFT; i++) {
		f->re[i] = f->re[i] / HALF_FFT;
		f->im[i] = -f->im[i] / HALF_FFT;
	}
	return true;
}

// HALF_FFT samples from `from` on, of the signal with HALF_REACH zeros before it.
static void half_input(const float *x, size_t len, size_t from, float *out)
{
	for (size_t i = 0; i < HALF_FFT; i++) {
		const size_t at = from + i;

		out[i] = at >= HALF_REACH && at - HALF_REACH < len ? x[at - HALF_REACH] : 0;
	}
}

// `out` gets half of `len` samples, rounded up. It can be `x`: two blocks are read before they are
// written, and what is written stays behind what is still to be read.
static bool halve(const struct half_filter *f, const float *x, size_t len, float *out)
{
	const size_t full = (len + 1) / 2 * 2;
	const double scale = sqrt(0.5);
	float (*work)[HALF_FFT] = malloc(4 * sizeof(*work));

	if (!work)
		return false;
	for (size_t from = 0; from < full; from += 2 * HALF_STEP) {
		half_input(x, len, from, work[0]);
		half_input(x, len, from + HALF_STEP, work[1]);
		// One block is the real part and the other the imaginary: the filter keeps them apart.
		fft_run(&f->fft, work[0], work[1], work[2], work[3]);
		for (size_t i = 0; i < HALF_FFT; i++) {
			const float re = work[2][i];
			const float im = work[3][i];

			work[2][i] = re * f->re[i] - im * f->im[i];
			work[3][i] = re * f->im[i] + im * f->re[i];
		}
		fft_run(&f->fft, work[3], work[2], work[1], work[0]);
		for (size_t block = 0; block < 2; block++) {
			for (size_t i = 0; i < HALF_STEP && from + block * HALF_STEP + i < full; i += 2)
				out[(from + block * HALF_STEP + i) / 2] = (float)((double)work[block][i] / scale);
		}
	}
	free(work);
	return true;
}

//
// The filters of the bands
//

struct band {
	uint32_t *at;			// which numbers of the transform
	float *re;
	float *im;
	size_t count;
	double scale;			// 1 / sqrt(length of the filter at 44.1 kHz)
};

// Bands that are made from the same frames.
struct group {
	int halvings;			// of the rate
	size_t hop;
	size_t size;			// of a frame
	size_t first;			// band, counted in the wide spectrum
	size_t count;
	bool extra;				// only in the wide spectrum
	struct fft fft;			// of half the size
};

#define GROUPS (OCTAVES + 2)

struct key_filters {
	struct half_filter half;
	struct group groups[GROUPS];
	struct band bands[ALL_BANDS];
};

static double frequency(int band)
{
	// Octave by octave, as librosa has it.
	const int octave = band >= 0 ? band / OCTAVE : 0;

	return ldexp(pow(2, (double)(band - octave * OCTAVE) / OCTAVE), octave) * LOWEST;
}

// The bandwidth of filter `i` of a list, as a part of its frequency.
static double bandwidth(const double *freq, size_t count, size_t i)
{
	const size_t a = i ? i - 1 : 0;
	const size_t b = i + 1 < count ? i + 1 : i;
	const double per_octave = (double)(b - a) / (log2(freq[b]) - log2(freq[a]));
	const double r = pow(2, 2 / per_octave);

	return (r - 1) / (r + 1);
}

// The sum of numpy: in halves, and 8 sums next to each other for up to 128 numbers.
static float pairwise_sum(const float *v, size_t count)
{
	float r[8];
	float sum = 0;
	size_t i = 0;

	if (count > 128) {
		const size_t half = count / 2 - count / 2 % 8;

		return pairwise_sum(v, half) + pairwise_sum(v + half, count - half);
	}
	if (count >= 8) {
		memcpy(r, v, sizeof(r));
		for (i = 8; i + 8 <= count; i += 8) {
			for (size_t k = 0; k < 8; k++)
				r[k] += v[i + k];
		}
		sum = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
	}
	for (; i < count; i++)
		sum += v[i];
	return sum;
}

static int by_size(const void *a, const void *b)
{
	const float x = *(const float *)a;
	const float y = *(const float *)b;

	return (x > y) - (x < y);
}

// The magnitude below which numbers are left out.
static float threshold(const float *sizes, float *sorted, size_t count)
{
	const float total = pairwise_sum(sizes, count);
	float sum = 0;

	memcpy(sorted, sizes, count * sizeof(*sorted));
	qsort(sorted, count, sizeof(*sorted), by_size);
	for (size_t i = 0; i < count; i++) {
		sum += sorted[i] / total;
		if (sum >= LEFT_OUT)
			return sorted[i];
	}
	return sorted[0];
}

// A filter: a wave of `length` samples with a Hann window, transformed. `work` has 6 times the size of a frame.
static bool make_band(struct band *b, const struct fft *fft, double freq, double length, double rate, float *work)
{
	const size_t size = fft->size;
	const size_t half = size / 2 + 1;
	const double first = floor(-length / 2);
	const size_t count = (size_t)(floor(length / 2) - first);
	const size_t pad = (size - count) / 2;
	const double weight = length / (double)size;
	const double rescale = sqrt(KEY_RATE / rate);
	float *in_re = work;
	float *in_im = work + size;
	float *re = work + 2 * size;
	float *im = work + 3 * size;
	float *sizes = work + 4 * size;
	double norm = 0;
	float least;

	memset(work, 0, 2 * size * sizeof(*work));
	for (int pass = 0; pass < 2; pass++) {
		for (size_t i = 0; i < count; i++) {
			const double angle = (first + (double)i) * 2 * PI * freq / rate;
			const double window = 0.5 - 0.5 * cos(2 * PI * (double)i / (double)count);
			const double x = cos(angle) * window;
			const double y = sin(angle) * window;

			if (pass == 0) {
				norm += hypot(x, y);
			} else {
				in_re[pad + i] = (float)((double)(float)(x / norm) * weight);
				in_im[pad + i] = (float)((double)(float)(y / norm) * weight);
			}
		}
	}
	fft_run(fft, in_re, in_im, re, im);
	for (size_t i = 0; i < half; i++)
		sizes[i] = hypotf(re[i], im[i]);
	least = threshold(sizes, work + 5 * size, half);
	for (size_t i = 0; i < half; i++)
		b->count += sizes[i] >= least;
	b->at = malloc((b->count + 1) * sizeof(*b->at));
	b->re = malloc((b->count + 1) * sizeof(*b->re));
	b->im = malloc((b->count + 1) * sizeof(*b->im));
	if (!b->at || !b->re || !b->im)
		return false;
	for (size_t i = 0, n = 0; i < half; i++) {
		if (sizes[i] < least)
			continue;
		b->at[n] = (uint32_t)i;
		b->re[n] = (float)((double)re[i] * rescale);
		b->im[n++] = (float)((double)im[i] * rescale);
	}
	return true;
}

// The bands of one group. `freq` and `width` are those of its bands.
static bool make_group(struct key_filters *f, struct group *g, const double *freq, const double *width)
{
	const double rate = KEY_RATE / (double)(1 << g->halvings);
	double longest = 0;
	struct fft fft;
	float *work = NULL;
	bool made;

	for (size_t i = 0; i < g->count; i++)
		longest = fmax(longest, 1 / width[i] * rate / freq[i]);
	g->hop = HOP >> g->halvings;
	g->size = (size_t)1 << (int)ceil(log2(longest));
	made = fft_init(&fft, g->size) && fft_init(&g->fft, g->size / 2) && (work = malloc(6 * g->size * sizeof(*work)));
	for (size_t i = 0; made && i < g->count; i++) {
		struct band *b = &f->bands[g->first + i];

		b->scale = 1 / sqrt(1 / width[i] * KEY_RATE / freq[i]);
		made = make_band(b, &fft, freq[i], 1 / width[i] * rate / freq[i], rate, work);
	}
	free(work);
	fft_free(&fft);
	return made;
}

static bool make_filters(struct key_filters *f)
{
	double freq[KEY_BANDS];
	double width[KEY_BANDS];
	int halvings = 0;

	if (!half_filter_init(&f->half))
		return false;
	for (int i = 0; i < KEY_BANDS; i++)
		freq[i] = frequency(i);
	for (size_t i = 0; i < KEY_BANDS; i++)
		width[i] = bandwidth(freq, KEY_BANDS, i);
	// The highest octave first; the lowest has fewer bands.
	for (int i = 0; i < OCTAVES; i++) {
		const int end = KEY_BANDS - OCTAVE * i;
		const int first = end > OCTAVE ? end - OCTAVE : 0;
		struct group *g = &f->groups[i];

		g->halvings = halvings;
		g->first = (size_t)(first + KEY_MARGIN);
		g->count = (size_t)(end - first);
		if (!make_group(f, g, freq + first, width + first))
			return false;
		// A lower rate where the hop can be halved, and the next octave is well below it.
		if (first > 0 && (HOP >> halvings) % 2 == 0 && freq[first - 1] <= KEY_RATE / (double)(1 << halvings) / 5)
			halvings++;
	}
	// The margins of the wide spectrum: the low one at a quarter of the rate.
	for (int i = 0; i < 2; i++) {
		struct group *g = &f->groups[OCTAVES + i];

		for (int j = 0; j < KEY_MARGIN; j++)
			freq[j] = LOWEST * pow(2, (double)(i ? KEY_BANDS + j : j - KEY_MARGIN) / OCTAVE);
		for (size_t j = 0; j < KEY_MARGIN; j++)
			width[j] = bandwidth(freq, KEY_MARGIN, j);
		g->halvings = i ? 0 : 2;
		g->first = i ? KEY_BANDS + KEY_MARGIN : 0;
		g->count = KEY_MARGIN;
		g->extra = true;
		if (!make_group(f, g, freq, width))
			return false;
	}
	return true;
}

struct key_filters *key_filters_new(void)
{
	struct key_filters *f = calloc(1, sizeof(*f));

	if (f && !make_filters(f)) {
		key_filters_free(f);
		return NULL;
	}
	return f;
}

void key_filters_free(struct key_filters *f)
{
	if (!f)
		return;
	fft_free(&f->half.fft);
	for (size_t i = 0; i < GROUPS; i++)
		fft_free(&f->groups[i].fft);
	for (size_t i = 0; i < ALL_BANDS; i++) {
		free(f->bands[i].at);
		free(f->bands[i].re);
		free(f->bands[i].im);
	}
	free(f);
}

//
// The spectrum
//

// The rows of a group's bands. A frame of real numbers goes through a transform of half its size: the even ones as
// real parts, the odd ones as imaginary.
static bool run_group(const struct key_filters *f, const struct group *g, const float *x, size_t len, size_t margin, struct key_spectrum *out)
{
	const size_t half = g->size / 2;
	float *z = malloc(4 * half * sizeof(*z));
	double *turn = malloc(2 * (half + 1) * sizeof(*turn));
	double *re = malloc(2 * (half + 1) * sizeof(*re));
	double *im = re + half + 1;
	bool *used = calloc(half + 1, sizeof(*used));
	const bool made = z && turn && re && used;

	for (size_t i = 0; made && i < g->count; i++) {
		const struct band *b = &f->bands[g->first + i];

		for (size_t j = 0; j < b->count; j++)
			used[b->at[j]] = true;
	}
	for (size_t k = 0; made && k <= half; k++) {
		const double angle = -2 * PI * (double)k / (double)g->size;

		turn[2 * k] = cos(angle);
		turn[2 * k + 1] = sin(angle);
	}
	for (size_t t = 0; made && t < out->frames; t++) {
		const float *zr = z + 2 * half;
		const float *zi = z + 3 * half;

		// The middle of the frame is at t * hop; there is silence around the signal.
		for (size_t i = 0; i < g->size; i++) {
			const size_t at = t * g->hop + i;

			z[i / 2 + (i % 2 ? half : 0)] = at >= half && at - half < len ? x[at - half] : 0;
		}
		fft_run(&g->fft, z, z + half, z + 2 * half, z + 3 * half);
		for (size_t k = 0; k <= half; k++) {
			const size_t a = k % half;
			const size_t b = (half - a) % half;
			double er, ei, or, oi;

			if (!used[k])
				continue;
			er = ((double)zr[a] + (double)zr[b]) * 0.5;
			ei = ((double)zi[a] - (double)zi[b]) * 0.5;
			or = ((double)zi[a] + (double)zi[b]) * 0.5;
			oi = ((double)zr[b] - (double)zr[a]) * 0.5;
			re[k] = er + (turn[2 * k] * or - turn[2 * k + 1] * oi);
			im[k] = ei + (turn[2 * k] * oi + turn[2 * k + 1] * or);
		}
		for (size_t i = 0; i < g->count; i++) {
			const struct band *b = &f->bands[g->first + i];
			double r = 0;
			double j = 0;

			for (size_t n = 0; n < b->count; n++) {
				const double br = b->re[n];
				const double bi = b->im[n];

				r += br * re[b->at[n]] - bi * im[b->at[n]];
				j += br * im[b->at[n]] + bi * re[b->at[n]];
			}
			out->data[(g->first + i - margin) * out->frames + t] = log1pf((float)(hypot(r, j) * b->scale));
		}
	}
	free(z);
	free(turn);
	free(re);
	free(used);
	return made;
}

// `work` is NULL, or the same as `x`, which is then written over.
static bool spectrum(const struct key_filters *f, const float *x, float *work, size_t len, bool wide, struct key_spectrum *out)
{
	const size_t frames = 1 + len / HOP;
	const size_t margin = wide ? 0 : KEY_MARGIN;
	float *own = NULL;
	bool made = true;

	*out = (struct key_spectrum){ .bands = wide ? ALL_BANDS : KEY_BANDS };
	if (frames < 3)
		return false;
	out->frames = frames - 2;
	out->data = calloc(out->bands * out->frames, sizeof(*out->data));
	made = out->data != NULL;
	for (int halvings = 0; made && halvings <= 2; halvings++) {
		if (halvings > 0) {
			if (!work)
				work = own = malloc((len / 2 + 1) * sizeof(*own));
			made = work && halve(&f->half, x, len, work);
			x = work;
			len = (len + 1) / 2;
		}
		for (size_t i = 0; made && i < GROUPS; i++) {
			if (f->groups[i].halvings == halvings && (wide || !f->groups[i].extra))
				made = run_group(f, &f->groups[i], x, len, margin, out);
		}
	}
	free(own);
	if (!made)
		key_spectrum_free(out);
	return made;
}

bool key_spectrum(const struct key_filters *f, const float *mono, size_t count, bool wide, struct key_spectrum *out)
{
	return spectrum(f, mono, NULL, count, wide, out);
}

bool key_spectrum_from(const struct key_filters *f, struct key_samples *mono, bool wide, struct key_spectrum *out)
{
	return spectrum(f, mono->data, mono->data, mono->count, wide, out);
}
