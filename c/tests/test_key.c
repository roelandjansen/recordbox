// The Enhanced key: the transform, the spectrum, the file of the network and the network, on made-up input. The
// app's tests compare all of it with the code it replaces.

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/buf.h"
#include "../src/bytes.h"
#include "../src/fft.h"
#include "../src/key.h"
#include "../src/key_model.h"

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

static uint64_t seed = 1;

static uint32_t next(void)
{
	seed = seed * 6364136223846793005u + 1442695040888963407u;
	return (uint32_t)(seed >> 33);
}

static float number(void)
{
	return (float)((double)next() / 2147483648.0 - 0.5);
}

//
// The transform
//

static void test_fft(void)
{
	struct fft f;

	CHECK(!fft_init(&f, 0));
	fft_free(&f);
	CHECK(!fft_init(&f, 12));
	fft_free(&f);
	for (size_t size = 1; size <= 256; size *= 2) {
		float x[2][256];
		float y[2][256];
		float z[2][256];
		double worst = 0;

		CHECK(fft_init(&f, size));
		for (size_t i = 0; i < size; i++) {
			x[0][i] = number();
			x[1][i] = number();
		}
		fft_run(&f, x[0], x[1], y[0], y[1]);
		for (size_t k = 0; k < size; k++) {
			double re = 0;
			double im = 0;

			for (size_t i = 0; i < size; i++) {
				const double a = -2 * PI * (double)(i * k % size) / (double)size;

				re += (double)x[0][i] * cos(a) - (double)x[1][i] * sin(a);
				im += (double)x[0][i] * sin(a) + (double)x[1][i] * cos(a);
			}
			worst = fmax(worst, hypot(re - (double)y[0][k], im - (double)y[1][k]));
		}
		CHECK(worst < 1e-5);
		fft_run(&f, y[1], y[0], z[1], z[0]);
		for (size_t i = 0; i < size; i++)
			CHECK(fabsf(z[0][i] / (float)size - x[0][i]) < 1e-6f && fabsf(z[1][i] / (float)size - x[1][i]) < 1e-6f);
		fft_free(&f);
	}
}

//
// The spectrum
//

static float *tone(size_t count, double freq, double rate)
{
	float *x = malloc((count + 1) * sizeof(*x));

	for (size_t i = 0; x && i < count; i++)
		x[i] = (float)(0.5 * sin(2 * PI * freq * (double)i / rate));
	return x;
}

static void test_mono(void)
{
	static const float stereo[6] = { 1, 0, 0.5f, -0.5f, 0.25f, 0.75f };
	struct key_samples s;

	CHECK(key_mono(stereo, 3, 2, KEY_RATE, &s) && s.count == 3 && s.data[0] == 0.5f && s.data[1] == 0 && s.data[2] == 0.5f);
	key_samples_free(&s);
	CHECK(key_mono(NULL, 0, 2, KEY_RATE, &s) && s.count == 0);
	key_samples_free(&s);
	CHECK(key_mono(NULL, 0, 1, 48000, &s) && s.count == 0);
	key_samples_free(&s);
	for (int i = 0; i < 4; i++) {
		static const uint32_t rates[4] = { 48000, 22050, 96000, 44099 };
		const size_t count = rates[i] / 10;
		float *x = tone(count, 1000, rates[i]);
		float *want = tone(KEY_RATE, 1000, KEY_RATE);
		float worst = 0;

		CHECK(key_mono(x, count, 1, rates[i], &s));
		CHECK(s.count == (count * KEY_RATE + rates[i] - 1) / rates[i]);
		// Not at the ends, where the filter reaches into the silence.
		for (size_t j = 100; j + 100 < s.count; j++)
			worst = fmaxf(worst, fabsf(s.data[j] - want[j]));
		CHECK(worst < 2e-3f);
		key_samples_free(&s);
		free(x);
		free(want);
	}
}

static void test_spectrum(void)
{
	struct key_filters *f = key_filters_new();
	struct key_spectrum s;
	struct key_spectrum wide;

	CHECK(f != NULL);
	// Each tone in its own band, in every octave.
	for (int band = -10; band < KEY_BANDS + 10; band += 10) {
		const size_t count = 3 * KEY_RATE;
		struct key_samples x = { tone(count, 65 * pow(2, band / 24.0), KEY_RATE), count };
		size_t best = 0;

		CHECK(key_spectrum(f, x.data, count, true, &wide) && wide.bands == KEY_BANDS + 2 * KEY_MARGIN && wide.frames == 1 + count / 8820 - 2);
		CHECK(key_spectrum(f, x.data, count, false, &s) && s.bands == KEY_BANDS && s.frames == wide.frames);
		for (size_t i = 0; i < wide.bands; i++) {
			if (wide.data[i * wide.frames + 7] > wide.data[best * wide.frames + 7])
				best = i;
		}
		CHECK(best == (size_t)(band + KEY_MARGIN));
		CHECK(memcmp(s.data, wide.data + KEY_MARGIN * s.frames, s.bands * s.frames * sizeof(float)) == 0);
		key_spectrum_free(&s);
		// The same when it works in the memory of the samples.
		CHECK(key_spectrum_from(f, &x, true, &s) && memcmp(s.data, wide.data, s.bands * s.frames * sizeof(float)) == 0);
		key_spectrum_free(&s);
		key_spectrum_free(&wide);
		key_samples_free(&x);
	}
	CHECK(!key_spectrum(f, NULL, 0, false, &s));
	for (size_t count = 2 * 8820 - 1; count <= 2 * 8820; count++) {
		float *x = tone(count, 440, KEY_RATE);

		CHECK(key_spectrum(f, x, count, false, &s) == (count == 2 * 8820));
		key_spectrum_free(&s);
		free(x);
	}
	key_filters_free(f);
}

//
// A file of torch.save()
//

static void bytes(struct buf *b, const void *p, size_t len)
{
	buf_add(b, p, len);
}

static void le16(struct buf *b, size_t v)
{
	uint8_t p[2];

	put_le16(p, (uint16_t)v);
	bytes(b, p, 2);
}

static void le32(struct buf *b, size_t v)
{
	uint8_t p[4];

	put_le32(p, (uint32_t)v);
	bytes(b, p, 4);
}

struct writer {
	struct buf zip;
	struct buf list;
	struct buf pickle;
	size_t files;
	size_t tensors;
};

static void add_file(struct writer *w, const char *name, const void *data, size_t len)
{
	const size_t at = w->zip.len;

	bytes(&w->zip, "PK\3\4\0\0\0\0\0\0\0\0\0\0\0\0\0\0", 18);
	le32(&w->zip, len);
	le32(&w->zip, len);
	le16(&w->zip, strlen(name));
	le16(&w->zip, 4);
	bytes(&w->zip, name, strlen(name));
	bytes(&w->zip, "FB\0\0", 4);
	bytes(&w->zip, data, len);
	bytes(&w->list, "PK\1\2\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0", 20);
	le32(&w->list, len);
	le32(&w->list, len);
	le16(&w->list, strlen(name));
	bytes(&w->list, "\0\0\0\0\0\0\0\0\0\0\0\0", 12);
	le32(&w->list, at);
	bytes(&w->list, name, strlen(name));
	w->files++;
}

static void string(struct buf *b, const char *s)
{
	bytes(b, "X", 1);
	le32(b, strlen(s));
	bytes(b, s, strlen(s));
}

static void integer(struct buf *b, size_t n)
{
	bytes(b, "J", 1);
	le32(b, n);
}

// A tensor with random numbers from `low` to `low` + `range`.
static void add_tensor(struct writer *w, const char *name, const size_t *shape, size_t rank, float low, float range)
{
	struct buf numbers = { 0 };
	char file[40];
	size_t count = 1;

	for (size_t i = 0; i < rank; i++)
		count *= shape[i];
	for (size_t i = 0; i < count; i++) {
		const float v = low + range * (number() + 0.5f);

		bytes(&numbers, &v, 4);
	}
	snprintf(file, sizeof(file), "net/data/%zu", w->tensors++);
	add_file(w, file, numbers.data, numbers.len);
	buf_free(&numbers);
	string(&w->pickle, name);
	bytes(&w->pickle, "ctorch._utils\n_rebuild_tensor_v2\n((", 35);
	string(&w->pickle, "storage");
	bytes(&w->pickle, "ctorch\nFloatStorage\n", 20);
	string(&w->pickle, file + 9);
	string(&w->pickle, "cpu");
	integer(&w->pickle, count);
	bytes(&w->pickle, "tQK\0(", 5);
	for (size_t i = 0; i < rank; i++)
		integer(&w->pickle, shape[i]);
	bytes(&w->pickle, "t(", 2);
	for (size_t i = 0; i < rank; i++) {
		count /= shape[i];
		integer(&w->pickle, count);
	}
	bytes(&w->pickle, "t\x89" "ccollections\nOrderedDict\n)RtR", 31);
}

// `without` is a tensor to leave out, or -1.
static struct buf make_model(size_t base, int without)
{
	static const size_t shapes[9][3] = { { 0, 1, 5 }, { 1, 1, 3 }, { 1, 2, 3 }, { 2, 2, 3 }, { 2, 4, 3 }, { 4, 4, 3 }, { 4, 8, 3 }, { 8, 8, 3 }, { 8, 0, 1 } };
	static const char *const parts[5] = { "conv.weight", "bn.weight", "bn.bias", "bn.running_mean", "bn.running_var" };
	struct writer w = { 0 };
	size_t list;

	bytes(&w.pickle, "\x80\2" "ccollections\nOrderedDict\n)R(", 30);
	for (size_t i = 0; i < 9; i++) {
		const size_t shape[4] = { i == 8 ? 24 : shapes[i][1] * base, i == 0 ? 1 : shapes[i][0] * base, shapes[i][2], shapes[i][2] };

		for (size_t j = 0; j < 5; j++) {
			char name[40];

			snprintf(name, sizeof(name), "conv%zu.%s", i + 1, parts[j]);
			if ((int)(5 * i + j) != without)
				add_tensor(&w, name, shape, j == 0 ? 4 : 1, j == 4 ? 0.5f : -0.5f, 1);
		}
	}
	bytes(&w.pickle, "u.", 2);
	add_file(&w, "net/data.pkl", w.pickle.data, w.pickle.len);
	list = w.zip.len;
	bytes(&w.zip, w.list.data, w.list.len);
	bytes(&w.zip, "PK\5\6\0\0\0\0", 8);
	le16(&w.zip, w.files);
	le16(&w.zip, w.files);
	le32(&w.zip, w.list.len);
	le32(&w.zip, list);
	le16(&w.zip, 0);
	buf_free(&w.list);
	buf_free(&w.pickle);
	return w.zip;
}

static bool refused(const uint8_t *data, size_t len, const char *why)
{
	struct buf error = { 0 };
	struct key_detector *d = key_detector_new(data, len, &error);
	const bool right = !d && error.len == strlen(why) && memcmp(error.data, why, error.len) == 0;

	if (!right)
		printf("wanted \"%s\", got \"%.*s\"\n", why, (int)error.len, (const char *)error.data);
	key_detector_free(d);
	buf_free(&error);
	return right;
}

static void test_model(void)
{
	struct buf model = make_model(2, -1);
	struct tensors t;
	const struct tensor *one;
	const char *why;
	size_t loaded = 0;

	CHECK(tensors_read(model.data, model.len, &t, &why) && t.count == 45);
	one = tensors_find(&t, TEXT("conv3.conv.weight"));
	CHECK(one && one->rank == 4 && one->shape[0] == 4 && one->shape[1] == 2 && one->shape[2] == 3 && one->count == 72);
	CHECK(!tensors_find(&t, TEXT("conv3")));
	tensors_free(&t);
	CHECK(refused(NULL, 0, "not a file of PyTorch"));
	CHECK(refused(model.data, model.len / 2, "not a file of PyTorch"));
	// Damaged files: an error or a network of other numbers, and nothing outside the bytes is read.
	for (int i = 0; i < 6000; i++) {
		uint8_t *copy = malloc(model.len);
		size_t len = model.len;
		// The lists are at the end, and are what matters.
		const size_t from = i % 2 ? model.len - 12000 : 0;

		memcpy(copy, model.data, len);
		for (uint32_t n = next() % 3 + 1; n > 0; n--)
			copy[from + next() % (len - from)] = (uint8_t)next();
		if (i % 7 == 0)
			len -= next() % 200;
		copy = realloc(copy, len);
		if (tensors_read(copy, len, &t, &why)) {
			float sum = 0;

			for (size_t j = 0; j < t.count; j++) {
				for (size_t k = 0; k < 4 * t.list[j].count; k++)
					sum += t.list[j].data[k];
			}
			loaded += sum > 0;
		} else {
			CHECK(why != NULL);
		}
		tensors_free(&t);
		if (i % 150 == 0)
			key_detector_free(key_detector_new(copy, len, NULL));
		free(copy);
	}
	CHECK(loaded > 100 && loaded < 6000);
	buf_free(&model);
	for (int i = 0; i < 45; i += 11) {
		model = make_model(1, i);
		CHECK(refused(model.data, model.len, "a part of the network is missing"));
		buf_free(&model);
	}
}

//
// The network
//

static void test_network(void)
{
	struct buf model = make_model(2, -1);
	struct key_detector *d = key_detector_new(model.data, model.len, NULL);
	static const size_t lengths[] = { 8, 17, 100, 2049, 2200 };
	double likely[KEYS];
	double again[KEYS];
	struct key_answer a;
	struct key_answer b;
	float *x;

	buf_free(&model);
	CHECK(d != NULL);
	if (!d)
		return;
	for (size_t i = 0; i < sizeof(lengths) / sizeof(*lengths); i++) {
		const size_t frames = lengths[i];
		float *s = malloc(KEY_BANDS * frames * sizeof(*s));
		double total = 0;

		for (size_t j = 0; j < KEY_BANDS * frames; j++)
			s[j] = number() + 0.5f;
		CHECK(key_likelihoods(d, s, frames, likely) && key_likelihoods(d, s, frames, again));
		for (size_t k = 0; k < KEYS; k++) {
			CHECK(likely[k] > 0 && likely[k] < 1);
			total += likely[k];
		}
		CHECK(fabs(total - 1) < 1e-12 && memcmp(likely, again, sizeof(likely)) == 0);
		CHECK(!key_likelihoods(d, s, 7, likely) && !key_likelihoods(d, s, 0, likely));
		free(s);
	}
	// 79380 samples are nine hops: 8 frames, after the last two are gone.
	x = tone(6 * KEY_RATE, 220, KEY_RATE);
	CHECK(!key_detect(d, x, 79379, 1, KEY_RATE, false, &a) && !key_detect(d, x, 79379, 1, KEY_RATE, true, &a));
	CHECK(!key_detect(d, x, 0, 1, KEY_RATE, false, &a) && !key_detect(d, x, 0, 2, 48000, true, &a));
	CHECK(key_detect(d, x, 79380, 1, KEY_RATE, false, &a) && !a.checked);
	CHECK(key_detect(d, x, 6 * KEY_RATE, 1, KEY_RATE, false, &a) && !a.checked && a.key >= 0 && a.key < KEYS && a.sure > 0 && a.sure <= 1);
	CHECK(key_detect(d, x, 6 * KEY_RATE, 1, KEY_RATE, true, &b) && b.checked && b.key == a.key && b.sure == a.sure);
	CHECK(b.checked_key >= 0 && b.checked_key < KEYS && b.checked_sure > 0 && b.checked_sure <= 1);
	free(x);
	key_detector_free(d);
}

int main(void)
{
	test_fft();
	test_mono();
	test_spectrum();
	test_model();
	test_network();
	printf("key: %s\n", failures ? "FAILED" : "ok");
	return failures != 0;
}
