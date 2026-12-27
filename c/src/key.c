#include "key.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "bytes.h"
#include "key_model.h"

//
// The network: nine convolutions, with the largest of 2 x 2 taken after three of them, and then the mean
//

#define LAYERS 9

struct layer {
	size_t in;
	size_t out;
	size_t size;			// of a filter, in both directions
	float *weights;			// [out][in][size][size]
	float *bias;
};

struct key_detector {
	struct layer layers[LAYERS];
	struct key_filters *filters;
};

const struct key_filters *key_detector_filters(const struct key_detector *d)
{
	return d->filters;
}

static float get_float(const uint8_t *p)
{
	const uint32_t bits = get_le32(p);
	float v;

	memcpy(&v, &bits, sizeof(v));
	return v;
}

static const struct tensor *find(const struct tensors *t, size_t layer, const char *what)
{
	char name[40] = "conv0.";

	name[4] = (char)('1' + layer);
	strcat(name, what);
	return tensors_find(t, (struct text){ name, strlen(name) });
}

// Takes a convolution together with the normalisation after it.
static const char *read_layer(struct layer *l, const struct tensors *t, size_t i)
{
	const struct tensor *weights = find(t, i, "conv.weight");
	const struct tensor *scale = find(t, i, "bn.weight");
	const struct tensor *bias = find(t, i, "bn.bias");
	const struct tensor *mean = find(t, i, "bn.running_mean");
	const struct tensor *var = find(t, i, "bn.running_var");
	size_t each;

	if (!weights || !scale || !bias || !mean || !var)
		return "a part of the network is missing";
	if (weights->rank != 4 || weights->shape[2] != weights->shape[3])
		return "not the network for keys";
	*l = (struct layer){ .in = weights->shape[1], .out = weights->shape[0], .size = weights->shape[2] };
	if (scale->count != l->out || bias->count != l->out || mean->count != l->out || var->count != l->out)
		return "not the network for keys";
	each = weights->count / l->out;
	l->weights = malloc(weights->count * sizeof(*l->weights));
	l->bias = malloc(l->out * sizeof(*l->bias));
	if (!l->weights || !l->bias)
		return "no memory";
	for (size_t o = 0; o < l->out; o++) {
		const double s = (double)get_float(scale->data + 4 * o) / sqrt((double)get_float(var->data + 4 * o) + 1e-5);

		for (size_t j = 0; j < each; j++)
			l->weights[o * each + j] = (float)((double)get_float(weights->data + 4 * (o * each + j)) * s);
		l->bias[o] = (float)((double)get_float(bias->data + 4 * o) - (double)get_float(mean->data + 4 * o) * s);
	}
	return NULL;
}

static const char *read_network(struct key_detector *d, const uint8_t *model, size_t len)
{
	// Channels in and out, in the number that the first layer makes, and the size.
	static const size_t shapes[LAYERS][3] = { { 0, 1, 5 }, { 1, 1, 3 }, { 1, 2, 3 }, { 2, 2, 3 }, { 2, 4, 3 }, { 4, 4, 3 }, { 4, 8, 3 }, { 8, 8, 3 }, { 8, 0, 1 } };
	struct tensors t;
	const char *why;

	if (tensors_read(model, len, &t, &why)) {
		for (size_t i = 0; !why && i < LAYERS; i++)
			why = read_layer(&d->layers[i], &t, i);
	}
	tensors_free(&t);
	for (size_t i = 0; !why && i < LAYERS; i++) {
		const size_t in = i == 0 ? 1 : shapes[i][0] * d->layers[0].out;
		const size_t out = i == LAYERS - 1 ? KEYS : shapes[i][1] * d->layers[0].out;

		if (d->layers[i].in != in || d->layers[i].out != out || d->layers[i].size != shapes[i][2])
			why = "not the network for keys";
	}
	return why;
}

struct key_detector *key_detector_new(const uint8_t *model, size_t len, struct buf *error)
{
	struct key_detector *d = calloc(1, sizeof(*d));
	const char *why = d ? read_network(d, model, len) : "no memory";

	if (!why) {
		d->filters = key_filters_new();
		if (d->filters)
			return d;
		why = "no memory";
	}
	if (error)
		buf_add(error, why, strlen(why));
	key_detector_free(d);
	return NULL;
}

void key_detector_free(struct key_detector *d)
{
	if (!d)
		return;
	for (size_t i = 0; i < LAYERS; i++) {
		free(d->layers[i].weights);
		free(d->layers[i].bias);
	}
	key_filters_free(d->filters);
	free(d);
}

// Adds a row of a filter to a row of the result. `x` begins size / 2 before the first column. The products are added
// one by one, from left to right: the order is a part of the result.
static void add_row(float *restrict sum, const float *restrict x, const float *restrict w, size_t size, size_t count)
{
	if (size == 3) {
		const float a = w[0];
		const float b = w[1];
		const float c = w[2];

		for (size_t i = 0; i < count; i++)
			sum[i] = sum[i] + a * x[i] + b * x[i + 1] + c * x[i + 2];
		return;
	}
	for (size_t k = 0; k < size; k++) {
		const float a = w[k];

		for (size_t i = 0; i < count; i++)
			sum[i] += a * x[i + k];
	}
}

static float elu(float v)
{
	return v > 0 ? v : expm1f(v);
}

static float larger(float a, float b)
{
	return a > b ? a : b;
}

// The input has size / 2 zeros at both ends of a row. The next layer has `next` of them; `pool` takes the largest of each 2 x 2.
static float *run_layer(const struct layer *l, const float *x, size_t rows, size_t columns, bool pool, size_t next)
{
	const size_t edge = l->size / 2;
	const size_t stride = columns + 2 * edge;
	const size_t step = pool ? 2 : 1;
	const size_t out_rows = rows / step;
	const size_t out_columns = columns / step;
	const size_t out_stride = out_columns + 2 * next;
	float *out = calloc(l->out * out_rows * out_stride + 1, sizeof(*out));
	float *sums = malloc((2 * columns + 1) * sizeof(*sums));

	if (!out || !sums) {
		free(out);
		free(sums);
		return NULL;
	}
	for (size_t o = 0; o < l->out; o++) {
		const float *weights = l->weights + o * l->in * l->size * l->size;

		for (size_t row = 0; row < out_rows; row++) {
			float *to = out + (o * out_rows + row) * out_stride + next;

			memset(sums, 0, 2 * columns * sizeof(*sums));
			for (size_t s = 0; s < step; s++) {
				const size_t y = row * step + s;

				for (size_t c = 0; c < l->in; c++) {
					for (size_t k = 0; k < l->size; k++) {
						// Above and below there are zeros too.
						if (y + k >= edge && y + k - edge < rows)
							add_row(sums + s * columns, x + (c * rows + y + k - edge) * stride, weights + (c * l->size + k) * l->size, l->size, columns);
					}
				}
			}
			for (size_t i = 0; i < out_columns; i++) {
				const float *a = sums + i * step;
				const float v = pool ? larger(larger(a[0], a[1]), larger(a[columns], a[columns + 1])) : a[0];

				to[i] = elu(v + l->bias[o]);
			}
		}
	}
	free(sums);
	return out;
}

// Runs all layers. `x` has the edge that the first wants, and is freed. The result is [KEYS][rows][columns].
static float *run_network(const struct key_detector *d, float *x, size_t *rows, size_t *columns)
{
	for (size_t i = 0; x && i < LAYERS; i++) {
		const bool pool = i == 1 || i == 3 || i == 5;
		float *y = run_layer(&d->layers[i], x, *rows, *columns, pool, i + 1 < LAYERS ? d->layers[i + 1].size / 2 : 0);

		free(x);
		x = y;
		if (pool) {
			*rows /= 2;
			*columns /= 2;
		}
	}
	return x;
}

// A long track is done in pieces with more around them than the network can see, which is 38 frames: the result is
// that of the whole track.
#define PIECE 2048
#define AROUND 64

bool key_likelihoods(const struct key_detector *d, const float *spectrum, size_t frames, double out[KEYS])
{
	const size_t end = frames / 8 * 8;
	const size_t edge = d->layers[0].size / 2;
	double most = -INFINITY;
	double total = 0;
	size_t count = 0;

	for (size_t k = 0; k < KEYS; k++)
		out[k] = 0;
	if (end == 0)
		return false;
	for (size_t from = 0; from < end; from += PIECE) {
		const size_t to = from + PIECE < end ? from + PIECE : end;
		const size_t first = from > AROUND ? from - AROUND : 0;
		const size_t last = to + AROUND < frames ? to + AROUND : frames;
		size_t rows = KEY_BANDS;
		size_t columns = last - first;
		const size_t stride = columns + 2 * edge;
		float *x = calloc(rows * stride, sizeof(*x));

		for (size_t i = 0; x && i < rows; i++)
			memcpy(x + i * stride + edge, spectrum + i * frames + first, columns * sizeof(*x));
		x = run_network(d, x, &rows, &columns);
		if (!x)
			return false;
		for (size_t j = from / 8 - first / 8; j < columns && first / 8 + j < to / 8; j++) {
			for (size_t k = 0; k < KEYS; k++) {
				for (size_t y = 0; y < rows; y++)
					out[k] += (double)x[(k * rows + y) * columns + j];
			}
			count += rows;
		}
		free(x);
	}
	if (count == 0)
		return false;
	for (size_t k = 0; k < KEYS; k++) {
		out[k] /= (double)count;
		most = fmax(most, out[k]);
	}
	for (size_t k = 0; k < KEYS; k++) {
		out[k] = exp(out[k] - most);
		total += out[k];
	}
	for (size_t k = 0; k < KEYS; k++)
		out[k] /= total;
	return true;
}

//
// The answer
//

static int32_t best(const double likely[KEYS])
{
	int32_t k = 0;

	for (int32_t i = 1; i < KEYS; i++) {
		if (likely[i] > likely[k])
			k = i;
	}
	return k;
}

// The key some semitones higher. One semitone is seven steps on the circle that the numbers follow.
static size_t higher(size_t key, int semitones)
{
	return key / 12 * 12 + (key % 12 + (size_t)(7 * (semitones + 12))) % 12;
}

// Takes other parts of the wide spectrum, as if the track were higher or lower, and adds up the likelihoods of the keys
// it then has.
static bool detect_shifted(const struct key_detector *d, const struct key_spectrum *s, struct key_answer *out)
{
	const size_t count = KEY_BANDS * s->frames;
	float *shifted = malloc((count + 1) * sizeof(*shifted));
	double total[KEYS] = { 0 };
	bool made = shifted != NULL;

	for (int shift = -5; made && shift <= 6; shift++) {
		// A higher track has what was lower: two bands to a semitone.
		const float *from = s->data + (size_t)(KEY_MARGIN - 2 * shift) * s->frames;
		const float scale = powf(2, -(float)shift / 24);
		double likely[KEYS];

		// The filters of lower bands are longer, and their magnitudes were divided by the root of that.
		for (size_t i = 0; shift != 0 && i < count; i++)
			shifted[i] = log1pf(expm1f(from[i]) * scale);
		made = key_likelihoods(d, shift ? shifted : from, s->frames, likely);
		for (size_t k = 0; made && k < KEYS; k++) {
			made = isfinite(likely[k]);
			total[k] += likely[higher(k, shift)];
		}
		if (made && shift == 0) {
			out->key = best(likely);
			out->sure = (float)likely[out->key];
		}
	}
	free(shifted);
	out->checked = made;
	out->checked_key = best(total);
	out->checked_sure = (float)(total[out->checked_key] / 12);
	return made;
}

bool key_detect(const struct key_detector *d, const float *samples, size_t count, unsigned channels, uint32_t rate, bool check, struct key_answer *out)
{
	struct key_samples mono;
	struct key_spectrum s = { 0 };
	double likely[KEYS];
	bool made = key_mono(samples, count, channels, rate, &mono) && key_spectrum_from(d->filters, &mono, check, &s);

	*out = (struct key_answer){ 0 };
	key_samples_free(&mono);
	if (made && check) {
		made = detect_shifted(d, &s, out);
	} else if (made) {
		made = key_likelihoods(d, s.data, s.frames, likely);
		out->key = best(likely);
		out->sure = (float)likely[out->key];
	}
	key_spectrum_free(&s);
	return made;
}
