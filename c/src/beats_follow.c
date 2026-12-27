// Beats of music whose tempo changes: the tempo of each moment, then the beats one by one, and then stretches of beats with
// one tempo.

#include <float.h>
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "beats.h"
#include "beats_parts.h"

#define LARGER(a, b) ((a) > (b) ? (a) : (b))
#define SMALLER(a, b) ((a) < (b) ? (a) : (b))

//
// The tempo of each moment
//

// Each time 8 seconds, 2 seconds further on.
#define WINDOW 8
#define STEP 2

struct windows {
	size_t size;
	size_t hop;
	size_t count;
	size_t shortest;		// the periods that are tried, in onsets
	size_t periods;
	double *scores;			// [window][period]
	uint32_t *before;		// the best period of the window before it, for each score
	double *path;			// the period of each window
};

static void windows_free(struct windows *w)
{
	free(w->scores);
	free(w->before);
	free(w->path);
}

static double like(const double *v, size_t count, size_t lag)
{
	double sum = 0;

	if (lag >= count)
		return 0;
	for (size_t i = 0; i < count - lag; i++)
		sum += v[i] * v[i + lag];
	return sum / (double)(count - lag);
}

// How well each period fits, for one window.
static void score_window(const struct windows *w, const float *v, double *work, double usual, double *scores)
{
	double mean = 0;
	double all;

	for (size_t i = 0; i < w->size; i++)
		mean += (double)v[i];
	mean /= (double)w->size;
	for (size_t i = 0; i < w->size; i++)
		work[i] = (double)v[i] - mean;
	all = LARGER(like(work, w->size, 0), 1e-12);
	for (size_t i = 0; i < w->periods; i++) {
		const size_t lag = w->shortest + i;
		const double sum = like(work, w->size, lag) + 0.5 * like(work, w->size, lag * 2) + 0.33 * like(work, w->size, lag * 4);
		// Closer to the tempo of the whole track is better, so that it does not jump to the double or the half.
		const double off = log2((double)lag / usual) / 0.35;

		scores[i] = sum / all * (0.6 + 0.4 * exp(-0.5 * (off * off)));
	}
}

// The path with the best scores through all windows, where each change of the period costs something. `cost` has twice
// the number of periods.
static void find_path(struct windows *w, double *cost)
{
	enum { REACH = 40 };
	const size_t n = w->periods;
	double *now = cost;
	double *next = cost + n;
	size_t at;

	memcpy(now, w->scores, n * sizeof(*now));
	for (size_t k = 1; k < w->count; k++) {
		double *other = now;

		for (size_t j = 0; j < n; j++) {
			next[j] = -DBL_MAX;
			for (size_t i = j > REACH ? j - REACH : 0; i < n && i <= j + REACH; i++) {
				const double change = log2((double)(w->shortest + j) / (double)(w->shortest + i));
				const double c = now[i] - 30 * change * change;

				if (c > next[j]) {
					next[j] = c;
					w->before[k * n + j] = (uint32_t)i;
				}
			}
			next[j] += w->scores[k * n + j];
		}
		now = next;
		next = other;
	}
	at = beats_best(now, n);
	for (size_t k = w->count; k-- > 0; at = w->before[k * n + at]) {
		const double *s = w->scores + k * n + at;

		w->path[k] = (double)(w->shortest + at);
		// Between two whole numbers: the top of the parabola through three scores.
		if (at > 0 && at + 1 < n) {
			const double d = s[-1] - 2 * s[0] + s[1];

			if (fabs(d) > 1e-12)
				w->path[k] += LARGER(SMALLER(0.5 * (s[-1] - s[1]) / d, 0.5), -0.5);
		}
	}
}

// The period at each onset, in onsets.
static double *find_periods(const struct beats_onsets *o, double low, double high, double usual)
{
	struct windows w = { .size = (size_t)(WINDOW * o->rate), .hop = (size_t)(STEP * o->rate) };
	double *out = malloc(o->count * sizeof(*out));
	double *work;
	double *cost;

	w.count = (o->count - w.size) / w.hop + 1;
	w.shortest = (size_t)LARGER(floor(60 * o->rate / high), 2);
	w.periods = LARGER((size_t)ceil(60 * o->rate / low), w.shortest) - w.shortest + 1;
	w.scores = calloc(w.count * w.periods, sizeof(*w.scores));
	w.before = calloc(w.count * w.periods, sizeof(*w.before));
	w.path = malloc(w.count * sizeof(*w.path));
	work = malloc(w.size * sizeof(*work));
	cost = malloc(2 * w.periods * sizeof(*cost));
	if (!out || !w.scores || !w.before || !w.path || !work || !cost) {
		free(out);
		out = NULL;
	} else {
		for (size_t k = 0; k < w.count; k++)
			score_window(&w, o->both + k * w.hop, work, usual, w.scores + k * w.periods);
		find_path(&w, cost);
		// Each is that of the middle of its window; a straight line between them.
		for (size_t i = 0, k = 0; i < o->count; i++) {
			while (k < w.count && w.size / 2 + k * w.hop <= i)
				k++;
			if (k == 0) {
				out[i] = w.path[0];
			} else if (k == w.count) {
				out[i] = w.path[k - 1];
			} else {
				const double part = (double)(i - (w.size / 2 + (k - 1) * w.hop)) / (double)w.hop;

				out[i] = w.path[k - 1] * (1 - part) + w.path[k] * part;
			}
		}
	}
	free(cost);
	free(work);
	windows_free(&w);
	return out;
}

//
// The beats
//

// The best row of beats that ends at each onset: strong onsets, and about a period between them. Gives the places
// of the beats, with a part of an onset. NULL without memory.
static double *track_beats(const struct beats_onsets *o, const double *periods, size_t *count)
{
	const size_t n = o->count;
	const double cost = 400 * (200 / o->rate) * (double)LARGER(beats_largest(o->both, n), 1e-9f);
	const size_t reach = LARGER((size_t)ceil(periods[n - 1]), 1);
	double *score = malloc(n * sizeof(*score));
	size_t *before = malloc(n * sizeof(*before));
	double *beats = NULL;
	size_t first = reach < n ? n - reach : 0;
	size_t at;

	*count = 0;
	if (!score || !before)
		goto end;
	for (size_t t = 0; t < n; t++) {
		const double latest = (double)t - 0.5 * periods[t];
		const double earliest = (double)t - 2 * periods[t];
		double best = 0;

		before[t] = SIZE_MAX;
		if (latest >= 0 && t > 0) {
			const size_t end = SMALLER((size_t)latest, t - 1);

			for (size_t i = earliest > 0 ? (size_t)earliest : 0; i <= end; i++) {
				const double off = log((double)(t - i) / periods[t]);
				const double s = score[i] - cost * off * off;

				if (before[t] == SIZE_MAX || s > best) {
					best = s;
					before[t] = i;
				}
			}
		}
		score[t] = (double)o->both[t] + best;
	}
	at = first + beats_best(score + first, n - first);
	for (size_t t = at; t != SIZE_MAX; t = before[t])
		(*count)++;
	beats = malloc(*count * sizeof(*beats));
	if (!beats)
		goto end;
	for (size_t i = *count; i-- > 0; at = before[at]) {
		beats[i] = (double)at;
		if (at > 0 && at + 1 < n) {
			const double a = (double)o->both[at - 1];
			const double b = (double)o->both[at];
			const double c = (double)o->both[at + 1];
			const double d = a - 2 * b + c;

			if (d < -1e-9)
				beats[i] += LARGER(SMALLER(0.5 * (a - c) / d, 0.5), -0.5);
		}
	}
end:
	free(score);
	free(before);
	return beats;
}

static float strongest_near(const float *v, size_t count, double at)
{
	float most = 0;

	for (int d = -2; d <= 2; d++)
		most = LARGER(beats_between(v, count, at + d), most);
	return most;
}

// When there is more kick between the beats than on them, the beats are there.
static void move_to_kick(const struct beats_onsets *o, double *beats, size_t *count)
{
	double on = 0;
	double off = 0;

	for (size_t i = 0; i + 1 < *count; i++) {
		on += (double)strongest_near(o->low, o->count, beats[i]);
		off += (double)strongest_near(o->low, o->count, (beats[i] + beats[i + 1]) / 2);
	}
	if (!(off > on * 1.15))
		return;
	(*count)--;
	for (size_t i = 0; i < *count; i++)
		beats[i] = (beats[i] + beats[i + 1]) / 2;
}

// Takes off the beats before the music starts, and those after its end.
static void trim(const struct beats_onsets *o, double *beats, size_t *count)
{
	const float least = 0.08f * LARGER(beats_largest(o->both, o->count), 1e-9f);
	size_t first = 0;
	size_t end = *count;

	while (first < end && !(strongest_near(o->both, o->count, beats[first]) > least))
		first++;
	if (first == end)
		return;
	while (!(strongest_near(o->both, o->count, beats[end - 1]) > least))
		end--;
	*count = end - first;
	memmove(beats, beats + first, *count * sizeof(*beats));
}

//
// Stretches with one tempo
//

struct line {
	double period;
	double time;
	double most;			// the largest distance of a beat from its place
};

static struct line fit(const double *times, size_t first, size_t last)
{
	const double n = (double)(last - first + 1);
	const double middle = (n - 1) / 2;
	double mean = 0;
	double xy = 0;
	double xx = 0;
	struct line l = { 0 };

	for (size_t i = first; i <= last; i++)
		mean += times[i];
	mean /= n;
	for (size_t i = first; i <= last; i++) {
		const double x = (double)(i - first) - middle;

		xy += x * (times[i] - mean);
		xx += x * x;
	}
	l.period = xx > 0 ? xy / xx : 0;
	l.time = mean - l.period * middle;
	for (size_t i = first; i <= last; i++) {
		const double off = fabs(times[i] - (l.time + l.period * (double)(i - first)));

		l.most = LARGER(off, l.most);
	}
	return l;
}

size_t beats_divide(const double *times, size_t count, double most, struct beats_run *runs)
{
	size_t n = 0;

	for (size_t first = 0, last; first < count; first = last + 1) {
		size_t step = 4;
		struct line best;

		last = SMALLER(first + 3, count - 1);
		best = fit(times, first, last);
		// Longer in larger and larger steps, and then smaller ones again.
		while (last < count - 1) {
			const size_t further = SMALLER(last + step, count - 1);
			const struct line l = fit(times, first, further);

			if (l.most <= most) {
				last = further;
				best = l;
				step *= 2;
			} else if (step > 1) {
				step /= 2;
			} else {
				break;
			}
		}
		// A few beats at the end go with those before them.
		if (last - first < 3 && n > 0) {
			first = runs[--n].first;
			last = count - 1;
			best = fit(times, first, last);
		} else if (!(best.period > 0)) {
			break;
		}
		runs[n++] = (struct beats_run){ first, last, best.period, best.time };
	}
	return n;
}

static size_t length(const struct beats_run *r)
{
	return r->last - r->first + 1;
}

static void take_out(struct beats_run *runs, size_t *count, size_t first, size_t end)
{
	memmove(runs + first, runs + end, (*count - end) * sizeof(*runs));
	*count -= end - first;
}

// Fewer than 8 beats are seldom a tempo of their own: they go with the neighbour whose tempo is nearest.
static void join_short(struct beats_run *runs, size_t *count)
{
	while (*count > 1) {
		size_t i = 0;
		size_t a;
		struct beats_run *longer;
		struct beats_run r;

		while (i < *count && length(&runs[i]) >= 8)
			i++;
		if (i == *count)
			return;
		// The first of the two that become one.
		if (i == 0)
			a = 0;
		else if (i + 1 == *count || fabs(log(runs[i - 1].period / runs[i].period)) <= fabs(log(runs[i + 1].period / runs[i].period)))
			a = i - 1;
		else
			a = i;
		longer = length(&runs[a]) >= length(&runs[a + 1]) ? &runs[a] : &runs[a + 1];
		r = (struct beats_run){ runs[a].first, runs[a + 1].last, longer->period, longer->time - (double)(longer->first - runs[a].first) * longer->period };
		runs[a] = r;
		take_out(runs, count, a + 1, a + 2);
	}
}

// Neighbours that nearly are at one tempo become one.
static void join_similar(const double *times, struct beats_run *runs, size_t *count, double most)
{
	size_t i = 0;

	while (i + 1 < *count) {
		const struct line l = fit(times, runs[i].first, runs[i + 1].last);

		if (l.most <= most * 1.5) {
			runs[i] = (struct beats_run){ runs[i].first, runs[i + 1].last, l.period, l.time };
			take_out(runs, count, i + 1, i + 2);
			i -= i > 0;
		} else {
			i++;
		}
	}
}

// When a tempo comes back, with its beats where they would have been, it was there all the time: there just was
// nothing to hear of it.
static void join_same(struct beats_run *runs, size_t *count)
{
	size_t i = 0;

	while (i < *count) {
		size_t k = *count - 1;

		for (; k > i; k--) {
			const double beats = (runs[k].time - runs[i].time) / runs[i].period;

			if (!(fabs(runs[k].period / runs[i].period - 1) > 0.0015) && fabs(beats - round(beats)) * runs[i].period <= 0.015)
				break;
		}
		if (k > i) {
			runs[i].last = runs[k].last;
			take_out(runs, count, i + 1, k + 1);
		} else {
			i++;
		}
	}
}

//
// All of it together
//

#define MOST_OFF 0.012

static int by_size(const void *a, const void *b)
{
	const double x = *(const double *)a;
	const double y = *(const double *)b;

	return (x > y) - (x < y);
}

// The number of the beat of the steady grid that is nearest, and how far off a time is from it.
static size_t steady_beat(const struct beats_anchor *a, double length, double time, double *off)
{
	const double period = 60 / LARGER(a->bpm, 1);
	const double last = ceil((length - 1e-6 - a->time) / period) - 1;
	const double beat = LARGER(SMALLER(round((time - a->time) / period), last), 0);

	*off = time - (a->time + beat * period);
	return (size_t)beat;
}

// The onsets are strongest a little after a sound begins, and the steady grid is where they begin. The time between
// the two, if they agree on enough beats.
static bool find_delay(const struct beats_anchor *a, double length, const double *times, size_t count, double *delay)
{
	double *off = malloc(count * sizeof(*off));
	size_t n = 0;

	if (!off)
		return false;
	for (size_t i = 0; i < count; i++) {
		steady_beat(a, length, times[i], &off[n]);
		n += fabs(off[n]) < 0.03;
	}
	qsort(off, n, sizeof(*off), by_size);
	*delay = n >= 16 && n * 2 >= count ? off[n / 2] : 0.006;
	free(off);
	return true;
}

// The runs of beats, or none when the steady grid is good for the whole track.
static size_t find_runs(const struct beats_anchor *a, double length, const double *times, size_t count, struct beats_run *runs)
{
	size_t near = 0;
	size_t same = 0;
	size_t n;

	for (size_t i = 0; i < count; i++) {
		double off;

		steady_beat(a, length, times[i], &off);
		near += fabs(off) < 0.02;
	}
	// The rest is where there are no beats to hear.
	if (near * 5 >= count * 4)
		return 0;
	n = beats_divide(times, count, MOST_OFF, runs);
	join_short(runs, &n);
	join_similar(times, runs, &n, MOST_OFF);
	join_same(runs, &n);
	for (size_t i = 0; i < n; i++) {
		if (fabs(60 / runs[i].period / a->bpm - 1) < 0.0015)
			same += runs[i].last - runs[i].first + 1;
	}
	if (same * 100 >= count * 85 || (n == 1 && fabs(60 / runs[0].period - a->bpm) < 0.5))
		return 0;
	return n;
}

// Which of the beats, by the remainder of 4, start a bar.
static bool find_bars(const struct beats_sound *s, const struct beats_anchor *a, double length, const double *times, size_t count, size_t *bar)
{
	double votes[4];

	if (!beats_changes(s, times, count, votes))
		return false;
	*bar = beats_best(votes, 4);
	if (votes[0] == 0 && votes[1] == 0 && votes[2] == 0 && votes[3] == 0) {
		double off;

		// Where it is in the steady grid.
		*bar = (4 - (steady_beat(a, length, times[0], &off) + a->beat - 1) % 4) % 4;
	}
	return true;
}

static bool use_runs(const struct beats_run *runs, size_t count, size_t bar, struct beats *out)
{
	struct beats_anchor *anchors = malloc(count * sizeof(*anchors));

	if (!anchors)
		return false;
	for (size_t i = 0; i < count; i++) {
		anchors[i] = (struct beats_anchor){
			.time = LARGER(runs[i].time, 0),
			.bpm = round(60 / runs[i].period * 100) / 100,
			.beat = (uint8_t)((runs[i].first + 4 - bar) % 4 + 1),
		};
	}
	free(out->anchors);
	*out = (struct beats){ anchors[0].bpm, anchors, count };
	return true;
}

bool beats_follow(const struct beats_sound *s, const struct beats_onsets *o, double low, double high, struct beats *out)
{
	const double length = (double)s->count / s->rate;
	const struct beats_anchor steady = out->anchors[0];
	double *periods;
	double *times = NULL;
	struct beats_run *runs = NULL;
	size_t count = 0;
	bool made = false;

	if (o->count < 2 * (size_t)(WINDOW * o->rate))
		return true;
	periods = find_periods(o, low, high, 60 * o->rate / steady.bpm);
	if (periods)
		times = track_beats(o, periods, &count);
	free(periods);
	if (!times)
		return false;
	move_to_kick(o, times, &count);
	if (count >= 16)
		trim(o, times, &count);
	if (count < 16) {
		made = true;
	} else {
		double delay;

		for (size_t i = 0; i < count; i++)
			times[i] = o->start + times[i] / o->rate;
		runs = malloc(count * sizeof(*runs));
		made = runs && find_delay(&steady, length, times, count, &delay);
		if (made) {
			size_t n;
			size_t bar;

			for (size_t i = 0; i < count; i++)
				times[i] -= delay;
			n = find_runs(&steady, length, times, count, runs);
			if (n > 0)
				made = find_bars(s, &steady, length, times, count, &bar) && use_runs(runs, n, bar, out);
		}
	}
	free(runs);
	free(times);
	return made;
}
