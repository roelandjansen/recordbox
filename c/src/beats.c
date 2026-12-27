#include "beats.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "beats_parts.h"
#include "fft.h"

#define PI 3.14159265358979323846

#define LARGER(a, b) ((a) > (b) ? (a) : (b))

void beats_free(struct beats *b)
{
	free(b->anchors);
	*b = (struct beats){ 0 };
}

float beats_between(const float *v, size_t count, double at)
{
	size_t i;
	float part;

	if (!(at >= 0) || at + 1 >= (double)count)
		return 0;
	i = (size_t)at;
	part = (float)(at - (double)i);
	return v[i] * (1 - part) + v[i + 1] * part;
}

float beats_largest(const float *v, size_t count)
{
	float most = 0;

	for (size_t i = 0; i < count; i++)
		most = LARGER(v[i], most);
	return most;
}

size_t beats_best(const double *v, size_t count)
{
	size_t best = 0;

	for (size_t i = 1; i < count; i++) {
		if (v[i] >= v[best])
			best = i;
	}
	return best;
}

//
// Spectra
//

struct spectra {
	struct fft fft;
	float *window;
	float *work;
	float *sizes[2];		// the results, half the size of the transform each
};

static void spectra_free(struct spectra *s)
{
	fft_free(&s->fft);
	free(s->window);
	free(s->work);
	free(s->sizes[0]);
	free(s->sizes[1]);
}

static bool spectra_init(struct spectra *s, size_t size)
{
	*s = (struct spectra){ 0 };
	if (!fft_init(&s->fft, size))
		return false;
	s->window = malloc(size * sizeof(*s->window));
	s->work = malloc(4 * size * sizeof(*s->work));
	s->sizes[0] = malloc(size / 2 * sizeof(**s->sizes));
	s->sizes[1] = malloc(size / 2 * sizeof(**s->sizes));
	if (!s->window || !s->work || !s->sizes[0] || !s->sizes[1])
		return false;
	for (size_t i = 0; i < size; i++)
		s->window[i] = (float)(0.5 - 0.5 * cos(2 * PI * (double)i / (double)size));
	return true;
}

// Of two pieces of music at once: one is the real part, the other the imaginary.
static void spectra_run(struct spectra *s, const float *a, const float *b)
{
	const size_t size = s->fft.size;
	float *re = s->work + 2 * size;
	float *im = s->work + 3 * size;

	for (size_t i = 0; i < size; i++) {
		s->work[i] = a[i] * s->window[i];
		s->work[size + i] = b[i] * s->window[i];
	}
	fft_run(&s->fft, s->work, s->work + size, re, im);
	for (size_t k = 0; k < size / 2; k++) {
		const size_t m = (size - k) % size;
		const float ar = (re[k] + re[m]) / 2;
		const float ai = (im[k] - im[m]) / 2;
		const float br = (im[k] + im[m]) / 2;
		const float bi = (re[m] - re[k]) / 2;

		s->sizes[0][k] = sqrtf(ar * ar + ai * ai);
		s->sizes[1][k] = sqrtf(br * br + bi * bi);
	}
}

//
// Where sounds begin
//

#define ONSET_RATE 200.0
#define ONSET_SIZE 1024
#define ONSET_HIGHEST 8000.0
#define ONSET_LOW 160.0

static void onsets_free(struct beats_onsets *o)
{
	free(o->all);
	free(o->low);
	free(o->both);
}

// Leaves only what is above the mean of 16 numbers before and after, and makes the largest 1.
static bool sharpen(float *v, size_t count)
{
	enum { REACH = 16 };
	float *out = calloc(count, sizeof(*out));
	double sum = 0;
	float most;

	if (!out)
		return false;
	for (size_t i = 0; i < count + REACH; i++) {
		const size_t end = i < count ? i + 1 : count;
		const size_t first = i > 2 * REACH ? i - 2 * REACH : 0;

		if (i < count)
			sum += (double)v[i];
		if (i < count && first > 0)
			sum -= (double)v[first - 1];
		if (i >= REACH) {
			// After the end no numbers go out, so the last means are of the same 33.
			const size_t from = i < count ? first : (count > 2 * REACH + 1 ? count - (2 * REACH + 1) : 0);
			const double rest = (double)v[i - REACH] - sum / (double)(end - from);

			out[i - REACH] = (float)LARGER(rest, 0);
		}
	}
	most = LARGER(beats_largest(out, count), 1e-9f);
	for (size_t i = 0; i < count; i++)
		v[i] = out[i] / most;
	free(out);
	return true;
}

// The sum of what gets louder in the spectrum from one moment to the next.
static bool onsets_find(const struct beats_sound *s, struct beats_onsets *o)
{
	const size_t hop = (size_t)round(s->rate / ONSET_RATE);
	const size_t top = (size_t)(ONSET_HIGHEST / s->rate * ONSET_SIZE);
	const size_t end = top < ONSET_SIZE / 2 ? top : ONSET_SIZE / 2;
	const size_t low = (size_t)ceil(ONSET_LOW / s->rate * ONSET_SIZE);
	struct spectra p;
	float before[ONSET_SIZE / 2] = { 0 };
	bool made = spectra_init(&p, ONSET_SIZE);

	*o = (struct beats_onsets){ .count = (s->count - ONSET_SIZE) / hop + 1, .rate = s->rate / (double)hop, .start = ONSET_SIZE / 2.0 / s->rate };
	o->all = calloc(o->count, sizeof(*o->all));
	o->low = calloc(o->count, sizeof(*o->low));
	o->both = calloc(o->count, sizeof(*o->both));
	made = made && o->all && o->low && o->both;
	for (size_t i = 0; made && i < o->count; i++) {
		const float *x = s->samples + i * hop;
		const float *sizes = p.sizes[i % 2];

		if (i % 2 == 0)
			spectra_run(&p, x, i + 1 < o->count ? x + hop : x);
		for (size_t k = 1; k < end; k++) {
			const float loud = logf(1 + 100 * sizes[k]);
			const float more = loud - before[k];

			before[k] = loud;
			if (more > 0) {
				o->all[i] += more;
				if (k <= low)
					o->low[i] += more;
			}
		}
	}
	spectra_free(&p);
	made = made && sharpen(o->all, o->count) && sharpen(o->low, o->count);
	for (size_t i = 0; made && i < o->count; i++)
		o->both[i] = o->all[i] + 0.6f * o->low[i];
	return made;
}

//
// The tempo
//

// How much the onsets are like themselves, for each distance up to `most`.
static double *compare_with_itself(const float *v, size_t count, size_t most)
{
	double *out = calloc(most + 1, sizeof(*out));
	double *e = malloc(count * sizeof(*e));
	double mean = 0;

	if (!out || !e) {
		free(out);
		free(e);
		return NULL;
	}
	for (size_t i = 0; i < count; i++)
		mean += (double)v[i];
	mean /= (double)count;
	for (size_t i = 0; i < count; i++)
		e[i] = (double)v[i] - mean;
	// All distances for one onset after the other: the compiler can do more of them at once.
	for (size_t i = 0; i < count; i++) {
		const size_t last = count - 1 - i < most ? count - 1 - i : most;
		const double *restrict other = e + i;
		double *restrict sums = out;

		for (size_t lag = 1; lag <= last; lag++)
			sums[lag] += other[0] * other[lag];
	}
	for (size_t lag = 1; lag <= most && lag < count; lag++)
		out[lag] /= (double)(count - lag);
	free(e);
	return out;
}

static double between(const double *v, size_t count, double at)
{
	const size_t i = (size_t)at;
	const double part = at - (double)i;

	return i + 1 < count ? v[i] * (1 - part) + v[i + 1] * part : 0;
}

struct comb {
	double phase;
	double score;
};

// The mean of the onsets at beats of this period, for the best place of the first beat.
static struct comb try_period(const struct beats_onsets *o, double period)
{
	struct comb best = { 0, -1 };

	for (double phase = 0; phase < ceil(period * 2) * 0.5; phase += 0.5) {
		double sum = 0;
		size_t beats = 0;

		for (double at = phase; at < (double)o->count; at += period, beats++)
			sum += (double)beats_between(o->both, o->count, at);
		if (beats > 0)
			sum /= (double)beats;
		if (sum > best.score)
			best = (struct comb){ phase, sum };
	}
	return best;
}

// To about 1 BPM: beats are like the next beat, the second and the fourth, and the half beat.
static bool find_tempo(const struct beats_onsets *o, double low, double high, double *tempo)
{
	const size_t most = (size_t)(60 * o->rate / low * 4) + 2;
	double *like = compare_with_itself(o->both, o->count, most);
	double best = -INFINITY;

	if (!like)
		return false;
	*tempo = 120;
	for (double bpm = low; bpm <= high; bpm += 0.25) {
		const double lag = 60 * o->rate / bpm;
		const double sum = between(like, most + 1, lag) + 0.5 * between(like, most + 1, lag * 2) + 0.33 * between(like, most + 1, lag * 4)
			+ 0.25 * between(like, most + 1, lag * 0.5);
		// Dance music is most often around 125 BPM.
		const double off = log2(bpm / 125) / 0.9;
		const double score = sum * (0.7 + 0.3 * exp(-0.5 * (off * off)));

		if (score > best) {
			best = score;
			*tempo = bpm;
		}
	}
	free(like);
	return true;
}

static double find_exact_tempo(const struct beats_onsets *o, double about)
{
	double best = about;
	double score = -1;
	double bpm;
	double whole;

	for (double b = about - 0.5; b <= about + 0.5; b += 0.01) {
		const struct comb c = try_period(o, 60 * o->rate / b);

		if (c.score > score) {
			score = c.score;
			best = b;
		}
	}
	bpm = round(best * 100) / 100;
	// A whole number is more likely, when it is about as good.
	whole = round(bpm);
	if (fabs(whole - bpm) > 1e-6 && fabs(whole - bpm) < 0.35 && try_period(o, 60 * o->rate / whole).score >= score * 0.97)
		return whole;
	return bpm;
}

//
// The first beat
//

static double low_at(const struct beats_onsets *o, double phase, double period)
{
	double sum = 0;

	for (double at = phase; at < (double)o->count; at += period)
		sum += (double)beats_between(o->low, o->count, at);
	return sum;
}

static double find_phase(const struct beats_onsets *o, double period)
{
	const float most = LARGER(beats_largest(o->low, o->count), 1e-6f);
	double phase = try_period(o, period).phase;
	size_t first = 0;

	// The kick is on the beat, not between two beats.
	if (low_at(o, phase + period / 2, period) > low_at(o, phase, period) * 1.15)
		phase += period / 2;
	// The first kick of a track nearly always is on a beat.
	while (first < o->count && !(o->low[first] > 0.35f * most))
		first++;
	if (first < o->count) {
		size_t top = first;
		double part;

		for (size_t i = first; i < first + 6 && i < o->count; i++) {
			if (o->low[i] > o->low[top])
				top = i;
		}
		part = ((double)top - phase) / period;
		part -= floor(part);
		if (fabs(part - 0.5) < 0.2)
			phase += period / 2;
	}
	return phase;
}

#define REFINE_REACH 40
#define REFINE_BACK 12

// How much louder it gets in three milliseconds.
static float rise(const float *loud, size_t count, ptrdiff_t at)
{
	return at < 2 || (size_t)at + 1 >= count ? 0 : loud[at + 1] - loud[at - 2];
}

// Moves the first beat to where most sounds near the beats begin, in steps of a millisecond.
static bool refine_first(const struct beats_sound *s, double period, double *first)
{
	const size_t ms = (size_t)(s->rate / 1000);
	const size_t count = s->count / ms;
	float *loud = calloc(count, sizeof(*loud));
	size_t found[2 * REFINE_REACH + 1] = { 0 };
	size_t total = 0;
	size_t below = 0;
	int middle = -REFINE_REACH;

	if (!loud)
		return false;
	for (size_t i = 0; i < count; i++) {
		for (size_t j = 0; j < ms; j++)
			loud[i] = LARGER(fabsf(s->samples[i * ms + j]), loud[i]);
	}
	for (double t = *first; t < (double)s->count / s->rate - 0.1; t += period) {
		const ptrdiff_t at = (ptrdiff_t)(t * s->rate / (double)ms);
		float most = 0;
		int best = 0;
		int start;

		for (int d = -REFINE_REACH; d <= REFINE_REACH; d++) {
			const float r = rise(loud, count, at + d);

			if (r > most) {
				most = r;
				best = d;
			}
		}
		if (!(most > 0.02f))
			continue;
		// Where the sound begins comes a little before where it rises fastest.
		start = LARGER(best - REFINE_BACK, -REFINE_REACH);
		while (start < best && !(rise(loud, count, at + start) >= 0.85f * most))
			start++;
		found[start + REFINE_REACH]++;
		total++;
	}
	free(loud);
	if (total < 8)
		return true;
	while (below + found[middle + REFINE_REACH] <= total / 2)
		below += found[middle++ + REFINE_REACH];
	*first += middle * (double)ms / s->rate;
	return true;
}

//
// The first beat of a bar
//

// The notes that sound at a beat. False past the end of the music.
static bool find_notes(const struct beats_sound *s, struct spectra *p, double time, double notes[12])
{
	const size_t at = (size_t)((time + 0.03) * s->rate);
	double size = 0;

	if (at + p->fft.size > s->count)
		return false;
	spectra_run(p, s->samples + at, s->samples + at);
	memset(notes, 0, 12 * sizeof(*notes));
	for (size_t k = 1; k < p->fft.size / 2; k++) {
		const double freq = (double)k * s->rate / (double)p->fft.size;

		// Counted from an A far below these, so it is never negative.
		if (freq >= 90 && freq <= 2000)
			notes[(size_t)round(69 + 12 * log2(freq / 440)) % 12] += (double)p->sizes[0][k];
	}
	for (size_t i = 0; i < 12; i++)
		size += notes[i] * notes[i];
	size = LARGER(sqrt(size), 1e-9);
	for (size_t i = 0; i < 12; i++)
		notes[i] /= size;
	return true;
}

// How much the notes at each beat differ from those at the one before, for each remainder of 4.
static bool note_changes(const struct beats_sound *s, const double *times, size_t count, double votes[4])
{
	struct spectra p;
	double notes[2][12];
	size_t have = 0;

	if (!spectra_init(&p, 4096)) {
		spectra_free(&p);
		return false;
	}
	for (size_t i = 0; i < count; i++) {
		double same = 0;

		if (!find_notes(s, &p, times[i], notes[have % 2]))
			continue;
		if (have++ == 0)
			continue;
		for (size_t k = 0; k < 12; k++)
			same += notes[0][k] * notes[1][k];
		votes[i % 4] += 1 - same;
	}
	spectra_free(&p);
	return true;
}

// Low-pass or high-pass of 12 dB per octave, as in waveform.c.
struct filter {
	double b0, b1, a1, a2;
	double z1, z2;
};

static struct filter make_filter(bool high, double freq, double rate)
{
	const double w = 2 * PI * freq / rate;
	const double c = cos(w);
	const double alpha = sin(w) / (2 * 0.707);
	const double a0 = 1 + alpha;
	const double b1 = high ? -(1 + c) : 1 - c;

	return (struct filter){ .b0 = fabs(b1) / 2 / a0, .b1 = b1 / a0, .a1 = -2 * c / a0, .a2 = (1 - alpha) / a0 };
}

static double run_filter(struct filter *f, double x)
{
	const double y = f->b0 * x + f->z1;

	f->z1 = f->b1 * x - f->a1 * y + f->z2;
	f->z2 = f->b0 * x - f->a2 * y;
	return y;
}

struct change {
	size_t beat;
	double size;
};

static int larger_first(const void *a, const void *b)
{
	const struct change *x = a;
	const struct change *y = b;

	if (x->size != y->size)
		return x->size < y->size ? 1 : -1;
	return (x->beat > y->beat) - (x->beat < y->beat);
}

static size_t sample_at(const struct beats_sound *s, double time)
{
	const double at = time * s->rate;

	return !(at > 0) ? 0 : at < (double)s->count ? (size_t)at : s->count;
}

// How loud each beat is in three bands: under 200 Hz, between, and above 2500 Hz. As logarithms.
static void measure_beats(const struct beats_sound *s, const double *times, size_t count, double (*loud)[3])
{
	struct filter low = make_filter(false, 200, s->rate);
	struct filter high = make_filter(true, 2500, s->rate);
	size_t at = 0;

	for (size_t i = 0; i < count; i++) {
		const size_t start = sample_at(s, times[i]);
		const size_t end = i + 1 < count ? sample_at(s, times[i + 1]) : s->count;
		double sum[3] = { 0 };
		size_t samples = 0;

		for (; at < end; at++) {
			const double x = (double)s->samples[at];
			const double l = run_filter(&low, x);
			const double h = run_filter(&high, x);

			if (at < start)
				continue;
			sum[0] += l * l;
			sum[1] += (x - l - h) * (x - l - h);
			sum[2] += h * h;
			samples++;
		}
		for (size_t k = 0; k < 3; k++)
			loud[i][k] = log(sum[k] / (double)LARGER(samples, 1) + 1e-9);
	}
}

bool beats_changes(const struct beats_sound *s, const double *times, size_t count, double votes[4])
{
	enum { REACH = 8, MOST = 32, APART = 4 };
	double (*loud)[3];
	struct change *changes;
	size_t picked[MOST];
	size_t picks = 0;

	for (size_t i = 0; i < 4; i++)
		votes[i] = 0;
	if (count < 40)
		return true;
	loud = malloc(count * sizeof(*loud));
	changes = malloc(count * sizeof(*changes));
	if (!loud || !changes) {
		free(loud);
		free(changes);
		return false;
	}
	measure_beats(s, times, count, loud);
	// The means of the 8 beats before and of the 8 from here on.
	for (size_t i = 0; i < count; i++) {
		double sum = 0;

		for (size_t k = 0; k < 3 && i >= REACH && i + REACH < count; k++) {
			double before = 0;
			double after = 0;

			for (size_t j = 0; j < REACH; j++) {
				before += loud[i - REACH + j][k];
				after += loud[i + j][k];
			}
			sum += (after / REACH - before / REACH) * (after / REACH - before / REACH);
		}
		changes[i] = (struct change){ i, sqrt(sum) };
	}
	// The largest ones that are not next to each other.
	qsort(changes, count, sizeof(*changes), larger_first);
	for (size_t i = 0; i < count && picks < MOST && changes[i].size > 0; i++) {
		const size_t beat = changes[i].beat;
		bool alone = true;

		for (size_t j = 0; j < picks; j++)
			alone = alone && (picked[j] >= beat + APART || beat >= picked[j] + APART);
		if (alone) {
			picked[picks++] = beat;
			votes[beat % 4] += changes[i].size;
		}
	}
	free(loud);
	free(changes);
	return true;
}

// To a mean of 0, and the same spread for all kinds of votes.
static void add_votes(double total[4], double votes[4], double weight)
{
	const double mean = (votes[0] + votes[1] + votes[2] + votes[3]) / 4;
	double spread = 0;

	for (size_t i = 0; i < 4; i++)
		spread += (votes[i] - mean) * (votes[i] - mean);
	spread = LARGER(sqrt(spread / 4), 1e-9);
	for (size_t i = 0; i < 4; i++)
		total[i] += (votes[i] - mean) / spread * weight;
}

// Which of the first four beats is the first of a bar.
static bool find_bar(const struct beats_sound *s, const struct beats_onsets *o, double first, double period, size_t *bar)
{
	const double length = (double)s->count / s->rate;
	const float most = LARGER(beats_largest(o->low, o->count), 1e-6f);
	double kicks[4] = { 0 };
	double notes[4] = { 0 };
	double changes[4];
	double total[4] = { 0 };
	double *times = malloc(((size_t)(length / period) + 3) * sizeof(*times));
	size_t count = 0;
	bool started = false;
	bool made;

	if (!times)
		return false;
	for (double t = first; t < length; t += period, count++) {
		const double at = (t - o->start) * o->rate;
		double kick = 0;

		for (int d = -4; d <= 4; d++) {
			const double v = (double)beats_between(o->low, o->count, at + d) + 0.5 * (double)beats_between(o->all, o->count, at + d);

			kick = LARGER(v, kick);
		}
		kicks[count % 4] += kick;
		times[count] = first + (double)count * period;
	}
	made = note_changes(s, times, count, notes) && beats_changes(s, times, count, changes);
	if (made) {
		add_votes(total, kicks, 0.6);
		add_votes(total, notes, 1);
		add_votes(total, changes, 2);
	}
	// Where the music starts, a bar most likely does.
	for (size_t i = 0; made && i < count && !started; i++) {
		for (int d = -4; d <= 4; d++)
			started = started || beats_between(o->low, o->count, (times[i] - o->start) * o->rate + d) > 0.25f * most;
		if (started)
			total[i % 4] += 3;
	}
	*bar = beats_best(total, 4);
	free(times);
	return made;
}

bool beats_find(const float *samples, size_t count, double rate, double low, double high, bool follow, struct beats *out)
{
	const struct beats_sound s = { samples, count, rate };
	struct beats_onsets o;
	double bpm;
	double period;
	double first;
	size_t bar;
	bool made;

	*out = (struct beats){ 0 };
	if (!(rate >= 1000) || !(low >= 1) || (double)count < floor(rate * 4))
		return true;
	made = onsets_find(&s, &o) && find_tempo(&o, low, high, &bpm);
	if (made) {
		bpm = find_exact_tempo(&o, bpm);
		period = 60 / bpm;
		first = o.start + find_phase(&o, 60 * o.rate / bpm) / o.rate;
		made = refine_first(&s, period, &first);
	}
	if (made) {
		first -= floor(first / period) * period;
		out->anchors = malloc(sizeof(*out->anchors));
		made = out->anchors && find_bar(&s, &o, first, period, &bar);
	}
	if (made) {
		out->bpm = bpm;
		out->count = 1;
		out->anchors[0] = (struct beats_anchor){ first, bpm, (uint8_t)((4 - bar) % 4 + 1) };
		if (follow && high >= low)
			made = beats_follow(&s, &o, low, high, out);
	}
	onsets_free(&o);
	if (!made)
		beats_free(out);
	return made;
}
