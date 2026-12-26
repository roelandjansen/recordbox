#include <ctype.h>
#include <stdio.h>
#include <string.h>

#include "analysis.h"
#include "anlz.h"
#include "drive.h"
#include "export.h"
#include "export_list.h"
#include "file.h"
#include "library.h"
#include "pdb.h"
#include "rewrite.h"

static const char USAGE[] =
	"usage: rbtool COMMAND FILE...\n"
	"\n"
	"  check FILE...          check databases and analysis files\n"
	"  info FILE              list the tables of a database or the sections of an analysis file\n"
	"  tracks FILE            list the tracks of export.pdb: id, artist, title, path\n"
	"  playlists FILE         list the folders and playlists of export.pdb, with their number of tracks\n"
	"  beats FILE             list the beats of an ANLZ0000.DAT: ms, beat in bar, BPM\n"
	"  cues FILE              list the cues of an ANLZ0000.EXT or .DAT: hot cue, start ms, end ms, name\n"
	"  rewrite FILE NEWFILE   read a file and write it again; never overwrites\n"
	"  export DRIVE LIST      put the tracks and playlists of a list on a drive\n"
	"  recover DRIVE          undo or finish a change of a drive that was cut short\n";

static bool is_anlz(const struct buf *f)
{
	return f->len >= 4 && memcmp(f->data, "PMAI", 4) == 0;
}

static const char *table_name(const char *path, uint32_t type)
{
	const char *base = strrchr(path, '/');

	// exportExt.pdb numbers its tables differently.
	if (strcmp(base ? base + 1 : path, "exportExt.pdb") == 0)
		return type == 3 ? "tags" : type == 4 ? "track tags" : "";

	switch (type) {
	case PDB_TRACKS:
		return "tracks";
	case PDB_GENRES:
		return "genres";
	case PDB_ARTISTS:
		return "artists";
	case PDB_ALBUMS:
		return "albums";
	case PDB_LABELS:
		return "labels";
	case PDB_KEYS:
		return "keys";
	case PDB_COLORS:
		return "colours";
	case PDB_PLAYLIST_TREE:
		return "playlists";
	case PDB_PLAYLIST_ENTRIES:
		return "playlist entries";
	case PDB_HISTORY_PLAYLISTS:
		return "history playlists";
	case PDB_HISTORY_ENTRIES:
		return "history entries";
	case PDB_ARTWORK:
		return "artwork";
	case PDB_COLUMNS:
		return "columns";
	case PDB_MENU:
		return "menu";
	case PDB_SORTS:
		return "sort options";
	case PDB_HISTORY:
		return "export history";
	default:
		return "";
	}
}

static bool open_db(struct pdb *db, const char *path, const struct buf *f)
{
	enum pdb_status status = pdb_open(db, f->data, f->len);

	if (status != PDB_OK)
		fprintf(stderr, "%s: %s\n", path, pdb_strerror(status));
	return status == PDB_OK;
}

static bool cmd_check(const char *path, const struct buf *f)
{
	if (is_anlz(f)) {
		size_t at;
		enum anlz_status status = anlz_check(f->data, f->len, &at);

		if (status == ANLZ_OK)
			printf("%s: ok\n", path);
		else
			printf("%s: %s (at byte %zu)\n", path, anlz_strerror(status), at);
		return status == ANLZ_OK;
	}

	struct pdb db;
	uint32_t page;
	if (!open_db(&db, path, f))
		return false;
	enum pdb_status status = pdb_check(&db, &page);
	if (status == PDB_OK)
		printf("%s: ok\n", path);
	else
		printf("%s: %s (page %u)\n", path, pdb_strerror(status), (unsigned)page);
	return status == PDB_OK;
}

static bool cmd_info(const char *path, const struct buf *f)
{
	if (is_anlz(f)) {
		struct anlz_section s;
		size_t at = 0;

		if (anlz_check(f->data, f->len, &at) != ANLZ_OK)
			return cmd_check(path, f);
		while (anlz_next(f->data, f->len, &at, &s)) {
			// A damaged tag must not reach the terminal as control characters.
			for (size_t i = 0; i < 4; i++) {
				if (!isprint((unsigned char)s.tag[i]))
					s.tag[i] = '?';
			}
			printf("%s %8zu bytes\n", s.tag, s.len);
		}
		return true;
	}

	struct pdb db;
	bool ok = true;
	if (!open_db(&db, path, f))
		return false;
	for (size_t i = 0; i < db.table_count; i++) {
		struct pdb_iter it;
		size_t n = 0;

		pdb_rows(&it, &db, db.tables[i].type);
		while (pdb_next(&it))
			n++;
		printf("%3u %-18s %7zu rows%s%s\n", (unsigned)db.tables[i].type, table_name(path, db.tables[i].type), n,
			it.status == PDB_OK ? "" : "  ", it.status == PDB_OK ? "" : pdb_strerror(it.status));
		ok = ok && it.status == PDB_OK;
	}
	return ok;
}

static void print_text(struct text text)
{
	for (size_t i = 0; i < text.len; i++) {
		uint8_t c = (uint8_t)text.s[i];

		putchar(c < 0x20 || c == 0x7f ? ' ' : c);
	}
}

static bool open_library(struct library *lib, const char *path, const struct buf *f)
{
	enum pdb_status status = library_read(lib, f->data, f->len);

	if (status == PDB_OK)
		return true;
	fprintf(stderr, "%s: %s\n", path, pdb_strerror(status));
	library_free(lib);
	return false;
}

static bool cmd_tracks(const char *path, const struct buf *f)
{
	struct library lib = { 0 };

	if (!open_library(&lib, path, f))
		return false;
	for (size_t i = 0; i < lib.track_count; i++) {
		const struct lib_track *t = &lib.tracks[i];

		printf("%u\t", (unsigned)t->id);
		print_text(t->artist);
		putchar('\t');
		print_text(t->title);
		putchar('\t');
		print_text(t->file_path);
		putchar('\n');
	}
	library_free(&lib);
	return true;
}

// Folders of a damaged database can contain each other: the depth is limited.
static void print_folder(const struct library *lib, uint32_t parent, int depth)
{
	for (size_t i = 0; i < lib->node_count && depth < 16; i++) {
		const struct lib_node *n = &lib->nodes[i];

		if (n->parent != parent || n->id == parent)
			continue;
		printf("%*s", depth * 2, "");
		print_text(n->name);
		if (n->folder) {
			printf("/\n");
			print_folder(lib, n->id, depth + 1);
		} else {
			printf(" (%zu)\n", n->entry_count);
		}
	}
}

static bool cmd_playlists(const char *path, const struct buf *f)
{
	struct library lib = { 0 };

	if (!open_library(&lib, path, f))
		return false;
	print_folder(&lib, 0, 0);
	library_free(&lib);
	return true;
}

static bool cmd_beats(const char *path, const struct buf *f)
{
	struct anlz_section s;
	size_t at = 0;

	if (anlz_check(f->data, f->len, &at) != ANLZ_OK) {
		cmd_check(path, f);
		return false;
	}
	while (anlz_next(f->data, f->len, &at, &s)) {
		size_t count;

		if (strcmp(s.tag, "PQTZ") != 0)
			continue;
		if (anlz_beats_count(&s, &count) != ANLZ_OK) {
			fprintf(stderr, "%s: %s\n", path, anlz_strerror(ANLZ_ERR_BEATS));
			return false;
		}
		for (size_t i = 0; i < count; i++) {
			struct anlz_beat b = anlz_beat_at(&s, i);

			printf("%u\t%u\t%u.%02u\n", (unsigned)b.ms, b.beat, b.bpm100 / 100, b.bpm100 % 100);
		}
		return true;
	}
	fprintf(stderr, "%s: no beats in this file\n", path);
	return false;
}

static bool cmd_cues(const char *path, const struct buf *f)
{
	struct analysis_cues cues = { 0 };
	const struct analysis_bytes file = { f->data, f->len };
	size_t at = 0;

	if (anlz_check(f->data, f->len, &at) != ANLZ_OK) {
		cmd_check(path, f);
		return false;
	}
	if (analysis_read_cues(&cues, file, file) != ANLZ_OK) {
		fprintf(stderr, "%s: %s\n", path, anlz_strerror(ANLZ_ERR_MEMORY));
		analysis_free_cues(&cues);
		return false;
	}
	for (size_t i = 0; i < cues.count; i++) {
		const struct analysis_cue *c = &cues.list[i];

		if (c->slot >= 0 && c->slot < HOT_CUES)
			printf("%c", 'A' + c->slot);
		else
			printf("%s", c->slot == CUE_MEMORY ? "memory" : "?");
		printf("\t%llu\t", (unsigned long long)c->start_us / 1000);
		if (c->end_us > c->start_us)
			printf("%llu", (unsigned long long)c->end_us / 1000);
		putchar('\t');
		print_text(c->comment);
		putchar('\n');
	}
	analysis_free_cues(&cues);
	return true;
}

static bool cmd_rewrite(const char *path, const struct buf *f, const char *to)
{
	struct buf out = { 0 };
	const char *error = NULL;

	if (is_anlz(f)) {
		enum anlz_status status = anlz_rewrite(&out, f->data, f->len);

		if (status != ANLZ_OK)
			error = anlz_strerror(status);
	} else {
		struct pdb db;
		enum pdb_status status = pdb_open(&db, f->data, f->len);

		if (status == PDB_OK)
			status = pdb_rewrite(&out, &db, UINT32_MAX);
		if (status != PDB_OK)
			error = pdb_strerror(status);
	}
	if (error)
		fprintf(stderr, "%s: %s\n", path, error);
	bool ok = !error && file_write_new(to, &out);
	buf_free(&out);
	return ok;
}

static bool cmd_recover(const char *root)
{
	switch (drive_recover(root)) {
	case DRIVE_NOTHING:
		puts("nothing to recover");
		return true;
	case DRIVE_UNDONE:
		puts("undone: the drive is as it was before the change");
		return true;
	case DRIVE_FINISHED:
		puts("finished: the change is complete");
		return true;
	case DRIVE_FAILED:
		break;
	}
	fprintf(stderr, "%s: could not be recovered completely; trying again may help\n", root);
	return false;
}

static int cmd_export(const char *root, const char *path)
{
	struct export_list list;
	struct export_report report = { 0 };
	bool ok = export_list_read(&list, path);

	list.request.root = root;
	if (ok) {
		ok = export_run(&report, &list.request);
		if (!ok)
			fprintf(stderr, "%s: %s\n", root, report.error);
	}
	if (ok) {
		printf("%zu tracks copied, %zu updated, %zu removed; %zu tracks and %zu playlists on the drive\n", report.copied, report.updated, report.removed_tracks, report.tracks,
		       report.playlists);
		for (size_t i = 0; i < report.skipped_count; i++)
			printf("track %lld was left out: %s\n", (long long)report.skipped[i].id, export_skip_text(report.skipped[i].reason));
		if (report.onelibrary)
			printf("rekordbox 7's newer database on this drive was not changed\n");
	}
	export_free(&report);
	export_list_free(&list);
	return ok ? 0 : 1;
}

int main(int argc, char **argv)
{
	if (argc < 3) {
		fputs(USAGE, stderr);
		return 2;
	}

	const char *cmd = argv[1];
	bool rewrite = strcmp(cmd, "rewrite") == 0;

	if (strcmp(cmd, "export") == 0 && argc == 4)
		return cmd_export(argv[2], argv[3]);
	if (strcmp(cmd, "recover") == 0 && argc == 3)
		return cmd_recover(argv[2]) ? 0 : 1;

	bool (*run)(const char *, const struct buf *) = NULL;
	if (strcmp(cmd, "check") == 0)
		run = cmd_check;
	else if (strcmp(cmd, "info") == 0)
		run = cmd_info;
	else if (strcmp(cmd, "tracks") == 0)
		run = cmd_tracks;
	else if (strcmp(cmd, "playlists") == 0)
		run = cmd_playlists;
	else if (strcmp(cmd, "cues") == 0)
		run = cmd_cues;
	else if (strcmp(cmd, "beats") == 0)
		run = cmd_beats;
	if ((!run && !rewrite) || (run != cmd_check && argc != (rewrite ? 4 : 3))) {
		fputs(USAGE, stderr);
		return 2;
	}

	bool ok = true;
	for (int i = 2; i < (rewrite ? 3 : argc); i++) {
		struct buf f = { 0 };

		if (!file_read(argv[i], &f))
			ok = false;
		else if (rewrite)
			ok = cmd_rewrite(argv[i], &f, argv[3]);
		else
			ok = run(argv[i], &f) && ok;
		buf_free(&f);
	}
	return ok ? 0 : 1;
}
