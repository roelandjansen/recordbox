//
// Prints what the C code makes of a file. tests/rustref prints the same from the app's own
// code; tests/parity.sh compares the two.
//

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "../src/analysis.h"
#include "../src/drive.h"
#include "../src/file.h"
#include "../src/grid.h"
#include "../src/library.h"
#include "../src/notes.h"
#include "../src/pdb.h"
#include "../src/rewrite.h"
#include "../src/settings.h"

static void hex(const uint8_t *p, size_t n)
{
	for (size_t i = 0; i < n; i++)
		printf("%02x", p[i]);
}

static void rows(const struct buf *f)
{
	struct pdb db;

	if (pdb_open(&db, f->data, f->len) != PDB_OK)
		return;
	for (size_t t = 0; t < db.table_count; t++) {
		struct pdb_iter it;

		pdb_rows(&it, &db, db.tables[t].type);
		while (pdb_next(&it)) {
			printf("%u ", (unsigned)it.type);
			hex(it.row, it.len);
			printf("\n");
		}
	}
}

// Reads a string at every offset of the file.
static void decode(const struct buf *f)
{
	struct buf s = { 0 };

	for (size_t at = 0; at < f->len; at++) {
		uint64_t h = 0xcbf29ce484222325;

		s.len = 0;
		pdb_string_read(&s, f->data, f->len, at);
		for (size_t i = 0; i < s.len; i++)
			h = (h ^ s.data[i]) * 0x100000001b3;
		printf("%zu %zu %016llx\n", at, s.len, (unsigned long long)h);
	}
	buf_free(&s);
}

// Encodes every line of the file.
static void encode(const struct buf *f)
{
	size_t at = 0;

	while (at < f->len) {
		const char *line = (const char *)f->data + at;
		const char *end = memchr(line, '\n', f->len - at);
		size_t n = end ? (size_t)(end - line) : f->len - at;
		struct buf s = { 0 };

		if (pdb_string_write(&s, line, n) != PDB_OK)
			printf("error");
		hex(s.data, s.len);
		printf(" ");
		s.len = 0;
		pdb_isrc_write(&s, line, n);
		hex(s.data, s.len);
		printf("\n");
		buf_free(&s);
		at += n + 1;
	}
}

static int rewrite(const struct buf *f, const char *to)
{
	struct buf out = { 0 };
	struct pdb db;
	int ok = pdb_open(&db, f->data, f->len) == PDB_OK && pdb_rewrite(&out, &db, PDB_COLUMNS) == PDB_OK && file_write_new(to, &out);

	buf_free(&out);
	return ok ? 0 : 1;
}

//
// Libraries: read, changed in the way `mode` says, and written again
//

// `s`, `count` times.
static struct text repeat(struct library *lib, const char *s, size_t count)
{
	struct buf b = { 0 };

	for (size_t i = 0; i < count; i++)
		buf_add(&b, s, strlen(s));

	struct text t = library_text(lib, b.data, b.len);
	buf_free(&b);
	return t;
}

static struct text numbered(struct library *lib, const char *name, unsigned n)
{
	char s[32];
	int len = snprintf(s, sizeof(s), "%s %u", name, n);

	return library_text(lib, s, (size_t)len);
}

static void make_odd(struct library *lib)
{
	const struct text paths[] = { TEXT("/Contents/a/b.mp3"), TEXT("/Contents/a/."), TEXT("/Contents/a/.."), TEXT("/"), TEXT(""), TEXT("/Contents//c.wav//") };
	const struct text artists[] = { TEXT(""), TEXT(" \u3000\t"), TEXT("Various"), TEXT("Ünïcødé") };

	for (size_t i = 0; i < lib->track_count; i++) {
		struct lib_track *t = &lib->tracks[i];

		t->album = numbered(lib, "Album", t->id % 7);
		t->album_artist = artists[t->id % 4];
		t->genre = TEXT("\u00a0");
		t->file_path = paths[t->id % 6];
		t->comment = repeat(lib, "é", 300);
		t->message = repeat(lib, "𝄞", 300);
		t->lyricist = repeat(lib, "𝄞", t->id % 300);
		t->mix_name = repeat(lib, "x", 300);
		t->release_date = repeat(lib, "é", 255);
		t->title = repeat(lib, "𝄞", 255);
		t->autoload = t->id % 2;
	}
	lib->device_name = repeat(lib, "é", 70);
	lib->has_color_names = true;
	for (unsigned i = 0; i < TRACK_COLORS; i++)
		lib->color_names[i] = numbered(lib, "Colour", i + 1);
}

static bool change(struct library *lib, const char *mode)
{
	static const uint16_t categories[] = { 18, 1, 1, 2, 99, 1, 20 };
	static const uint16_t sorts[] = { 3, 25, 8, 8, 99 };

	if (strcmp(mode, "new") == 0) {
		for (size_t i = 0; i < lib->track_count; i++)
			lib->tracks[i].from_drive = false;
	} else if (strcmp(mode, "odd") == 0) {
		make_odd(lib);
	} else if (strcmp(mode, "browse") == 0) {
		lib->has_browse = true;
		lib->browse = (struct lib_browse){ categories, sizeof(categories) / 2, sorts, sizeof(sorts) / 2 };
	} else {
		return strcmp(mode, "keep") == 0 || strcmp(mode, "repeat") == 0;
	}
	return true;
}

static int library(struct buf *f, const char *to, const char *mode)
{
	char date[16];
	time_t now = time(NULL);
	size_t date_len = strftime(date, sizeof(date), "%Y-%m-%d", localtime(&now));
	enum pdb_status status = PDB_OK;

	for (int i = 0; i < (strcmp(mode, "repeat") == 0 ? 120 : 1) && status == PDB_OK; i++) {
		struct library lib = { 0 };
		struct buf out = { 0 };

		status = library_read(&lib, f->data, f->len);
		if (status == PDB_OK && !change(&lib, mode))
			status = PDB_ERR_TEXT;
		if (status == PDB_OK)
			status = library_write(&out, &lib, (struct text){ date, date_len });
		library_free(&lib);
		buf_free(f);
		*f = out;
	}
	if (status != PDB_OK)
		fprintf(stderr, "%s\n", pdb_strerror(status));
	return status == PDB_OK && file_write_new(to, f) ? 0 : 1;
}

//
// My Tags: read beside the library they belong to, given to the tracks in mode "set", and
// written; twice, so that what was written is read as well
//

static int by_value(const void *a, const void *b)
{
	const uint32_t *x = a;
	const uint32_t *y = b;

	return (*x > *y) - (*x < *y);
}

static void set_tags(struct library *lib)
{
	uint32_t *all = library_ids(lib, lib->tag_count);
	size_t n = 0;

	for (size_t i = 0; all && i < lib->tag_count; i++) {
		if (!lib->tags[i].category)
			all[n++] = lib->tags[i].id;
	}
	if (n == 0)
		return;
	qsort(all, n, sizeof(*all), by_value);
	for (size_t i = 0; i < lib->track_count; i++) {
		struct lib_track *t = &lib->tracks[i];

		t->tag_count = 1 + t->id % 5;
		t->tags = library_ids(lib, t->tag_count);
		for (size_t k = 0; t->tags && k < t->tag_count; k++)
			t->tags[k] = all[(t->id * 3 + k * 7) % n];
	}
}

// Reads the file with another name or extension beside `path`.
static bool read_beside(const char *path, char after, const char *name, struct buf *f)
{
	const char *cut = strrchr(path, after);
	char other[4096];

	*f = (struct buf){ 0 };
	snprintf(other, sizeof(other), "%.*s%s", (int)(cut ? cut + 1 - path : 0), path, name);
	return file_read(other, f);
}

static int tags(struct buf *f, const char *path, const char *to, const char *mode)
{
	struct buf main_file;
	enum pdb_status status = read_beside(path, '/', "export.pdb", &main_file) ? PDB_OK : PDB_ERR_HEADER;

	for (int i = 0; i < 2 && status == PDB_OK; i++) {
		struct library lib = { 0 };
		struct buf out = { 0 };

		status = library_read(&lib, main_file.data, main_file.len);
		if (status == PDB_OK)
			status = library_read_tags(&lib, f->data, f->len);
		if (i == 0 && strcmp(mode, "set") == 0)
			set_tags(&lib);
		if (status == PDB_OK)
			status = library_write_tags(&out, &lib);
		library_free(&lib);
		buf_free(f);
		*f = out;
	}
	buf_free(&main_file);
	if (status != PDB_OK)
		fprintf(stderr, "%s\n", pdb_strerror(status));
	return status == PDB_OK && file_write_new(to, f) ? 0 : 1;
}

//
// Analysis files: made from the ones in a folder in the way `mode` says, and written one after
// the other
//

#define BEATS 400
#define CUES 60

static uint8_t pattern[8192];

static void make_beats(struct analysis_beat *beats)
{
	for (uint64_t i = 0; i < BEATS; i++) {
		beats[i].us = 120123 + i * 468750 + i % 5 * 7;
		beats[i].bpm = 128.0 + (double)(i / 100) * 0.333;
		beats[i].beat = (uint8_t)(i % 4 + 1);
	}
}

static void make_cues(struct analysis_cue *cues)
{
	const struct text comments[] = { TEXT(""), TEXT("Drop"), TEXT("é𝄞"), TEXT(" ") };

	for (uint64_t i = 0; i < CUES; i++) {
		struct analysis_cue *c = &cues[i];

		c->slot = i % 2 == 0 ? CUE_MEMORY : (int)(i % 10);
		c->start_us = 1000000 + i * 7919 % 200 * 468750 + i * 13;
		c->end_us = i % 3 == 0 ? c->start_us + ((UINT64_C(468750) << i % 17) >> 7) + i % 4 * 300 : 0;
		c->color = (uint8_t)(i % 2 == 0 ? i % 9 : i * 3 % 70);
		c->comment = comments[i % 4];
		c->active_loop = i % 6 == 0;
	}
}

// The beats of a .DAT file; NULL when it has none.
static struct analysis_beat *read_beats(const struct buf *dat, size_t *count)
{
	struct anlz_section s;
	size_t at = 0;

	while (anlz_next(dat->data, dat->len, &at, &s)) {
		if (strcmp(s.tag, "PQTZ") != 0 || anlz_beats_count(&s, count) != ANLZ_OK)
			continue;

		struct analysis_beat *beats = calloc(*count + 1, sizeof(*beats));
		for (size_t i = 0; beats && i < *count; i++) {
			struct anlz_beat b = anlz_beat_at(&s, i);

			beats[i] = (struct analysis_beat){ (uint64_t)b.ms * 1000, b.bpm100 / 100.0, (uint8_t)b.beat };
		}
		return beats;
	}
	return NULL;
}

// The app reads whole milliseconds only.
static void cut_cues(struct analysis_cues *cues)
{
	for (size_t i = 0; i < cues->count; i++) {
		cues->list[i].start_us -= cues->list[i].start_us % 1000;
		cues->list[i].end_us -= cues->list[i].end_us % 1000;
	}
}

static int analysis(const struct buf *f, const char *path, const char *to, const char *mode)
{
	static const uint8_t phrases_head[20] = { 'P', 'S', 'S', 'I', 0, 0, 0, 0x20, 0, 0, 0, 0x50, 0, 0, 0, 0x18, 0, 2, 0, 2 };
	const bool own = strcmp(mode, "own") == 0;
	const bool from_library = strcmp(mode, "library") == 0;
	const bool new_cues = strcmp(mode, "new cues") == 0;
	const bool old_cues = strcmp(mode, "old cues") == 0;
	const struct analysis_wave wave = {
		.blue = pattern, .small = pattern, .rgb = pattern, .bands = pattern,
		.blue_detail = pattern, .blue_count = 1230,
		.rgb_detail = pattern, .bands_detail = pattern, .detail_count = 1234,
		.gain = { 91, 138, 396 },
	};
	struct analysis_beat beats[BEATS];
	struct analysis_cue made[CUES];
	struct analysis_cues cues = { 0 };
	struct analysis_beat *beats_read = NULL;
	struct buf files[ANALYSIS_FILES] = { { 0 } };
	struct buf out[ANALYSIS_FILES] = { { 0 } };
	struct buf all = { 0 };
	uint8_t phrases[80];

	for (size_t i = 0; i < sizeof(pattern); i++)
		pattern[i] = (uint8_t)(i * 7 + i / 251);
	memcpy(phrases, phrases_head, sizeof(phrases_head));
	memcpy(phrases + sizeof(phrases_head), pattern, sizeof(phrases) - sizeof(phrases_head));
	make_beats(beats);
	make_cues(made);

	struct analysis a = {
		.path = own ? TEXT("/Contents/Ünï/𝄞.MP3") : TEXT("/Contents/a.wav"),
		.samples = 12345678,
		.beats = beats, .beat_count = BEATS, .bar_start = 6,
		.cues = made, .cue_count = CUES,
		.wave = &wave,
		.grid_same = from_library,
	};
	buf_add(&files[ANALYSIS_DAT], f->data, f->len);
	bool ok = read_beside(path, '.', "EXT", &files[ANALYSIS_EXT]) && read_beside(path, '.', "2EX", &files[ANALYSIS_2EX]);

	struct analysis_bytes given[ANALYSIS_FILES];
	for (size_t i = 0; i < ANALYSIS_FILES; i++)
		given[i] = (struct analysis_bytes){ files[i].data, files[i].len };
	if (own || new_cues || old_cues) {
		a.phrases = (struct analysis_bytes){ phrases, sizeof(phrases) };
	} else if (strcmp(mode, "drive") == 0) {
		memcpy(a.drive, given, sizeof(given));
	} else if (from_library || strcmp(mode, "moved") == 0) {
		memcpy(a.rekordbox, given, sizeof(given));
	} else if (strcmp(mode, "read") == 0) {
		ok = ok && analysis_read_cues(&cues, given[ANALYSIS_EXT], given[ANALYSIS_DAT]) == ANLZ_OK;
		cut_cues(&cues);
		beats_read = read_beats(f, &a.beat_count);
		ok = ok && beats_read;
		a.beats = beats_read;
		a.cues = cues.list;
		a.cue_count = cues.count;
	} else {
		ok = false;
	}

	enum anlz_status status = ok ? analysis_write(out, &a) : ANLZ_ERR_HEADER;
	if (status == ANLZ_OK && (new_cues || old_cues)) {
		// The cues that were written, read from the list with names or from the old one.
		struct analysis_bytes ext = { out[ANALYSIS_EXT].data, new_cues ? out[ANALYSIS_EXT].len : 0 };
		struct analysis_bytes dat = { out[ANALYSIS_DAT].data, out[ANALYSIS_DAT].len };

		status = analysis_read_cues(&cues, ext, dat);
		cut_cues(&cues);
		a.cues = cues.list;
		a.cue_count = cues.count;
		for (size_t i = 0; i < ANALYSIS_FILES; i++)
			buf_free(&out[i]);
		if (status == ANLZ_OK)
			status = analysis_write(out, &a);
	}
	if (status != ANLZ_OK)
		fprintf(stderr, "%s\n", anlz_strerror(status));
	for (size_t i = 0; i < ANALYSIS_FILES; i++) {
		buf_add(&all, out[i].data, out[i].len);
		buf_free(&out[i]);
		buf_free(&files[i]);
	}
	analysis_free_cues(&cues);
	free(beats_read);
	ok = status == ANLZ_OK && file_write_new(to, &all);
	buf_free(&all);
	return ok ? 0 : 1;
}

//
// Settings: a file as it is written, and one over the file of a drive that keeps what is not
// known. Every known setting is changed.
//

static int settings(const struct buf *f, const char *path)
{
	struct settings s;
	struct buf out = { 0 };
	struct text name = text_file_name((struct text){ path, strlen(path) });

	for (enum settings_file file = 0; file < SETTINGS_FILES; file++) {
		const char *own = settings_file_name(file);

		settings_init(&s);
		settings_write(&out, &s, file);
		for (size_t i = 0; i < SETTINGS_MAX; i++)
			s.values[file][i] = (uint8_t)~s.values[file][i];
		if (name.len == strlen(own) && memcmp(name.s, own, name.len) == 0 && settings_keep_unknown(&s, file, f->data, f->len))
			settings_write(&out, &s, file);
	}
	hex(out.data, out.len);
	printf("\n");
	buf_free(&out);
	return 0;
}

// Names on a drive, for every line of the file: artist, album and file name, with tabs between.
static void names(const struct buf *f)
{
	size_t at = 0;

	while (at < f->len) {
		const char *line = (const char *)f->data + at;
		const char *end = memchr(line, '\n', f->len - at);
		struct text part[3] = { { 0 } };
		struct buf out = { 0 };

		for (size_t i = 0; i < 3; i++) {
			const char *stop = i < 2 ? memchr(line, '\t', (size_t)(end - line)) : end;

			part[i] = (struct text){ line, (size_t)(stop - line) };
			line = stop + 1;
		}
		at = (size_t)(end + 1 - (const char *)f->data);

		drive_media_folder(&out, part[0], part[1]);
		buf_add_u8(&out, '/');
		drive_media_name(&out, part[2], (unsigned)(at % 3 * 7));

		size_t len = out.len;
		struct buf path = { 0 };
		buf_add(&path, out.data, out.len);
		buf_add_u8(&out, ' ');
		if (analysis_folder(&out, (struct text){ (const char *)path.data, path.len }) != ANLZ_OK)
			printf("error");
		fwrite(out.data, 1, out.len, stdout);
		printf(" %zu\n", len);
		buf_free(&out);
		buf_free(&path);
	}
}

static uint32_t random_state;

static size_t next_random(size_t n)
{
	random_state = random_state * 1664525 + 1013904223;
	return (random_state >> 8) % n;
}

// The files that are damaged do not count, as when tracks are imported.
static struct analysis_bytes whole(struct analysis_bytes file)
{
	size_t at;

	return anlz_check(file.data, file.len, &at) == ANLZ_OK ? file : (struct analysis_bytes){ 0 };
}

static void print_code(struct analysis_bytes ext, struct analysis_bytes dat)
{
	struct analysis_cues cues = { 0 };
	char code[CUES_CODE] = "error";

	if (analysis_read_cues(&cues, ext, dat) == ANLZ_OK)
		analysis_cues_code(code, &cues);
	printf(" %s", code);
	analysis_free_cues(&cues);
}

// What the app reads from a track's analysis files, for the files and for damaged copies.
static int reads(struct buf *dat, const char *path)
{
	struct place {
		size_t file;
		size_t at;
		size_t len;
	} places[32];
	struct buf ext = { 0 };
	struct buf *files[] = { dat, &ext };
	struct analysis_cue made[CUES];
	size_t count = 0;

	if (!read_beside(path, '.', "EXT", &ext))
		return 1;
	for (size_t i = 0; i < 2; i++) {
		struct anlz_section s;
		size_t at = 0;

		while (count < 32 && anlz_next(files[i]->data, files[i]->len, &at, &s)) {
			if (strcmp(s.tag, "PQTZ") == 0 || strcmp(s.tag, "PQT2") == 0 || strcmp(s.tag, "PCOB") == 0 || strcmp(s.tag, "PCO2") == 0)
				places[count++] = (struct place){ i, (size_t)(s.data - files[i]->data), s.len };
		}
	}

	random_state = 1;
	for (int round = 0; round < 3000; round++) {
		uint8_t *byte = NULL;
		uint8_t before = 0;

		if (round > 0) {
			const struct place *p = &places[next_random(count)];
			const size_t n = next_random(2) == 0 || p->len < 80 ? p->len : 80;
			byte = files[p->file]->data + p->at + next_random(n);
			const uint8_t values[] = { 0, 1, 0xff, (uint8_t)next_random(256) };
			before = *byte;
			*byte = values[next_random(4)];
		}

		const struct analysis_bytes d = { dat->data, dat->len };
		const struct analysis_bytes e = { ext.data, ext.len };
		struct grid grid = { 0 };
		if (grid_read(&grid, e, d) != ANLZ_OK) {
			printf("no grid");
		} else {
			uint64_t sum = 0;
			for (size_t i = 0; i < grid.count; i++)
				sum = (sum * 31 + grid.beats[i].us) * 31 + (uint64_t)(grid.beats[i].bpm * 100 + 0.5) * 8 + grid.beats[i].beat;
			printf("%zu %u %llx", grid.count, grid.bar_start, (unsigned long long)sum);
		}
		grid_free(&grid);
		print_code(whole(e), whole(d));
		print_code((struct analysis_bytes){ 0 }, whole(d));
		printf("\n");
		if (byte)
			*byte = before;
	}

	static const size_t counts[] = { 0, 1, 8, CUES };
	make_cues(made);
	for (size_t i = 0; i < sizeof(counts) / sizeof(*counts); i++) {
		char code[CUES_CODE] = "error";
		analysis_cues_code_written(code, made, counts[i]);
		printf("%s\n", code);
	}
	buf_free(&ext);
	return 0;
}

static int by_id(const void *a, const void *b)
{
	const struct node_link *x = a;
	const struct node_link *y = b;

	return (x->id > y->id) - (x->id < y->id);
}

static void print_note(const uint8_t *data, size_t len)
{
	struct buf out = { 0 };
	struct sync_note sync;
	uint8_t color;

	notes_background_read(&color, data, len);
	notes_background_write(&out, color);
	buf_add_u8(&out, '\n');
	if (notes_sync_read(&sync, data, len))
		notes_sync_write(&out, &sync);
	else
		buf_add(&out, "no sync", 7);
	notes_free_sync(&sync);
	fwrite(out.data, 1, out.len, stdout);
	printf("\n");
	buf_free(&out);

	struct records r = { 0 };
	struct library lib = { 0 };
	size_t count;

	records_read(&r, &lib, RECORD_NUMBERS, data, len);
	struct node_link *links = notes_read_links(&r, 0, &count);
	if (links)
		qsort(links, count, sizeof(*links), by_id);
	for (size_t i = 0; links && i < count; i++)
		printf("%lld %u\n", (long long)links[i].id, (unsigned)links[i].node);
	free(links);
	records_free(&r);
	library_free(&lib);
}

// Reads and writes each line of the file as the notes on a drive, and thousands of changed ones.
static void notes(const struct buf *f)
{
	static const char bytes[] = "{}[]\",:\\/ \n\x01\xc3u0123-.eEtfnlx";
	const size_t choices = sizeof(bytes) - 1;
	uint8_t line[1024];

	random_state = 1;
	for (size_t at = 0; at < f->len;) {
		const uint8_t *from = f->data + at;
		const uint8_t *end = memchr(from, '\n', f->len - at);
		const size_t len = (size_t)((end ? end : f->data + f->len) - from);

		at += len + 1;
		for (int round = 0; round < 3000 && len + 2 <= sizeof(line); round++) {
			size_t n = len;

			memcpy(line, from, len);
			for (size_t i = round ? 1 + next_random(2) : 0; i > 0; i--) {
				const size_t p = next_random(n);

				switch (next_random(3)) {
				case 0:
					line[p] = (uint8_t)bytes[next_random(choices)];
					break;
				case 1:
					memmove(line + p + 1, line + p, n++ - p);
					line[p] = (uint8_t)bytes[next_random(choices)];
					break;
				default:
					memmove(line + p, line + p + 1, --n - p);
				}
			}
			// The app takes only files that are UTF-8 as a whole, which the library sees by itself.
			print_note(line, n);
		}
	}
}

int main(int argc, char **argv)
{
	struct buf f = { 0 };
	int status = 0;

	if (argc == 3 && strcmp(argv[1], "recover") == 0)
		return drive_recover(argv[2]) == DRIVE_FAILED ? 1 : 0;
	if (argc < 3 || !file_read(argv[2], &f))
		return 2;
	if (strcmp(argv[1], "rows") == 0)
		rows(&f);
	else if (strcmp(argv[1], "decode") == 0)
		decode(&f);
	else if (strcmp(argv[1], "encode") == 0)
		encode(&f);
	else if (strcmp(argv[1], "names") == 0)
		names(&f);
	else if (strcmp(argv[1], "reads") == 0)
		status = reads(&f, argv[2]);
	else if (strcmp(argv[1], "notes") == 0)
		notes(&f);
	else if (strcmp(argv[1], "settings") == 0)
		status = settings(&f, argv[2]);
	else if (strcmp(argv[1], "rewrite") == 0 && argc == 4)
		status = rewrite(&f, argv[3]);
	else if (strcmp(argv[1], "library") == 0 && argc == 5)
		status = library(&f, argv[3], argv[4]);
	else if (strcmp(argv[1], "tags") == 0 && argc == 5)
		status = tags(&f, argv[2], argv[3], argv[4]);
	else if (strcmp(argv[1], "analysis") == 0 && argc == 5)
		status = analysis(&f, argv[2], argv[3], argv[4]);
	else
		status = 2;
	buf_free(&f);
	return status;
}
