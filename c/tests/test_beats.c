// Tempo and beats of clicks whose times are known: steady, with a jump and with a slow change of the tempo. The app's
// tests compare more music with the code that this replaces.

#include <math.h>
#include <stdio.h>
#include <stdlib.h>

#include "../src/beats.h"

#define PI 3.14159265358979323846
#define RATE 22050

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

struct music {
	float *samples;
	size_t count;
	double times[400];
	size_t beats;
};

// Kicks, the first of each four louder, with a short noise between them. The tempo at each time comes from `bpm`.
static struct music make(double first, double seconds, double (*bpm)(double))
{
	struct music m = { .count = (size_t)(seconds * RATE) };
	double t = first;

	m.samples = calloc(m.count, sizeof(*m.samples));
	for (; t < seconds; m.beats++) {
		const double next = t + 60 / bpm(t);
		const size_t kick = (size_t)(t * RATE);
		const size_t hat = (size_t)((t + next) / 2 * RATE);

		m.times[m.beats] = t;
		for (size_t i = 0; i < RATE * 8 / 100 && kick + i < m.count; i++)
			m.samples[kick + i] += (float)((m.beats % 4 ? 0.6 : 1) * exp(-(double)i / (0.015 * RATE)) * sin(2 * PI * 60 * (double)i / RATE));
		for (size_t i = 0; i < RATE / 100 && hat + i < m.count; i++)
			m.samples[hat + i] += (float)(((double)(i * 7919 % 97) / 97 - 0.5) * 0.2);
		t = next;
	}
	return m;
}

static double at_128(double t)
{
	(void)t;
	return 128;
}

static double at_93(double t)
{
	(void)t;
	return 93.5;
}

static double jump(double t)
{
	return t < 40 ? 120 : 132;
}

static double slowly(double t)
{
	return 110 + 20 * t / 90;
}

// How far the grid is off at worst, but for the first and last 3 seconds.
static double worst(const struct beats *b, const struct music *m)
{
	double most = 0;

	for (size_t i = 0; i < m->beats; i++) {
		size_t a = 0;
		double beats;

		if (m->times[i] < 3 || m->times[i] > (double)m->count / RATE - 3)
			continue;
		while (a + 1 < b->count && b->anchors[a + 1].time <= m->times[i] + 0.1)
			a++;
		beats = (m->times[i] - b->anchors[a].time) * b->anchors[a].bpm / 60;
		most = fmax(most, fabs(beats - round(beats)) * 60 / b->anchors[a].bpm);
	}
	return most;
}

static void test_steady(double (*bpm)(double), double first)
{
	struct music m = make(first, 40, bpm);

	for (int follow = 0; follow < 2; follow++) {
		struct beats b;
		double beats;

		CHECK(beats_find(m.samples, m.count, RATE, 70, 180, follow, &b) && b.count == 1);
		if (b.count == 1) {
			CHECK(fabs(b.bpm - bpm(0)) < 0.02 && b.anchors[0].bpm == b.bpm);
			CHECK(worst(&b, &m) < 0.012);
			// The loud ones are the first of a bar.
			beats = round((first - b.anchors[0].time) * b.bpm / 60);
			CHECK((b.anchors[0].beat - 1 + (int)beats) % 4 == 0);
		}
		beats_free(&b);
	}
	free(m.samples);
}

static void test_changes(void)
{
	struct music m = make(0.25, 80, jump);
	struct beats b;

	CHECK(beats_find(m.samples, m.count, RATE, 70, 180, true, &b) && b.count >= 2);
	CHECK(fabs(b.anchors[0].bpm - 120) < 0.3 && fabs(b.anchors[b.count - 1].bpm - 132) < 0.3 && worst(&b, &m) < 0.03);
	beats_free(&b);
	CHECK(beats_find(m.samples, m.count, RATE, 70, 180, false, &b) && b.count == 1);
	beats_free(&b);
	free(m.samples);
	m = make(0.3, 90, slowly);
	CHECK(beats_find(m.samples, m.count, RATE, 70, 180, true, &b) && b.count >= 4 && worst(&b, &m) < 0.03);
	for (size_t i = 0; i < b.count; i++)
		CHECK(b.anchors[i].beat >= 1 && b.anchors[i].beat <= 4 && (i == 0 || b.anchors[i].time > b.anchors[i - 1].time));
	beats_free(&b);
	free(m.samples);
}

static void test_divide(void)
{
	double times[67];
	struct beats_run runs[67];

	for (int i = 0; i < 64; i++)
		times[i] = i < 32 ? i * 0.5 : 31 * 0.5 + (i - 31) * 0.4;
	CHECK(beats_divide(times, 64, 0.005, runs) == 2);
	CHECK(fabs(runs[0].period - 0.5) < 1e-6 && fabs(runs[1].period - 0.4) < 1e-6 && runs[0].last == 31 && runs[1].first == 32 && runs[1].last == 63);
	CHECK(fabs(runs[1].time - times[32]) < 1e-9);
	// Two beats too many go with the run before them.
	times[64] = times[63] + 1;
	times[65] = times[64] + 1;
	CHECK(beats_divide(times, 66, 0.005, runs) == 2 && runs[1].last == 65);
	CHECK(beats_divide(times, 0, 0.005, runs) == 0 && beats_divide(times, 1, 0.005, runs) == 0);
	CHECK(beats_divide(times, 2, 0.005, runs) == 1 && runs[0].last == 1);
}

static void test_odd(void)
{
	const size_t count = 6 * RATE;
	float *x = malloc(count * sizeof(*x));
	struct beats b;

	for (int kind = 0; kind < 4; kind++) {
		for (size_t i = 0; i < count; i++)
			x[i] = kind == 0 ? 0 : kind == 1 ? (float)((double)rand() / RAND_MAX - 0.5) : i % 5000 == 77 ? (kind == 2 ? NAN : INFINITY) : 0.1f;
		for (size_t n = 0; n <= count; n += RATE) {
			CHECK(beats_find(x + count - n, n, RATE, 70, 180, true, &b) && (b.count > 0) == (n >= 4 * RATE));
			beats_free(&b);
		}
	}
	CHECK(beats_find(x, count, 0, 70, 180, true, &b) && b.count == 0);
	CHECK(beats_find(x, count, NAN, 70, 180, true, &b) && b.count == 0);
	CHECK(beats_find(x, count, RATE, 0, 180, true, &b) && b.count == 0);
	CHECK(beats_find(x, count, 1000, 70, 180, true, &b) && b.count > 0);
	beats_free(&b);
	CHECK(beats_find(x, count, RATE, 180, 70, true, &b) && b.count == 1);
	beats_free(&b);
	free(x);
}

int main(void)
{
	test_steady(at_128, 0.31);
	test_steady(at_93, 0.05);
	test_changes();
	test_divide();
	test_odd();
	printf("beats: %s\n", failures ? "FAILED" : "ok");
	return failures != 0;
}
