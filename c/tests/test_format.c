//
// Checks that need no files: strings, rows, limits and damaged input.
// With files as arguments: rebuilds each one, then feeds damaged copies to every reader.
//

#define _DEFAULT_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "../src/analysis.h"
#include "../src/anlz.h"
#include "../src/bytes.h"
#include "../src/file.h"
#include "../src/grid.h"
#include "../src/library.h"
#include "../src/pdb.h"
#include "../src/rewrite.h"

static int failures;

#define CHECK(cond) \
	do { \
		if (!(cond)) { \
			fprintf(stderr, "%s:%d: failed: %s\n", __FILE__, __LINE__, #cond); \
			failures++; \
		} \
	} while (0)

static void check_string(const char *text, const char *want)
{
	struct buf enc = { 0 };
	struct buf dec = { 0 };

	CHECK(pdb_string_write(&enc, text, strlen(text)) == PDB_OK);
	pdb_string_read(&dec, enc.data, enc.len, 0);
	CHECK(dec.len == strlen(want) && (dec.len == 0 || memcmp(dec.data, want, dec.len) == 0));
	buf_free(&enc);
	buf_free(&dec);
}

static void test_strings(void)
{
	char x[301];
	char cut[256];
	size_t lens[] = { 0, 1, 126, 127, 254, 255 };
	struct buf b = { 0 };

	memset(x, 'x', sizeof(x));
	for (size_t i = 0; i < sizeof(lens) / sizeof(lens[0]); i++) {
		x[lens[i]] = '\0';
		check_string(x, x);
		x[lens[i]] = 'x';
	}
	x[300] = '\0';
	memset(cut, 'x', 255);
	cut[255] = '\0';
	check_string(x, cut);
	check_string("Ünïcødé ✓ 𝄞", "Ünïcødé ✓ 𝄞");

	CHECK(pdb_string_write(&b, "Pink", 4) == PDB_OK);
	CHECK(b.len == 5 && memcmp(b.data, "\x0bPink", 5) == 0);
	buf_free(&b);

	CHECK(pdb_string_write(&b, "a\xff", 2) == PDB_ERR_TEXT);
	CHECK(b.len == 0);
	CHECK(pdb_string_write(&b, "\xed\xa0\x80", 3) == PDB_ERR_TEXT);
	buf_free(&b);

	// As in a real export.
	static const uint8_t isrc[] = { 0x90, 0x12, 0, 0, 3, 'D', 'E', 'O', 'Q', '9', '1', '7', '1', '0', '0', '3', '2', 0 };
	pdb_isrc_write(&b, "DEOQ91710032", 12);
	CHECK(b.len == sizeof(isrc) && memcmp(b.data, isrc, sizeof(isrc)) == 0);
	struct buf t = { 0 };
	pdb_string_read(&t, b.data, b.len, 0);
	CHECK(t.len == 12 && memcmp(t.data, "DEOQ91710032", 12) == 0);
	buf_free(&t);
	buf_free(&b);
}

static void test_rows(void)
{
	struct buf enc[40] = { 0 };
	struct pdb_bytes rows[40];
	struct buf file = { 0 };
	struct pdb db;
	struct pdb_iter it;
	uint32_t page;
	uint32_t n = 0;

	for (uint32_t i = 0; i < 40; i++) {
		uint8_t fixed[8] = { 0x60 };
		char name[32];
		struct buf s = { 0 };

		put_le32(fixed + 4, i + 1);
		snprintf(name, sizeof(name), "Artist %u", (unsigned)i);
		CHECK(pdb_string_write(&s, name, strlen(name)) == PDB_OK);
		CHECK(pdb_row_write(&enc[i], fixed, sizeof(fixed), &(struct pdb_bytes){ s.data, s.len }, 1, false) == PDB_OK);
		rows[i] = (struct pdb_bytes){ enc[i].data, enc[i].len };
		buf_free(&s);
	}

	struct pdb_table table = { .type = PDB_ARTISTS, .rows = rows, .row_count = 40, .index_shift = true };
	CHECK(pdb_write(&file, &table, 1, 5, 3) == PDB_OK);
	CHECK(pdb_open(&db, file.data, file.len) == PDB_OK);
	CHECK(pdb_check(&db, &page) == PDB_OK);
	pdb_rows(&it, &db, PDB_ARTISTS);
	while (pdb_next(&it)) {
		struct buf name = { 0 };
		char want[32];

		snprintf(want, sizeof(want), "Artist %u", (unsigned)n);
		CHECK(pdb_u32(it.row, it.len, 4) == n + 1);
		CHECK(pdb_u16(it.row, it.len, 2) == n * 0x20);
		pdb_row_string(&name, it.row, it.len, 8, 0, false);
		CHECK(name.len == strlen(want) && memcmp(name.data, want, name.len) == 0);
		buf_free(&name);
		n++;
	}
	CHECK(it.status == PDB_OK && n == 40);

	// A page that claims more rows than it can hold.
	put_le16(file.data + 2 * PDB_PAGE + 24, 0xffff);
	CHECK(pdb_check(&db, &page) == PDB_ERR_PAGE && page == 2);
	pdb_rows(&it, &db, PDB_ARTISTS);
	while (pdb_next(&it))
		;
	CHECK(it.status == PDB_ERR_PAGE);

	// A chain that runs in a circle.
	put_le32(file.data + 28 + 12, 3);
	put_le32(file.data + 2 * PDB_PAGE + 12, 1);
	put_le16(file.data + 2 * PDB_PAGE + 24, 0);
	CHECK(pdb_open(&db, file.data, file.len) == PDB_OK);
	CHECK(pdb_check(&db, &page) == PDB_ERR_CHAIN);
	pdb_rows(&it, &db, PDB_ARTISTS);
	while (pdb_next(&it))
		;
	CHECK(it.status == PDB_ERR_CHAIN);

	buf_free(&file);
	for (size_t i = 0; i < 40; i++)
		buf_free(&enc[i]);
}

static void test_limits(void)
{
	static uint8_t big[PDB_MAX_ROW + 1];
	static struct pdb_bytes rows[PDB_MAX_INDEX_ENTRIES + 1];
	struct pdb_table t = { .type = PDB_TRACKS, .rows = rows, .row_count = 1, .index_entries = true };
	struct buf out = { 0 };
	struct pdb db;
	uint32_t page;

	rows[0] = (struct pdb_bytes){ big, PDB_MAX_ROW + 1 };
	CHECK(pdb_write(&out, &t, 1, 0, 0) == PDB_ERR_ROW_SIZE);

	// One row to a page: as many pages as the index holds, then one more.
	for (size_t i = 0; i <= PDB_MAX_INDEX_ENTRIES; i++)
		rows[i] = (struct pdb_bytes){ big, PDB_MAX_ROW };
	t.row_count = PDB_MAX_INDEX_ENTRIES + 1;
	CHECK(pdb_write(&out, &t, 1, 0, 0) == PDB_OK);
	CHECK(pdb_open(&db, out.data, out.len) == PDB_OK && pdb_check(&db, &page) == PDB_OK);
	CHECK(pdb_u16(out.data, out.len, 4096 + 0x38) == PDB_MAX_INDEX_ENTRIES);
	CHECK(pdb_u32(out.data, out.len, 2 * 4096 - 20) == 0);
	buf_free(&out);
	t.row_count = PDB_MAX_INDEX_ENTRIES;
	CHECK(pdb_write(&out, &t, 1, 0, 0) == PDB_OK);
	CHECK(pdb_open(&db, out.data, out.len) == PDB_OK && pdb_check(&db, &page) == PDB_OK);
	buf_free(&out);

	// Offsets that need 16 bits.
	struct pdb_bytes two[2] = { { big, 300 }, { big, 1 } };
	CHECK(pdb_row_write(&out, big, 8, two, 2, false) == PDB_ERR_ROW_SIZE && out.len == 0);
	CHECK(pdb_row_write(&out, big, 8, two, 2, true) == PDB_OK);
	buf_free(&out);
}

static void check_track(const struct library *lib, size_t i, uint32_t id, struct text artist, struct text album_artist)
{
	CHECK(i < lib->track_count);
	if (i >= lib->track_count)
		return;
	CHECK(lib->tracks[i].id == id);
	CHECK(text_equal(lib->tracks[i].artist, artist));
	CHECK(text_equal(lib->tracks[i].album_artist, album_artist));
}

// A library made by hand is written, read back, and written again.
static void test_library(void)
{
	struct library lib = { 0 };
	struct library back = { 0 };
	struct buf out = { 0 };
	struct buf again = { 0 };

	// Out of order: tracks are written by id.
	for (uint32_t id = 3; id >= 1; id--) {
		struct lib_track *t = library_add_track(&lib);

		CHECK(t != NULL);
		if (!t)
			break;
		t->id = id;
		t->artist = id == 2 ? TEXT("Zoë") : TEXT("Artist");
		t->album = TEXT("Album");
		t->album_artist = id == 3 ? TEXT("Various") : TEXT("");
		t->title = TEXT("Title");
		t->file_path = TEXT("/Contents/Artist/Album/Title.mp3");
		t->bpm100 = 12850;
		t->rating = 4;
		t->autoload = id == 1;
	}
	struct lib_node *folder = library_add_node(&lib);
	if (folder)
		*folder = (struct lib_node){ .id = 1, .folder = true, .name = TEXT("Folder") };
	struct lib_node *list = library_add_node(&lib);
	if (list) {
		*list = (struct lib_node){ .id = 2, .parent = 1, .name = TEXT("List"), .entries = library_ids(&lib, 3), .entry_count = 3 };
		// A track twice, and one that does not exist.
		if (list->entries) {
			list->entries[0] = 3;
			list->entries[1] = 3;
			list->entries[2] = 99;
		}
	}
	lib.device_name = TEXT("STICK");

	CHECK(library_write(&out, &lib, TEXT("2024-12-31")) == PDB_OK);
	CHECK(library_read(&back, out.data, out.len) == PDB_OK);
	CHECK(back.track_count == 3 && back.node_count == 2);
	check_track(&back, 0, 1, TEXT("Artist"), TEXT("Artist"));
	check_track(&back, 1, 2, TEXT("Zoë"), TEXT("Zoë"));
	check_track(&back, 2, 3, TEXT("Artist"), TEXT("Various"));
	if (back.track_count == 3) {
		CHECK(back.tracks[0].bpm100 == 12850 && back.tracks[0].rating == 4);
		CHECK(back.tracks[0].autoload && !back.tracks[1].autoload);
		// The file name is a text of its own.
		CHECK(text_equal(back.tracks[0].drive_texts[19], TEXT("Title.mp3")));
	}
	if (back.node_count == 2) {
		CHECK(back.nodes[0].folder && text_equal(back.nodes[1].name, TEXT("List")));
		CHECK(back.nodes[1].entry_count == 2 && back.nodes[1].entries[0] == 3 && back.nodes[1].entries[1] == 3);
	}
	CHECK(text_equal(back.device_name, TEXT("STICK")));
	CHECK(back.has_color_names && text_equal(back.color_names[7], TEXT("Purple")));

	CHECK(library_write(&again, &back, TEXT("2025-01-01")) == PDB_OK);
	library_free(&back);
	CHECK(library_read(&back, again.data, again.len) == PDB_OK && back.track_count == 3);

	library_free(&lib);
	library_free(&back);
	buf_free(&out);
	buf_free(&again);
}

// More tracks than an index page can list pages for, and as many artists.
static void test_large_library(void)
{
	struct library lib = { 0 };
	struct library back = { 0 };
	struct buf out = { 0 };
	const uint32_t count = 20000;

	for (uint32_t id = 1; id <= count; id++) {
		struct lib_track *t = library_add_track(&lib);
		char name[128];
		int n = snprintf(name, sizeof(name), "Name %u, with a text behind it that makes the row of the track longer", (unsigned)id);

		if (!t)
			break;
		t->id = id;
		t->artist = library_text(&lib, name, (size_t)n);
		t->title = t->artist;
		t->comment = t->artist;
	}
	CHECK(library_write(&out, &lib, TEXT("2024-12-31")) == PDB_OK);
	CHECK(library_read(&back, out.data, out.len) == PDB_OK && back.track_count == count);
	for (size_t i = 0; i < back.track_count; i++) {
		if (back.tracks[i].id != i + 1 || !text_equal(back.tracks[i].artist, lib.tracks[i].artist)) {
			CHECK(!"a track changed");
			break;
		}
	}
	library_free(&lib);
	library_free(&back);
	buf_free(&out);
}

static void test_text(void)
{
	CHECK(text_blank(TEXT("")) && text_blank(TEXT(" \t\u3000\u00a0")) && !text_blank(TEXT(" x")));
	CHECK(text_chars(TEXT("aé𝄞")) == 3 && text_equal(text_clip(TEXT("aé𝄞"), 2), TEXT("aé")));
	CHECK(text_equal(text_file_name(TEXT("/a/b.mp3")), TEXT("b.mp3")));
	CHECK(text_equal(text_file_name(TEXT("a//./")), TEXT("a")));
	CHECK(text_file_name(TEXT("/a/..")).len == 0 && text_file_name(TEXT("/")).len == 0);
}

static void test_tags(void)
{
	struct library lib = { 0 };
	struct library back = { 0 };
	struct buf main_file = { 0 };
	struct buf out = { 0 };
	char name[300];
	const struct lib_tag made[] = {
		// A tag before its category, positions with a gap, and a tag without a category.
		{ .id = 7, .parent = 5, .pos = 9, .name = TEXT("Later") },
		{ .id = 5, .pos = 1, .category = true, .name = TEXT("Mood") },
		{ .id = 6, .parent = 5, .pos = 2, .name = { name, sizeof(name) } },
		{ .id = 8, .pos = 0, .category = true, .name = TEXT("Genre") },
		{ .id = 9, .parent = 99, .name = TEXT("Lost") },
	};

	memset(name, 'n', sizeof(name));
	for (size_t i = 0; i < sizeof(made) / sizeof(*made); i++) {
		struct lib_tag *t = library_add_tag(&lib);

		if (t)
			*t = made[i];
	}
	for (uint32_t id = 2; id >= 1; id--) {
		struct lib_track *t = library_add_track(&lib);

		if (!t)
			break;
		t->id = id;
		t->tags = library_ids(&lib, 3);
		t->tag_count = t->tags ? 3 : 0;
		// The second one does not exist, the third is not written.
		if (t->tags)
			memcpy(t->tags, (const uint32_t[]){ 5 + id, 77, 9 }, 3 * sizeof(uint32_t));
	}
	CHECK(library_write(&main_file, &lib, TEXT("2024-12-31")) == PDB_OK);
	CHECK(library_write_tags(&out, &lib) == PDB_OK);
	CHECK(library_read(&back, main_file.data, main_file.len) == PDB_OK);
	CHECK(library_read_tags(&back, out.data, out.len) == PDB_OK);
	CHECK(back.tag_count == 4);
	if (back.tag_count == 4) {
		CHECK(back.tags[0].id == 8 && back.tags[0].category && back.tags[1].id == 5 && back.tags[1].pos == 1);
		CHECK(back.tags[2].id == 6 && back.tags[2].pos == 0 && back.tags[2].name.len == 100);
		CHECK(back.tags[3].id == 7 && back.tags[3].pos == 1 && text_equal(back.tags[3].name, TEXT("Later")));
	}
	for (size_t i = 0; i < back.track_count; i++)
		CHECK(back.tracks[i].tag_count == 1 && back.tracks[i].tags[0] == 5 + back.tracks[i].id);

	library_free(&lib);
	library_free(&back);
	buf_free(&main_file);
	buf_free(&out);
}

static struct analysis_bytes bytes_of(const struct buf *b)
{
	return (struct analysis_bytes){ b->data, b->len };
}

static void test_analysis(void)
{
	static const uint8_t wave_data[WAVE_COLUMNS * 6];
	const struct analysis_wave wave = {
		.blue = wave_data, .small = wave_data, .rgb = wave_data, .bands = wave_data,
		.blue_detail = wave_data, .blue_count = 150, .rgb_detail = wave_data, .bands_detail = wave_data, .detail_count = 150,
	};
	const struct analysis_beat beats[] = { { 500250, 120, 1 }, { 1000250, 120, 2 }, { 1500250, 120, 3 } };
	const struct analysis_cue cues[] = {
		{ .slot = CUE_MEMORY, .start_us = 9000001, .color = 3, .comment = TEXT("Break 𝄞") },
		{ .slot = 7, .start_us = 1000250, .end_us = 3000250, .active_loop = true },
		{ .slot = 8, .start_us = 1 },
		{ .slot = 0, .start_us = 2000999, .color = 64, .comment = TEXT("In") },
		{ .slot = CUE_MEMORY, .start_us = 0 },
	};
	struct analysis a = {
		.path = TEXT("/Contents/a.mp3"), .samples = 44100, .beats = beats, .beat_count = 3, .bar_start = 2,
		.cues = cues, .cue_count = sizeof(cues) / sizeof(*cues), .wave = &wave,
	};
	struct buf out[ANALYSIS_FILES] = { { 0 } };
	struct buf again[ANALYSIS_FILES] = { { 0 } };
	struct analysis_cues back = { 0 };
	struct anlz_section s;
	size_t at;

	CHECK(analysis_write(out, &a) == ANLZ_OK);
	for (size_t i = 0; i < ANALYSIS_FILES; i++)
		CHECK(anlz_check(out[i].data, out[i].len, &at) == ANLZ_OK);
	at = 0;
	while (anlz_next(out[ANALYSIS_EXT].data, out[ANALYSIS_EXT].len, &at, &s)) {
		if (strcmp(s.tag, "PQT2") == 0)
			CHECK(get_be32(s.data + 48) == 2 && get_be16(s.data + 56) == 250);
	}

	// Hot cues by letter, then memory cues by time; slot 8 does not exist on a player.
	CHECK(analysis_read_cues(&back, bytes_of(&out[ANALYSIS_EXT]), bytes_of(&out[ANALYSIS_DAT])) == ANLZ_OK && back.count == 4);
	if (back.count == 4) {
		CHECK(back.list[0].slot == 0 && back.list[0].start_us == 2000999 && back.list[0].color == 64 && text_equal(back.list[0].comment, TEXT("In")));
		CHECK(back.list[1].slot == 7 && back.list[1].start_us == 1000250 && back.list[1].end_us == 3000250);
		CHECK(back.list[1].active_loop && !back.list[0].active_loop && !back.list[3].active_loop);
		CHECK(back.list[2].slot == CUE_MEMORY && back.list[2].start_us == 0);
		CHECK(back.list[3].start_us == 9000001 && back.list[3].color == 3 && text_equal(back.list[3].comment, TEXT("Break 𝄞")));
	}
	analysis_free_cues(&back);
	CHECK(analysis_read_cues(&back, (struct analysis_bytes){ 0 }, bytes_of(&out[ANALYSIS_DAT])) == ANLZ_OK && back.count == 4);
	if (back.count == 4)
		CHECK(back.list[1].active_loop && back.list[1].end_us == 3000000 && !back.list[0].active_loop);
	analysis_free_cues(&back);

	// The files on the drive have what is needed, and a section that is not known stays.
	anlz_section_write(&out[ANALYSIS_2EX], "PNEW", NULL, 0, (const uint8_t *)"new", 3);
	CHECK(anlz_finish(&out[ANALYSIS_2EX]) == ANLZ_OK);
	a.wave = NULL;
	for (size_t i = 0; i < ANALYSIS_FILES; i++)
		a.drive[i] = bytes_of(&out[i]);
	CHECK(analysis_write(again, &a) == ANLZ_OK);
	for (size_t i = 0; i < ANALYSIS_FILES; i++) {
		CHECK(again[i].len == out[i].len && memcmp(again[i].data, out[i].data, out[i].len) == 0);
		buf_free(&again[i]);
	}

	// A damaged file does not count, so that its waveforms are missing.
	out[ANALYSIS_2EX].data[8] ^= 1;
	CHECK(analysis_write(again, &a) == ANLZ_ERR_WAVE);
	for (size_t i = 0; i < ANALYSIS_FILES; i++) {
		buf_free(&again[i]);
		buf_free(&out[i]);
	}

	// A comment that is not UTF-8.
	const struct analysis_cue bad = { .slot = 0, .comment = TEXT("\xff") };
	a.wave = &wave;
	memset(a.drive, 0, sizeof(a.drive));
	a.cues = &bad;
	a.cue_count = 1;
	CHECK(analysis_write(again, &a) == ANLZ_ERR_TEXT);
	for (size_t i = 0; i < ANALYSIS_FILES; i++)
		buf_free(&again[i]);

	uint8_t phrases[24] = { 'P', 'S', 'S', 'I', [17] = 0, [19] = 2 };
	CHECK(!anlz_phrases_masked(phrases, sizeof(phrases)));
	anlz_phrases_mask(phrases, sizeof(phrases));
	CHECK(anlz_phrases_masked(phrases, sizeof(phrases)));
	anlz_phrases_mask(phrases, sizeof(phrases));
	CHECK(phrases[18] == 0 && phrases[19] == 2 && phrases[23] == 0);
}

static void write_file(const char *path, const struct buf *data)
{
	unlink(path);
	CHECK(file_write_new(path, data));
}

static void test_grid(void)
{
	static const uint8_t wave_data[WAVE_COLUMNS * 6];
	const struct analysis_wave wave = {
		.blue = wave_data, .small = wave_data, .rgb = wave_data, .bands = wave_data,
		.blue_detail = wave_data, .blue_count = 150, .rgb_detail = wave_data, .bands_detail = wave_data, .detail_count = 150,
	};
	const struct analysis_beat beats[] = { { 4005, 120, 2 }, { 504471, 120, 3 }, { 1004111, 123.4, 1 }, { 1490123, 123.4, 2 } };
	const struct analysis_cue cues[] = { { .slot = 0, .start_us = 1000250 }, { .slot = 9, .start_us = 5 }, { .slot = CUE_MEMORY, .start_us = 7000, .color = 2 } };
	const struct analysis a = { .path = TEXT("/Contents/a.mp3"), .beats = beats, .beat_count = 4, .bar_start = 3, .wave = &wave, .cues = cues, .cue_count = 3 };
	struct buf out[ANALYSIS_FILES] = { { 0 } };
	struct grid g = { 0 };
	char dir[] = "/tmp/test_format.XXXXXX";
	char dat[64];
	char ext[64];

	CHECK(analysis_write(out, &a) == ANLZ_OK);
	const struct analysis_bytes d = bytes_of(&out[ANALYSIS_DAT]);
	const struct analysis_bytes e = bytes_of(&out[ANALYSIS_EXT]);
	CHECK(grid_read(&g, e, d) == ANLZ_OK && g.count == 4 && g.bar_start == 3);
	for (size_t i = 0; i < g.count; i++)
		CHECK(g.beats[i].us == beats[i].us && g.beats[i].beat == beats[i].beat && g.beats[i].bpm > beats[i].bpm - 1e-9 && g.beats[i].bpm < beats[i].bpm + 1e-9);
	grid_free(&g);
	CHECK(grid_read(&g, (struct analysis_bytes){ 0 }, d) == ANLZ_OK && g.count == 4 && g.bar_start == 0 && g.beats[1].us == 504000);
	grid_free(&g);

	// From files, which gives the same.
	CHECK(mkdtemp(dir));
	snprintf(dat, sizeof(dat), "%s/A.DAT", dir);
	snprintf(ext, sizeof(ext), "%s/A.EXT", dir);
	CHECK(grid_load(&g, dat) == ANLZ_ERR_BEATS);
	grid_free(&g);
	write_file(dat, &out[ANALYSIS_DAT]);
	CHECK(grid_load(&g, dat) == ANLZ_OK && g.count == 4 && g.beats[1].us == 504000);
	grid_free(&g);
	write_file(ext, &out[ANALYSIS_EXT]);
	CHECK(grid_load(&g, dat) == ANLZ_OK && g.count == 4 && g.beats[1].us == 504471 && g.bar_start == 3);
	grid_free(&g);

	// A section about other beats is not used: header, last beat, count, sum, and a part above 999.
	struct anlz_section s;
	size_t at = 0;
	while (anlz_next(e.data, e.len, &at, &s) && strcmp(s.tag, "PQT2") != 0)
		;
	const size_t pqt2 = (size_t)(s.data - e.data);
	static const size_t places[] = { 30, 39, 40, 46, 56 };
	for (size_t i = 0; i < sizeof(places) / sizeof(*places); i++) {
		out[ANALYSIS_EXT].data[pqt2 + places[i]] ^= 0x80;
		CHECK(grid_read(&g, e, d) == ANLZ_OK && g.beats[1].us == 504000 && g.bar_start == 0);
		grid_free(&g);
		out[ANALYSIS_EXT].data[pqt2 + places[i]] ^= 0x80;
	}
	put_be32(out[ANALYSIS_EXT].data + pqt2 + 48, 5);
	CHECK(grid_read(&g, e, d) == ANLZ_OK && g.beats[1].us == 504471 && g.bar_start == 0);
	grid_free(&g);

	// The same time twice is for the end only.
	at = 0;
	while (anlz_next(d.data, d.len, &at, &s) && strcmp(s.tag, "PQTZ") != 0)
		;
	uint8_t *entries = out[ANALYSIS_DAT].data + (s.data - d.data) + 24;
	memcpy(entries + 3 * 8 + 4, entries + 2 * 8 + 4, 4);
	CHECK(grid_read(&g, e, d) == ANLZ_OK && g.count == 4 && g.beats[2].us == g.beats[3].us);
	grid_free(&g);
	memcpy(entries + 8 + 4, entries + 4, 4);
	CHECK(grid_read(&g, e, d) == ANLZ_ERR_BEATS);
	grid_free(&g);
	entries[1] = 5;
	CHECK(grid_read(&g, e, d) == ANLZ_ERR_BEATS);
	grid_free(&g);

	// The code of cues, before and after they were written.
	char one[CUES_CODE];
	char two[CUES_CODE] = "";
	struct analysis_cues back = { 0 };
	CHECK(analysis_cues_code_written(one, cues, 3) && analysis_read_cues(&back, e, d) == ANLZ_OK && analysis_cues_code(two, &back) && strcmp(one, two) == 0);
	analysis_free_cues(&back);
	CHECK(analysis_cues_code_written(two, cues, 1) && strcmp(one, two) != 0);

	for (size_t i = 0; i < ANALYSIS_FILES; i++)
		buf_free(&out[i]);
	unlink(dat);
	unlink(ext);
	rmdir(dir);
}

// Uses one file in every place an analysis can come from.
static void use_analysis(const uint8_t *data, size_t len)
{
	const struct analysis_bytes file = { data, len };
	struct grid grid = { 0 };

	(void)grid_read(&grid, file, file);
	grid_free(&grid);
	const struct analysis_beat beat = { 1000, 128, 1 };
	struct analysis_cues cues = { 0 };

	if (analysis_read_cues(&cues, file, file) == ANLZ_OK) {
		struct analysis a = {
			.path = TEXT("/a.mp3"), .beats = &beat, .beat_count = 1, .cues = cues.list, .cue_count = cues.count,
			.rekordbox = { file, file, file }, .drive = { file, file, file }, .vocals = file,
		};
		for (int i = 0; i < 2; i++) {
			struct buf out[ANALYSIS_FILES] = { { 0 } };

			a.grid_same = i;
			(void)analysis_write(out, &a);
			for (size_t k = 0; k < ANALYSIS_FILES; k++)
				buf_free(&out[k]);
		}
	}
	analysis_free_cues(&cues);
}

static void read_everything(const uint8_t *data, size_t len)
{
	struct buf out = { 0 };
	struct pdb db;
	uint32_t page;

	if (pdb_open(&db, data, len) == PDB_OK) {
		(void)pdb_check(&db, &page);
		for (size_t t = 0; t < db.table_count; t++) {
			struct pdb_iter it;

			pdb_rows(&it, &db, db.tables[t].type);
			while (pdb_next(&it)) {
				out.len = 0;
				for (size_t i = 0; i < 21; i++)
					pdb_row_string(&out, it.row, it.len, 0x5c, i, i & 1);
				pdb_string_read(&out, it.row, it.len, 4);
			}
		}
		out.len = 0;
		(void)pdb_rewrite(&out, &db, PDB_COLUMNS);
		buf_free(&out);

		// What was read of a damaged library can be written, though not every time.
		struct library lib = { 0 };
		if (library_read(&lib, data, len) == PDB_OK)
			(void)library_write(&out, &lib, TEXT("2024-12-31"));
		buf_free(&out);
		if (library_read_tags(&lib, data, len) == PDB_OK)
			(void)library_write_tags(&out, &lib);
		library_free(&lib);
	}
	buf_free(&out);

	struct anlz_section s;
	size_t at = 0;
	while (anlz_next(data, len, &at, &s)) {
		size_t count;

		(void)anlz_path_read(&out, &s);
		(void)anlz_beats_count(&s, &count);
		for (size_t i = 0; i < count; i++)
			(void)anlz_beat_at(&s, i);
	}
	buf_free(&out);
	(void)anlz_rewrite(&out, data, len);
	use_analysis(data, len);
	buf_free(&out);
}

static void damage(const struct buf *file, unsigned rounds)
{
	uint8_t *copy = malloc(file->len);
	uint32_t r = 0x2545f491;

	if (!copy || file->len == 0) {
		free(copy);
		return;
	}
	for (unsigned k = 0; k < rounds; k++) {
		size_t len = file->len;

		memcpy(copy, file->data, len);
		for (unsigned i = 0; i < 1 + k % 8; i++) {
			r ^= r << 13;
			r ^= r >> 17;
			r ^= r << 5;
			// Half of the damage goes to the headers, where it matters most.
			size_t at = r % len;
			if (i & 1)
				at = at / PDB_PAGE * PDB_PAGE + at % 48;
			if (at < len)
				copy[at] = (uint8_t)(r >> 24);
		}
		if (k % 5 == 0)
			len = r % len;

		// An allocation of the exact size, so that the sanitizer sees any overrun.
		uint8_t *exact = malloc(len ? len : 1);
		if (exact) {
			memcpy(exact, copy, len);
			read_everything(exact, len);
		}
		free(exact);
	}
	free(copy);
}

static void test_file(const char *path)
{
	struct buf f = { 0 };
	struct buf out = { 0 };

	if (!file_read(path, &f)) {
		failures++;
	} else if (f.len >= 4 && memcmp(f.data, "PMAI", 4) == 0) {
		CHECK(anlz_rewrite(&out, f.data, f.len) == ANLZ_OK);
		CHECK(out.len == f.len && memcmp(out.data, f.data, f.len) == 0);
		damage(&f, 400);
	} else {
		struct pdb db;
		uint32_t page;

		CHECK(pdb_open(&db, f.data, f.len) == PDB_OK);
		CHECK(pdb_check(&db, &page) == PDB_OK);
		CHECK(pdb_rewrite(&out, &db, UINT32_MAX) == PDB_OK);
		damage(&f, f.len > 1000000 ? 10 : 400);
	}
	buf_free(&f);
	buf_free(&out);
}

// The .EXT file's PQT2 section must follow from the .DAT file's beats.
static void test_beats_ext(const char *dat_path, const char *ext_path)
{
	struct buf dat = { 0 };
	struct buf ext = { 0 };
	struct anlz_section s;
	struct anlz_beat *beats = NULL;
	size_t count = 0;
	size_t at = 0;
	bool found = false;

	CHECK(file_read(dat_path, &dat) && file_read(ext_path, &ext));
	while (anlz_next(dat.data, dat.len, &at, &s)) {
		if (strcmp(s.tag, "PQTZ") == 0 && anlz_beats_count(&s, &count) == ANLZ_OK) {
			beats = calloc(count + 1, sizeof(*beats));
			for (size_t i = 0; beats && i < count; i++)
				beats[i] = anlz_beat_at(&s, i);
		}
	}
	at = 0;
	while (beats && anlz_next(ext.data, ext.len, &at, &s)) {
		if (strcmp(s.tag, "PQT2") != 0)
			continue;
		found = true;
		CHECK(s.len == 56 + 2 * count);
		if (s.len != 56 + 2 * count)
			continue;

		uint16_t *micros = calloc(count + 1, sizeof(*micros));
		struct buf out = { 0 };
		for (size_t i = 0; micros && i < count; i++)
			micros[i] = get_be16(s.data + 56 + 2 * i);
		if (micros)
			anlz_beats_ext_write(&out, beats, micros, count);
		CHECK(out.len == s.len && memcmp(out.data, s.data, s.len) == 0);
		free(micros);
		buf_free(&out);
	}
	CHECK(found);
	free(beats);
	buf_free(&dat);
	buf_free(&ext);
}

int main(int argc, char **argv)
{
	if (argc == 4 && strcmp(argv[1], "--beats") == 0) {
		test_beats_ext(argv[2], argv[3]);
	} else {
		test_strings();
		test_rows();
		test_limits();
		test_text();
		test_library();
		test_tags();
		test_analysis();
		test_grid();
		test_large_library();
		for (int i = 1; i < argc; i++)
			test_file(argv[i]);
	}
	if (failures) {
		fprintf(stderr, "%d checks failed\n", failures);
		return 1;
	}
	printf("ok (%d files)\n", argc > 1 && argv[1][0] == '-' ? 2 : argc - 1);
	return 0;
}
