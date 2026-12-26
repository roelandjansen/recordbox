//
// Prints what the C code makes of a file. tests/rustref prints the same from the app's own
// pdb.rs and device_library.rs; tests/parity.sh compares the two.
//

#include <stdio.h>
#include <string.h>
#include <time.h>

#include "../src/file.h"
#include "../src/library.h"
#include "../src/pdb.h"
#include "../src/rewrite.h"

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

int main(int argc, char **argv)
{
	struct buf f = { 0 };
	int status = 0;

	if (argc < 3 || !file_read(argv[2], &f))
		return 2;
	if (strcmp(argv[1], "rows") == 0)
		rows(&f);
	else if (strcmp(argv[1], "decode") == 0)
		decode(&f);
	else if (strcmp(argv[1], "encode") == 0)
		encode(&f);
	else if (strcmp(argv[1], "rewrite") == 0 && argc == 4)
		status = rewrite(&f, argv[3]);
	else if (strcmp(argv[1], "library") == 0 && argc == 5)
		status = library(&f, argv[3], argv[4]);
	else
		status = 2;
	buf_free(&f);
	return status;
}
