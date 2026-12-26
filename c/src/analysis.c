#include "analysis.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "bytes.h"
#include "grid.h"

#define NO_END 0xffffffff
#define NO_LINK 0xffff

// ---------------------------------------------------------------------------------------
// Values
// ---------------------------------------------------------------------------------------

static uint32_t whole_ms(uint64_t us)
{
	return us / 1000 > UINT32_MAX ? UINT32_MAX : (uint32_t)(us / 1000);
}

static uint16_t rest_us(uint64_t us)
{
	return (uint16_t)(us % 1000);
}

static uint16_t tempo(double bpm)
{
	double v = bpm * 100 + 0.5;

	// The first test is false for a NaN as well.
	return !(v >= 1) ? 0 : v >= UINT16_MAX ? UINT16_MAX : (uint16_t)v;
}

static bool is_loop(const struct analysis_cue *c)
{
	return c->end_us > c->start_us;
}

static uint32_t end_ms(const struct analysis_cue *c)
{
	return is_loop(c) ? whole_ms(c->end_us) : NO_END;
}

static double distance(double a, double b)
{
	return a < b ? b - a : a - b;
}

// The length of a loop in beats, as a fraction, when it is one of the sizes a player offers
// (1/64 to 512) at the tempo there; otherwise 0/0.
static void loop_size(const struct analysis *a, const struct analysis_cue *c, uint16_t *numerator, uint16_t *denominator)
{
	const double start = (double)c->start_us / 1e6;
	const double len = (double)c->end_us / 1e6 - start;
	double nearest = 0;
	double bpm = 0;

	*numerator = 0;
	*denominator = 0;
	if (!is_loop(c))
		return;
	for (size_t i = 0; i < a->beat_count; i++) {
		double d = distance((double)a->beats[i].us / 1e6, start);

		if (i == 0 || d < nearest) {
			nearest = d;
			bpm = a->beats[i].bpm;
		}
	}
	if (!(bpm > 0))
		return;

	double size = 60 / bpm / 64;
	for (int p = -6; p <= 9; p++, size *= 2) {
		// A millisecond, or 2 % for the shortest ones.
		double margin = size * 0.02 < 0.0011 ? size * 0.02 : 0.0011;

		if (distance(len, size) <= (margin > 0.0002 ? margin : 0.0002)) {
			*numerator = (uint16_t)(p >= 0 ? 1 << p : 1);
			*denominator = (uint16_t)(p >= 0 ? 1 : 1 << -p);
			return;
		}
	}
}

// ---------------------------------------------------------------------------------------
// Hot cue colours
// ---------------------------------------------------------------------------------------

// What the players show, as RRGGBB; colour 1 is the first.
static const uint32_t palette[64] = {
	0x0000ff, 0x001cff, 0x0038ff, 0x0054ff, 0x0070ff, 0x008cff, 0x00a8ff, 0x00c4ff,
	0x00e0ff, 0x00ffff, 0x00ffe8, 0x00ffd1, 0x00ffba, 0x00ffa3, 0x00ff8c, 0x00ff75,
	0x00ff5e, 0x00ff47, 0x00ff30, 0x00ff1a, 0x00ff00, 0x1aff00, 0x33ff00, 0x4dff00,
	0x66ff00, 0x80ff00, 0x99ff00, 0xb3ff00, 0xccff00, 0xe6ff00, 0xffff00, 0xffe800,
	0xffd100, 0xffba00, 0xffa300, 0xff8c00, 0xff7500, 0xff5e00, 0xff4700, 0xff3000,
	0xff1a00, 0xff0000, 0xff0017, 0xff002e, 0xff0045, 0xff005c, 0xff0073, 0xff008a,
	0xff00a1, 0xff00b8, 0xff00cf, 0xff00e6, 0xff00ff, 0xe600ff, 0xcc00ff, 0xb300ff,
	0x9900ff, 0x8000ff, 0x6600ff, 0x4d00ff, 0x3300ff, 0x1a00ff, 0x000000, 0xffffff,
};

static uint8_t hot_cue_color(const struct analysis_cue *c)
{
	// What rekordbox gives a hot cue without a colour, A to H; loops have one for all.
	static const uint8_t defaults[HOT_CUES] = { 43, 8, 23, 60, 19, 38, 1, 32 };

	if (c->color >= 1 && c->color <= 64)
		return c->color;
	return is_loop(c) ? 36 : defaults[c->slot];
}

// ---------------------------------------------------------------------------------------
// Writing: cues
// ---------------------------------------------------------------------------------------

// Hot cues by slot, or memory cues by time.
struct cue_order {
	const struct analysis_cue **list;
	size_t count;
	bool hot;
};

static int by_slot(const void *a, const void *b)
{
	const struct analysis_cue *x = *(const struct analysis_cue *const *)a;
	const struct analysis_cue *y = *(const struct analysis_cue *const *)b;

	if (x->slot != y->slot)
		return x->slot < y->slot ? -1 : 1;
	return (x > y) - (x < y);
}

static int by_time(const void *a, const void *b)
{
	const struct analysis_cue *x = *(const struct analysis_cue *const *)a;
	const struct analysis_cue *y = *(const struct analysis_cue *const *)b;

	if (x->start_us != y->start_us)
		return x->start_us < y->start_us ? -1 : 1;
	return (x > y) - (x < y);
}

static bool order_cues(struct cue_order *o, const struct analysis *a, bool hot)
{
	*o = (struct cue_order){ .hot = hot, .list = calloc(a->cue_count + 1, sizeof(*o->list)) };
	if (!o->list)
		return false;
	for (size_t i = 0; i < a->cue_count; i++) {
		int slot = a->cues[i].slot;

		if (hot ? slot >= 0 && slot < HOT_CUES : slot == CUE_MEMORY)
			o->list[o->count++] = &a->cues[i];
	}
	qsort(o->list, o->count, sizeof(*o->list), hot ? by_slot : by_time);
	return true;
}

// PCOB: positions only.
static void write_cues(struct buf *out, const struct cue_order *o, bool empty)
{
	const size_t n = empty ? 0 : o->count;
	uint8_t h[12] = { 0 };
	struct buf body = { 0 };

	for (size_t i = 0; i < n; i++) {
		const struct analysis_cue *c = o->list[i];
		uint8_t head[16] = { 0 };
		uint8_t rest[28] = { 0 };

		put_be32(head, o->hot ? (uint32_t)c->slot + 1 : 0);
		put_be32(head + 4, c->active_loop ? 4 : 0);
		put_be32(head + 8, 0x00010000);
		// Memory cues are linked to the ones before and after them.
		put_be16(head + 12, o->hot || i == 0 ? NO_LINK : (uint16_t)(i - 1));
		put_be16(head + 14, o->hot || i + 1 == n ? NO_LINK : (uint16_t)(i + 1));
		rest[0] = is_loop(c) ? 2 : 1;
		put_be16(rest + 2, 1000);
		put_be32(rest + 4, whole_ms(c->start_us));
		put_be32(rest + 8, end_ms(c));
		anlz_section_write(&body, "PCPT", head, sizeof(head), rest, sizeof(rest));
	}
	put_be32(h, o->hot);
	put_be16(h + 6, (uint16_t)n);
	put_be32(h + 8, 0xffffffff);
	anlz_section_write(out, "PCOB", h, sizeof(h), body.data, body.len);
	if (body.failed)
		out->failed = true;
	buf_free(&body);
}

// PCO2: with colours and comments.
static enum anlz_status write_cues_ext(struct buf *out, const struct analysis *a, const struct cue_order *o)
{
	uint8_t h[8] = { 0 };
	struct buf body = { 0 };
	struct buf entry = { 0 };
	enum anlz_status status = ANLZ_OK;

	for (size_t i = 0; i < o->count && status == ANLZ_OK; i++) {
		const struct analysis_cue *c = o->list[i];
		uint8_t head[4];
		uint8_t fixed[28] = { 0 };
		uint8_t color[4] = { 0 };
		uint16_t numerator;
		uint16_t denominator;

		loop_size(a, c, &numerator, &denominator);
		put_be32(head, o->hot ? (uint32_t)c->slot + 1 : 0);
		fixed[0] = is_loop(c) ? 2 : 1;
		put_be16(fixed + 2, 1000);
		put_be32(fixed + 4, whole_ms(c->start_us));
		put_be32(fixed + 8, end_ms(c));
		fixed[12] = o->hot ? 0 : c->color;
		fixed[13] = 1;
		put_be16(fixed + 14, rest_us(c->start_us));
		put_be16(fixed + 16, is_loop(c) ? rest_us(c->end_us) : 0);
		put_be16(fixed + 20, numerator);
		put_be16(fixed + 22, denominator);

		entry.len = 0;
		buf_add(&entry, fixed, sizeof(fixed));
		if (c->comment.len) {
			status = anlz_text_write(&entry, c->comment.s, c->comment.len);
			if (status != ANLZ_OK)
				break;
		}
		put_be32(entry.data + 24, (uint32_t)(entry.len - sizeof(fixed)));
		if (o->hot) {
			color[0] = hot_cue_color(c);
			uint32_t rgb = palette[color[0] - 1];
			color[1] = (uint8_t)(rgb >> 16);
			color[2] = (uint8_t)(rgb >> 8);
			color[3] = (uint8_t)rgb;
		}
		buf_add(&entry, color, sizeof(color));
		// Where to seek to in the compressed audio. Not known here; rekordbox also writes
		// zeros when it does not know.
		buf_add_zeros(&entry, 40);
		if (entry.failed) {
			status = ANLZ_ERR_MEMORY;
			break;
		}
		anlz_section_write(&body, "PCP2", head, sizeof(head), entry.data, entry.len);
	}
	put_be32(h, o->hot);
	put_be16(h + 4, (uint16_t)o->count);
	anlz_section_write(out, "PCO2", h, sizeof(h), body.data, body.len);
	if (body.failed)
		status = ANLZ_ERR_MEMORY;
	buf_free(&body);
	buf_free(&entry);
	return status;
}

// ---------------------------------------------------------------------------------------
// Writing: sections from the sources
// ---------------------------------------------------------------------------------------

struct writer {
	const struct analysis *a;
	bool drive_ok[ANALYSIS_FILES];
	enum anlz_status status;
};

static void fail(struct writer *w, enum anlz_status status)
{
	if (w->status == ANLZ_OK)
		w->status = status;
}

static bool find_in(const struct analysis_bytes *file, const char *tag, struct anlz_section *s)
{
	size_t at = 0;

	while (anlz_next(file->data, file->len, &at, s)) {
		if (strcmp(s->tag, tag) == 0)
			return true;
	}
	return false;
}

static bool find_rekordbox(const struct writer *w, const char *tag, struct anlz_section *s)
{
	for (size_t i = 0; i < ANALYSIS_FILES; i++) {
		if (find_in(&w->a->rekordbox[i], tag, s))
			return true;
	}
	return false;
}

static bool find_drive(const struct writer *w, const char *tag, struct anlz_section *s)
{
	for (size_t i = 0; i < ANALYSIS_FILES; i++) {
		if (w->drive_ok[i] && find_in(&w->a->drive[i], tag, s))
			return true;
	}
	return false;
}

// A section that belongs to the beat grid.
static bool find_grid(const struct writer *w, const char *tag, struct anlz_section *s)
{
	return w->a->grid_same && find_rekordbox(w, tag, s);
}

// Copies a section that depends on the audio only.
static bool copy_audio(struct writer *w, struct buf *out, const char *tag)
{
	struct anlz_section s;

	if (!find_rekordbox(w, tag, &s) && !find_drive(w, tag, &s))
		return false;
	buf_add(out, s.data, s.len);
	return true;
}

// ---------------------------------------------------------------------------------------
// Writing: waveforms
// ---------------------------------------------------------------------------------------

// `fields`: the header of the section, as `count` numbers.
static void write_wave(struct writer *w, struct buf *out, const char *tag, const uint32_t *fields, size_t count, const uint8_t *data, size_t len)
{
	uint8_t h[12];

	if (copy_audio(w, out, tag))
		return;
	if (!w->a->wave || !data) {
		fail(w, ANLZ_ERR_WAVE);
		return;
	}
	for (size_t i = 0; i < count; i++)
		put_be32(h + 4 * i, fields[i]);
	anlz_section_write(out, tag, h, 4 * count, data, len);
}

// Waveforms of the whole track.
static void write_overview(struct writer *w, struct buf *out, const char *tag)
{
	static const struct analysis_wave none = { 0 };
	const struct analysis_wave *v = w->a->wave ? w->a->wave : &none;

	if (strcmp(tag, "PWAV") == 0)
		write_wave(w, out, tag, (uint32_t[]){ WAVE_BLUE, 0x00010000 }, 2, v->blue, WAVE_BLUE);
	else if (strcmp(tag, "PWV2") == 0)
		write_wave(w, out, tag, (uint32_t[]){ WAVE_SMALL, 0x00010000 }, 2, v->small, WAVE_SMALL);
	else if (strcmp(tag, "PWV4") == 0)
		write_wave(w, out, tag, (uint32_t[]){ 6, WAVE_COLUMNS, 0 }, 3, v->rgb, WAVE_COLUMNS * 6);
	else
		write_wave(w, out, tag, (uint32_t[]){ 3, WAVE_COLUMNS }, 2, v->bands, WAVE_COLUMNS * 3);
}

// Detailed waveforms: bytes per column, columns, 150 per second and a kind.
static void write_detail(struct writer *w, struct buf *out, const char *tag)
{
	static const struct analysis_wave none = { 0 };
	const struct analysis_wave *v = w->a->wave ? w->a->wave : &none;

	if (strcmp(tag, "PWV3") == 0)
		write_wave(w, out, tag, (uint32_t[]){ 1, (uint32_t)v->blue_count, 0x00960000 }, 3, v->blue_detail, v->blue_count);
	else if (strcmp(tag, "PWV5") == 0)
		write_wave(w, out, tag, (uint32_t[]){ 2, (uint32_t)v->detail_count, 0x00960305 }, 3, v->rgb_detail, v->detail_count * 2);
	else
		write_wave(w, out, tag, (uint32_t[]){ 3, (uint32_t)v->detail_count, 0x00960000 }, 3, v->bands_detail, v->detail_count * 3);
}

static void write_gain(struct writer *w, struct buf *out)
{
	uint8_t body[6];

	if (copy_audio(w, out, "PWVC"))
		return;
	if (!w->a->wave) {
		fail(w, ANLZ_ERR_WAVE);
		return;
	}
	for (size_t i = 0; i < 3; i++)
		put_be16(body + 2 * i, w->a->wave->gain[i]);
	anlz_section_write(out, "PWVC", (const uint8_t[]){ 0, 0 }, 2, body, sizeof(body));
}

// ---------------------------------------------------------------------------------------
// Writing: the rest
// ---------------------------------------------------------------------------------------

// PVBR, the seek index: 400 zeros and the length in samples, which is for MP3 files only.
static void write_seek_index(struct writer *w, struct buf *out)
{
	const struct text path = w->a->path;
	const uint64_t samples = w->a->samples;
	uint8_t body[1604] = { 0 };
	bool mp3 = path.len >= 4 && path.s[path.len - 4] == '.' && (path.s[path.len - 3] | 0x20) == 'm' && (path.s[path.len - 2] | 0x20) == 'p' && path.s[path.len - 1] == '3';

	if (copy_audio(w, out, "PVBR"))
		return;
	if (mp3)
		put_be32(body + 1600, samples > UINT32_MAX ? UINT32_MAX : (uint32_t)samples);
	anlz_section_write(out, "PVBR", (const uint8_t[]){ 0, 0, 0, 0 }, 4, body, sizeof(body));
}

// PQTZ in the .DAT file, and PQT2 in the .EXT file, which must agree.
static void write_grid(struct writer *w, struct buf *dat, struct buf *ext)
{
	const struct analysis *a = w->a;
	struct anlz_section s;
	size_t count = a->beat_count;
	bool own = !find_grid(w, "PQTZ", &s) || anlz_beats_count(&s, &count) != ANLZ_OK;

	if (own)
		count = a->beat_count;

	struct anlz_beat *beats = calloc(count + 1, sizeof(*beats));
	uint16_t *rest = calloc(count + 1, sizeof(*rest));
	struct buf made = { 0 };
	if (!beats || !rest) {
		fail(w, ANLZ_ERR_MEMORY);
		goto done;
	}
	for (size_t i = 0; i < count; i++) {
		if (own) {
			beats[i] = (struct anlz_beat){ a->beats[i].beat, tempo(a->beats[i].bpm), whole_ms(a->beats[i].us) };
			rest[i] = rest_us(a->beats[i].us);
		} else {
			beats[i] = anlz_beat_at(&s, i);
		}
	}
	if (own)
		anlz_beats_write(dat, beats, count);
	else
		buf_add(dat, s.data, s.len);

	anlz_beats_ext_write(&made, beats, rest, count);
	if (find_grid(w, "PQT2", &s) && grid_ext_kind(&s, &made, count) != GRID_EXT_OTHER) {
		made.len = 0;
		buf_add(&made, s.data, s.len);
	} else if (count == 0) {
		made.len = 0;
	}
	if (made.failed) {
		fail(w, ANLZ_ERR_MEMORY);
	} else if (made.len) {
		put_be32(made.data + GRID_EXT_BAR, a->bar_start <= count ? a->bar_start : 0);
		buf_add(ext, made.data, made.len);
	}
done:
	buf_free(&made);
	free(beats);
	free(rest);
}

static void write_phrases(struct writer *w, struct buf *out)
{
	struct analysis_bytes p = w->a->phrases;
	struct anlz_section s;
	size_t at = out->len;

	if (find_grid(w, "PSSI", &s))
		p = (struct analysis_bytes){ s.data, s.len };
	buf_add(out, p.data, p.len);
	if (!out->failed && p.len && !anlz_phrases_masked(p.data, p.len))
		anlz_phrases_mask(out->data + at, p.len);
}

// On a drive the vocal levels are scrambled, and the top bit at 12 says so. Levels in another
// form are left out: a player would read them wrongly.
static bool vocals_fit(const uint8_t *data, size_t len)
{
	return len >= 24 && memcmp(data, "PVDI", 4) == 0 && data[12] & 0x80;
}

static void write_vocals(struct writer *w, struct buf *out)
{
	const struct analysis_bytes given = w->a->vocals;
	struct anlz_section s;

	if ((find_rekordbox(w, "PVDI", &s) && vocals_fit(s.data, s.len)) || (find_drive(w, "PVDI", &s) && vocals_fit(s.data, s.len)))
		buf_add(out, s.data, s.len);
	else if (vocals_fit(given.data, given.len))
		buf_add(out, given.data, given.len);
}

// Sections of a newer rekordbox, or of another program, stay in their file.
static void copy_unknown(struct writer *w, struct buf *out, size_t file)
{
	static const char known[][5] = {
		"PPTH", "PVBR", "PQTZ", "PWAV", "PWV2", "PCOB", "PWV3", "PCO2",
		"PQT2", "PWV5", "PWV4", "PSSI", "PWV7", "PWV6", "PWVC", "PVDI",
	};
	const struct analysis_bytes *f = &w->a->drive[file];
	struct anlz_section s;
	size_t at = 0;

	while (w->drive_ok[file] && anlz_next(f->data, f->len, &at, &s)) {
		bool found = false;

		for (size_t i = 0; i < sizeof(known) / sizeof(*known); i++)
			found = found || strcmp(s.tag, known[i]) == 0;
		if (!found)
			buf_add(out, s.data, s.len);
	}
}

enum anlz_status analysis_write(struct buf out[ANALYSIS_FILES], const struct analysis *a)
{
	struct writer w = { .a = a };
	struct buf *dat = &out[ANALYSIS_DAT];
	struct buf *ext = &out[ANALYSIS_EXT];
	struct buf *ex2 = &out[ANALYSIS_2EX];
	struct buf grid_ext = { 0 };
	struct cue_order hot = { 0 };
	struct cue_order memory = { 0 };

	if (!order_cues(&hot, a, true) || !order_cues(&memory, a, false)) {
		free(hot.list);
		return ANLZ_ERR_MEMORY;
	}
	for (size_t i = 0; i < ANALYSIS_FILES; i++) {
		size_t at;

		w.drive_ok[i] = a->drive[i].len && anlz_check(a->drive[i].data, a->drive[i].len, &at) == ANLZ_OK;
		anlz_begin(&out[i]);
		fail(&w, anlz_path_write(&out[i], a->path.s, a->path.len));
	}

	// The order of the sections is rekordbox's.
	write_seek_index(&w, dat);
	write_grid(&w, dat, &grid_ext);
	write_overview(&w, dat, "PWAV");
	write_overview(&w, dat, "PWV2");
	write_cues(dat, &hot, false);
	write_cues(dat, &memory, false);

	write_detail(&w, ext, "PWV3");
	write_cues(ext, &hot, true);
	write_cues(ext, &memory, true);
	fail(&w, write_cues_ext(ext, a, &hot));
	fail(&w, write_cues_ext(ext, a, &memory));
	buf_add(ext, grid_ext.data, grid_ext.len);
	write_detail(&w, ext, "PWV5");
	write_overview(&w, ext, "PWV4");
	write_phrases(&w, ext);

	write_detail(&w, ex2, "PWV7");
	write_overview(&w, ex2, "PWV6");
	write_gain(&w, ex2);
	write_vocals(&w, ex2);

	if (grid_ext.failed)
		fail(&w, ANLZ_ERR_MEMORY);
	for (size_t i = 0; i < ANALYSIS_FILES; i++) {
		copy_unknown(&w, &out[i], i);
		fail(&w, anlz_finish(&out[i]));
	}
	buf_free(&grid_ext);
	free(hot.list);
	free(memory.list);
	return w.status;
}

// ---------------------------------------------------------------------------------------
// Reading cues
// ---------------------------------------------------------------------------------------

// Smallest entries that hold all fields that are read.
#define CUE_LEN 40
#define CUE_EXT_LEN 44

// The entries of a cue list are sections inside it.
static bool next_entry(const struct anlz_section *list, size_t *at, const uint8_t **entry, size_t *len)
{
	if (*at == 0)
		*at = list->header_len;
	if (*at > list->len || list->len - *at < 12)
		return false;

	size_t total = get_be32(list->data + *at + 8);
	if (total < 12 || total > list->len - *at)
		return false;
	*entry = list->data + *at;
	*len = total;
	*at += total;
	return true;
}

// The fields both kinds of entries have: slot at 12, and kind, start and end from `at` on.
static struct analysis_cue *add_cue(struct analysis_cues *cues, const uint8_t *entry, size_t at)
{
	const uint32_t slot = get_be32(entry + 12);
	const uint32_t end = get_be32(entry + at + 8);
	struct analysis_cue *c;

	// Points and loops; other kinds are not known.
	if (entry[at] != 1 && entry[at] != 2)
		return NULL;
	c = &cues->list[cues->count++];
	c->slot = slot == 0 ? CUE_MEMORY : slot <= INT32_MAX ? (int)slot - 1 : INT32_MAX;
	c->start_us = (uint64_t)get_be32(entry + at + 4) * 1000;
	if (entry[at] == 2 && end != NO_END)
		c->end_us = (uint64_t)end * 1000;
	return c;
}

static void read_cue_ext(struct analysis_cues *cues, const uint8_t *e, size_t len)
{
	if (len < CUE_EXT_LEN || memcmp(e, "PCP2", 4) != 0)
		return;

	struct analysis_cue *c = add_cue(cues, e, 16);
	if (!c)
		return;
	const uint16_t start = get_be16(e + 30);
	const uint16_t end = get_be16(e + 32);
	c->start_us += start < 1000 ? start : 0;
	if (c->end_us)
		c->end_us += end < 1000 ? end : 0;

	const size_t text = get_be32(e + 40);
	const size_t left = len - CUE_EXT_LEN;
	if (c->slot == CUE_MEMORY)
		c->color = e[28];
	else if (text < left)
		c->color = e[CUE_EXT_LEN + text];
	if (text > left)
		return;

	size_t units = 0;
	size_t from = cues->comments.len;
	while (units < text / 2 && get_be16(e + CUE_EXT_LEN + 2 * units) != 0)
		units++;
	buf_add_utf16_lossy(&cues->comments, e + CUE_EXT_LEN, units, true);
	if (cues->comments.len > from)
		c->comment = (struct text){ (const char *)cues->comments.data + from, cues->comments.len - from };
}

static void read_cue(struct analysis_cues *cues, const uint8_t *e, size_t len)
{
	if (len < CUE_LEN || memcmp(e, "PCPT", 4) != 0)
		return;

	struct analysis_cue *c = add_cue(cues, e, 28);
	if (c)
		c->active_loop = get_be32(e + 16) == 4;
}

// Returns whether the file has a list with this tag.
static bool read_lists(struct analysis_cues *cues, struct analysis_bytes file, const char *tag, void (*read)(struct analysis_cues *, const uint8_t *, size_t))
{
	struct anlz_section s;
	size_t at = 0;
	bool found = false;

	while (anlz_next(file.data, file.len, &at, &s)) {
		const uint8_t *entry;
		size_t len;
		size_t pos = 0;

		if (strcmp(s.tag, tag) != 0)
			continue;
		found = true;
		while (next_entry(&s, &pos, &entry, &len))
			read(cues, entry, len);
	}
	return found;
}

// The list with names does not say which loops are active; the old one does.
static void find_active(struct analysis_cues *cues, struct analysis_bytes dat)
{
	const size_t count = cues->count;

	// The old list goes behind the other one for a moment.
	read_lists(cues, dat, "PCOB", read_cue);
	for (size_t k = count; k < cues->count; k++) {
		const struct analysis_cue *old = &cues->list[k];

		for (size_t i = 0; i < count && old->active_loop && old->end_us; i++) {
			struct analysis_cue *c = &cues->list[i];

			// The old list has whole milliseconds.
			if (c->slot == old->slot && c->start_us / 1000 == old->start_us / 1000 && c->end_us / 1000 == old->end_us / 1000)
				c->active_loop = true;
		}
	}
	cues->count = count;
}

enum anlz_status analysis_read_cues(struct analysis_cues *cues, struct analysis_bytes ext, struct analysis_bytes dat)
{
	// Room for all there can be, so that nothing moves: a character of 2 bytes takes at most
	// 3 in UTF-8.
	cues->list = calloc(ext.len / CUE_EXT_LEN + dat.len / CUE_LEN + 1, sizeof(*cues->list));
	if (!cues->list || !buf_reserve(&cues->comments, ext.len / 2 * 3 + 1))
		return ANLZ_ERR_MEMORY;
	if (read_lists(cues, ext, "PCO2", read_cue_ext))
		find_active(cues, dat);
	else
		read_lists(cues, dat, "PCOB", read_cue);
	return ANLZ_OK;
}

void analysis_free_cues(struct analysis_cues *cues)
{
	free(cues->list);
	buf_free(&cues->comments);
	*cues = (struct analysis_cues){ 0 };
}

// ---------------------------------------------------------------------------------------
// Folder
// ---------------------------------------------------------------------------------------

// Found by the author of rhythmbox-to-pioneer-xdj-exporter (posterity/WAVEFORMS.md there), and
// described in rekordcrate's src/device/layout.rs.
enum anlz_status analysis_folder(struct buf *out, struct text path)
{
	static const uint8_t bits[] = { 0, 2, 6, 7, 9, 13, 16 };
	struct buf utf16 = { 0 };
	enum anlz_status status = anlz_text_write(&utf16, path.s, path.len);
	uint32_t hash = 0;
	uint32_t group = 0;
	char name[48];

	// The text ends with a NUL, which does not count.
	for (size_t i = 0; status == ANLZ_OK && i + 2 < utf16.len; i += 2) {
		uint32_t unit = get_be16(utf16.data + i);

		hash = hash * 0x5bc9 + unit;
		hash = hash * 0x93b5 + unit;
	}
	buf_free(&utf16);
	if (status != ANLZ_OK)
		return status;
	hash %= 200003;
	for (uint32_t i = 0; i < sizeof(bits); i++)
		group |= (hash >> bits[i] & 1) << i;

	int len = snprintf(name, sizeof(name), "/PIONEER/USBANLZ/P%03X/%08X", (unsigned)group, (unsigned)hash);
	buf_add(out, name, (size_t)len);
	return out->failed ? ANLZ_ERR_MEMORY : ANLZ_OK;
}

// ---------------------------------------------------------------------------------------
// Code for a list of cues
// ---------------------------------------------------------------------------------------

static int by_line(const void *a, const void *b)
{
	const struct text *x = a;
	const struct text *y = b;
	const size_t n = x->len < y->len ? x->len : y->len;
	const int order = memcmp(x->s, y->s, n);

	return order ? order : (x->len > y->len) - (x->len < y->len);
}

bool analysis_cues_code(char code[CUES_CODE], const struct analysis_cues *cues)
{
	struct text *lines = calloc(cues->count + 1, sizeof(*lines));
	struct buf all = { 0 };
	uint64_t hash = UINT64_C(0xcbf29ce484222325);

	// The buffer can move while it grows: only the lengths are kept at first.
	for (size_t i = 0; lines && i < cues->count; i++) {
		const struct analysis_cue *c = &cues->list[i];
		const size_t from = all.len;
		char s[96];
		int len = snprintf(s, sizeof(s), "%c%d:%llu:%lld:%u:", c->slot == CUE_MEMORY ? 'M' : 'H', c->slot, (unsigned long long)(c->start_us / 1000),
				   c->end_us > c->start_us ? (long long)(c->end_us / 1000) : -1, (unsigned)c->color);

		buf_add(&all, s, (size_t)len);
		buf_add(&all, c->comment.s, c->comment.len);
		lines[i].len = all.len - from;
	}

	bool ok = lines && !all.failed;
	for (size_t i = 0, at = 0; ok && i < cues->count; i++) {
		lines[i].s = (const char *)all.data + at;
		at += lines[i].len;
	}
	if (ok)
		qsort(lines, cues->count, sizeof(*lines), by_line);
	for (size_t i = 0; ok && i < cues->count; i++) {
		if (i)
			hash = (hash ^ 0x1f) * UINT64_C(0x100000001b3);
		for (size_t k = 0; k < lines[i].len; k++)
			hash = (hash ^ (uint8_t)lines[i].s[k]) * UINT64_C(0x100000001b3);
	}
	snprintf(code, CUES_CODE, "%016llx", (unsigned long long)hash);
	free(lines);
	buf_free(&all);
	return ok;
}

bool analysis_cues_code_written(char code[CUES_CODE], const struct analysis_cue *list, size_t count)
{
	const struct analysis a = { .cues = list, .cue_count = count };
	struct cue_order hot = { 0 };
	struct cue_order memory = { 0 };
	struct analysis_cues back = { 0 };
	struct buf ext = { 0 };

	anlz_begin(&ext);
	bool ok = order_cues(&hot, &a, true) && order_cues(&memory, &a, false) &&
		  write_cues_ext(&ext, &a, &hot) == ANLZ_OK && write_cues_ext(&ext, &a, &memory) == ANLZ_OK && anlz_finish(&ext) == ANLZ_OK &&
		  analysis_read_cues(&back, (struct analysis_bytes){ ext.data, ext.len }, (struct analysis_bytes){ 0 }) == ANLZ_OK && analysis_cues_code(code, &back);

	analysis_free_cues(&back);
	buf_free(&ext);
	free(hot.list);
	free(memory.list);
	return ok;
}
