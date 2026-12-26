#define _DEFAULT_SOURCE
#include "export.h"

#include <dirent.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <time.h>

#include "bytes.h"
#include "records.h"

#define SOURCES "/.Recordbox/device.json"
#define CUES "/.Recordbox/cues.json"
#define PICTURES "/.Recordbox/artwork.json"
#define NODES "/.Recordbox/nodes.json"
#define ONELIBRARY "/PIONEER/rekordbox/exportLibrary.db"

#define STOPPED "the export was stopped"

#define MAX_NODES 1000
#define MAX_LABEL 63
#define MAX_KEY 31

// Room that stays free for the databases and the analysis.
#define SPARE_BYTES 50000000

#define FAT32_FILE_MAX UINT32_MAX
#define FAT32_NAME_MAX 255
#define FAT32_FOLDER_MAX 65536

// The library's own playlist and the one it became on the drive.
struct node_link {
	int64_t id;
	uint32_t node;
};

struct place {
	int64_t id;
	size_t index;
};

struct job {
	const struct export_request *req;
	struct export_report *report;
	struct drive drive;
	struct library lib;
	char date[16];

	//
	// Per track of `lib`: the file on the computer, and whether a track of this export has it
	//
	struct text *sources;
	bool *taken;

	//
	// Per track of the export: the id on the drive, 0 when it is not there
	//
	uint32_t *ids;
	struct place *order;		// the tracks, sorted by id

	//
	// Notes on the drive
	//
	struct records cues;
	struct records pictures;
	struct node_link *links;
	size_t link_count;
};

// ---------------------------------------------------------------------------------------
// Small things
// ---------------------------------------------------------------------------------------

const char *export_skip_text(enum export_skip reason)
{
	switch (reason) {
	case EXPORT_NO_FILE:
		return "file not found";
	case EXPORT_FILE_TYPE:
		return "file type not supported by the players";
	case EXPORT_FILE_SIZE:
		return "larger than 4 GB, too big for a FAT32 drive";
	case EXPORT_PATH_LENGTH:
		return "path longer than 255 characters, too long for players reading a FAT32 drive";
	case EXPORT_FOLDER_FULL:
		return "its folder on the drive is full (a FAT32 folder holds 65,536 entries)";
	case EXPORT_NO_WAVEFORM:
		return "no waveforms; it has to be analysed first";
	}
	return "";
}

void export_free(struct export_report *report)
{
	free(report->skipped);
	report->skipped = NULL;
	report->skipped_count = 0;
}

static struct text text_of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

static struct text buf_text(const struct buf *b)
{
	return (struct text){ (const char *)b->data, b->len };
}

static bool fail(struct job *j, const char *why)
{
	if (!j->report->error[0])
		snprintf(j->report->error, sizeof(j->report->error), "%s", why);
	return false;
}

// Whether memory was available and the drive works.
static bool good(struct job *j)
{
	if (j->lib.failed)
		return fail(j, "out of memory");
	return j->drive.failed ? fail(j, j->drive.error) : true;
}

// Texts next to each other, with a NUL behind them that does not count.
static struct text joined(struct job *j, struct text a, struct text b)
{
	struct buf s = { 0 };

	buf_add(&s, a.s, a.len);
	buf_add(&s, b.s, b.len);
	buf_add_u8(&s, '\0');
	if (s.failed)
		j->lib.failed = true;

	struct text t = library_text(&j->lib, s.data, s.len);
	buf_free(&s);
	if (!t.len)
		return TEXT("");
	t.len--;
	return t;
}

static bool write_bytes(struct job *j, struct text path, struct analysis_bytes bytes)
{
	const struct buf b = { .data = (uint8_t *)(uintptr_t)bytes.data, .len = bytes.len };

	return good(j) && (drive_write(&j->drive, joined(j, path, TEXT("")).s, &b) || good(j));
}

static bool starts_with(struct text t, struct text start)
{
	return t.len >= start.len && memcmp(t.s, start.s, start.len) == 0;
}

static bool ends_with(struct text t, struct text end)
{
	return t.len >= end.len && memcmp(t.s + t.len - end.len, end.s, end.len) == 0;
}

static struct text extension(struct text file)
{
	const struct text name = text_file_name(file);

	for (size_t i = name.len; i-- > 1;) {
		if (name.s[i] == '.')
			return (struct text){ name.s + i + 1, name.len - i - 1 };
	}
	return (struct text){ 0 };
}

// The name of a track's file, for the drive.
static struct text name_of(const struct export_track *t)
{
	return t->name.len ? t->name : text_file_name(text_of(t->file));
}

static struct text title_of(const struct export_track *t)
{
	struct text name = name_of(t);
	const struct text ext = extension(name);

	if (!text_blank(t->info.title))
		return t->info.title;
	if (ext.s)
		name.len -= ext.len + 1;
	return name;
}

// What the players call a type of file; 0 for one they cannot play.
static uint16_t file_type(struct text ext)
{
	static const struct {
		struct text ext;
		uint16_t type;
	} types[] = {
		{ { "mp3", 3 }, 1 }, { { "m4a", 3 }, 4 }, { { "aac", 3 }, 4 }, { { "mp4", 3 }, 4 }, { { "alac", 4 }, 4 },
		{ { "flac", 4 }, 5 }, { { "wav", 3 }, 11 }, { { "aif", 3 }, 12 }, { { "aiff", 4 }, 12 },
	};

	for (size_t i = 0; i < sizeof(types) / sizeof(*types); i++) {
		if (text_same_letters(ext, types[i].ext))
			return types[i].type;
	}
	return 0;
}

static uint32_t digits(struct text t, size_t from, size_t to)
{
	uint32_t n = 0;

	for (size_t i = from; i < to; i++)
		n = n > UINT32_MAX / 10 - 1 ? UINT32_MAX / 10 : n * 10 + (uint32_t)(t.s[i] - '0');
	return n;
}

// 2024-12-31 from a date with other separators, or none, or with a time behind it. Empty when
// it is not a full date.
static struct text full_date(struct job *j, struct text t)
{
	uint32_t part[3] = { 0 };
	size_t len[3] = { 0 };
	size_t n = 0;
	char s[16];

	t = text_trim(t);
	for (size_t i = 0; i < t.len && n < 3;) {
		size_t to = i;

		while (to < t.len && t.s[to] >= '0' && t.s[to] <= '9')
			to++;
		if (to > i) {
			part[n] = digits(t, i, to);
			len[n++] = to - i;
		}
		i = to + 1;
	}
	if (n == 1 && len[0] == 8 && t.len == 8) {
		part[1] = digits(t, 4, 6);
		part[2] = digits(t, 6, 8);
		part[0] = digits(t, 0, 4);
		len[0] = 4;
		n = 3;
	}
	if (n < 3 || len[0] != 4 || part[0] == 0 || part[1] < 1 || part[1] > 12 || part[2] < 1 || part[2] > 31)
		return (struct text){ 0 };

	const int size = snprintf(s, sizeof(s), "%04u-%02u-%02u", (unsigned)part[0], (unsigned)part[1], (unsigned)part[2]);
	return library_text(&j->lib, s, (size_t)size);
}

static bool host_file(const char *file, struct stat *st)
{
	return stat(file, st) == 0 && S_ISREG(st->st_mode);
}

static bool skip(struct job *j, const struct export_track *t, enum export_skip reason)
{
	j->report->skipped[j->report->skipped_count++] = (struct export_skipped){ t->id, reason };
	return true;
}

static struct analysis_bytes bytes_of(const struct buf *b)
{
	return (struct analysis_bytes){ b->data, b->len };
}

// ---------------------------------------------------------------------------------------
// Beginning
// ---------------------------------------------------------------------------------------

static void read_notes(struct job *j, struct text path, struct records *r, enum record_kind kind)
{
	struct buf b = { 0 };

	if (drive_load(&j->drive, path, &b))
		records_read(r, &j->lib, kind, b.data, b.len);
	buf_free(&b);
}

static bool read_id(struct text t, int64_t *id)
{
	const bool minus = t.len && t.s[0] == '-';
	uint64_t n = 0;

	if (t.len == minus || t.len > 19u + minus)
		return false;
	for (size_t i = minus; i < t.len; i++) {
		if (t.s[i] < '0' || t.s[i] > '9')
			return false;
		n = n * 10 + (uint64_t)(t.s[i] - '0');
	}
	if (n > INT64_MAX)
		return false;
	*id = minus ? -(int64_t)n : (int64_t)n;
	return true;
}

static bool read_drive(struct job *j)
{
	struct records sources = { 0 };
	struct records nodes = { 0 };

	if (!drive_read(&j->drive, &j->lib))
		return good(j);

	const size_t tracks = j->lib.track_count + j->req->track_count + 1;
	j->sources = calloc(tracks, sizeof(*j->sources));
	j->taken = calloc(tracks, sizeof(*j->taken));
	read_notes(j, TEXT(SOURCES), &sources, RECORD_TEXTS);
	read_notes(j, TEXT(CUES), &j->cues, RECORD_TEXTS);
	read_notes(j, TEXT(PICTURES), &j->pictures, RECORD_TEXTS);
	read_notes(j, TEXT(NODES), &nodes, RECORD_NUMBERS);
	j->links = calloc(nodes.count + j->req->node_count + 1, sizeof(*j->links));
	if (!j->sources || !j->taken || !j->links)
		j->lib.failed = true;
	for (size_t i = 0; i < j->lib.track_count && !j->lib.failed; i++) {
		const struct text *source = records_find(&sources, j->lib.tracks[i].file_path);

		if (source)
			j->sources[i] = *source;
	}
	for (size_t i = 0; i < nodes.count && !j->lib.failed; i++) {
		struct node_link link = { 0, digits(nodes.list[i].value, 0, nodes.list[i].value.len) };

		if (read_id(nodes.list[i].key, &link.id))
			j->links[j->link_count++] = link;
	}
	records_free(&sources);
	records_free(&nodes);
	return good(j);
}

static bool enough_space(struct job *j)
{
	uint64_t need = SPARE_BYTES;
	struct statvfs fs;

	for (size_t i = 0; i < j->req->track_count; i++) {
		const struct export_track *t = &j->req->tracks[i];
		struct stat st;
		bool known = false;

		for (size_t k = 0; k < j->lib.track_count && !known; k++)
			known = text_equal(j->sources[k], text_of(t->file));
		if (!known && host_file(t->file, &st))
			need += (uint64_t)st.st_size;
	}
	if (statvfs(j->drive.root, &fs) == 0 && need > (uint64_t)fs.f_bavail * fs.f_frsize)
		return fail(j, "not enough space on the drive");
	return true;
}

static int by_id(const void *a, const void *b)
{
	const int64_t x = ((const struct place *)a)->id;
	const int64_t y = ((const struct place *)b)->id;

	return (x > y) - (x < y);
}

// ---------------------------------------------------------------------------------------
// My Tags
// ---------------------------------------------------------------------------------------

// The name of the category of a tag; empty for a category.
static struct text category_name(const struct library *lib, const struct lib_tag *t)
{
	for (size_t i = lib->tag_count; i-- > 0;) {
		if (!t->category && lib->tags[i].category && lib->tags[i].id == t->parent)
			return lib->tags[i].name;
	}
	return (struct text){ 0 };
}

// The id of a tag, or of a category; 0 when there is none.
static uint32_t find_tag(const struct library *lib, size_t count, bool category, struct text parent, struct text name)
{
	for (size_t i = count; i-- > 0;) {
		const struct lib_tag *t = &lib->tags[i];

		if (t->category == category && text_equal(t->name, name) && text_equal(category_name(lib, t), parent))
			return t->id;
	}
	return 0;
}

// Replaces the My Tags of the drive. The ones it has keep their ids.
static void set_categories(struct job *j)
{
	struct library *lib = &j->lib;
	const size_t old = lib->tag_count;
	uint32_t next = 1;

	if (!j->req->category_count)
		return;
	for (size_t i = 0; i < old; i++) {
		if (lib->tags[i].id >= next)
			next = lib->tags[i].id + 1;
	}

	// The old ones are needed for their ids until all are done.
	struct lib_tag *list = NULL;
	size_t count = 0;
	size_t room = 0;
	for (size_t c = 0; c < j->req->category_count; c++)
		room += 1 + j->req->categories[c].tag_count;
	list = calloc(room, sizeof(*list));
	if (!list) {
		lib->failed = true;
		return;
	}
	for (size_t c = 0; c < j->req->category_count; c++) {
		const struct export_category *from = &j->req->categories[c];
		uint32_t id = find_tag(lib, old, true, (struct text){ 0 }, from->name);

		id = id ? id : next++;
		list[count++] = (struct lib_tag){ .id = id, .pos = (uint32_t)c, .category = true, .name = from->name };
		for (size_t i = 0; i < from->tag_count; i++) {
			uint32_t tag = find_tag(lib, old, false, from->name, from->tags[i]);

			list[count++] = (struct lib_tag){ .id = tag ? tag : next++, .parent = id, .pos = (uint32_t)i, .name = from->tags[i] };
		}
	}
	lib->tag_count = 0;
	for (size_t i = 0; i < count; i++) {
		struct lib_tag *t = library_add_tag(lib);

		if (t)
			*t = list[i];
	}
	free(list);
}

static void set_tags(struct job *j, struct lib_track *row, const struct export_track *t)
{
	row->tag_count = 0;
	row->tags = library_ids(&j->lib, t->tag_count);
	for (size_t i = 0; row->tags && i < t->tag_count; i++) {
		uint32_t id = find_tag(&j->lib, j->lib.tag_count, false, t->tags[i].category, t->tags[i].name);

		if (id)
			row->tags[row->tag_count++] = id;
	}
}

// ---------------------------------------------------------------------------------------
// Finding a track on the drive
// ---------------------------------------------------------------------------------------

#define NOT_FOUND SIZE_MAX

static bool same_path(const struct job *j, struct text a, struct text b)
{
	return j->req->same_path ? j->req->same_path(j->req->context, a, b) : text_same_letters(a, b);
}

// Whether rekordbox would have given this file the path of a row, with a number or without.
static bool same_name(struct job *j, const struct export_track *t, struct text path)
{
	struct buf b = { 0 };
	bool same = false;

	for (unsigned n = 0; n < 100 && !same && !b.failed; n++) {
		b.len = 0;
		drive_media_path(&j->drive, &b, t->info.artist, t->info.album, name_of(t), n);
		same = !b.failed && same_path(j, path, buf_text(&b));
	}
	if (b.failed)
		j->lib.failed = true;
	buf_free(&b);
	return same;
}

// A track that rekordbox put on the drive: among more than one, title and artist decide.
static size_t find_foreign(struct job *j, const struct export_track *t, uint64_t size)
{
	const uint32_t file_size = size > UINT32_MAX ? UINT32_MAX : (uint32_t)size;
	const struct text title = text_trim(title_of(t));
	const struct text artist = text_trim(t->info.artist);
	size_t both = NOT_FOUND;
	size_t by_title = NOT_FOUND;
	size_t any = NOT_FOUND;
	size_t count = 0;

	for (size_t i = 0; i < j->lib.track_count; i++) {
		const struct lib_track *row = &j->lib.tracks[i];

		if (j->sources[i].len || j->taken[i] || row->file_size != file_size || !same_name(j, t, row->file_path) || drive_look(&j->drive, row->file_path) != DRIVE_PRESENT)
			continue;
		any = i;
		count++;
		if (!text_same_letters(text_trim(row->title), title))
			continue;
		if (by_title == NOT_FOUND)
			by_title = i;
		if (both == NOT_FOUND && text_same_letters(text_trim(row->artist), artist))
			both = i;
	}
	if (both != NOT_FOUND)
		return both;
	return by_title != NOT_FOUND || count != 1 ? by_title : any;
}

// A row whose file is there goes before one whose file is gone.
static size_t find_row(struct job *j, const struct export_track *t, uint64_t size)
{
	size_t gone = NOT_FOUND;

	for (size_t i = 0; i < j->lib.track_count; i++) {
		if (j->taken[i] || !j->sources[i].len || !text_equal(j->sources[i], text_of(t->file)))
			continue;

		const enum drive_file file = drive_look(&j->drive, j->lib.tracks[i].file_path);
		if (file == DRIVE_PRESENT)
			return i;
		if (gone == NOT_FOUND)
			gone = i;
	}
	return gone != NOT_FOUND ? gone : find_foreign(j, t, size);
}

// Another size, or changed after it was copied. FAT keeps times in steps of two seconds.
static bool changed(struct job *j, const struct stat *file, struct text path)
{
	struct stat copy;
	const struct text full = joined(j, text_of(j->drive.root), path);

	if (!full.len || stat(full.s, &copy) != 0)
		return false;
	return file->st_size != copy.st_size || file->st_mtim.tv_sec > copy.st_mtim.tv_sec + 2 ||
	       (file->st_mtim.tv_sec == copy.st_mtim.tv_sec + 2 && file->st_mtim.tv_nsec > copy.st_mtim.tv_nsec);
}

// ---------------------------------------------------------------------------------------
// FAT32
// ---------------------------------------------------------------------------------------

static size_t utf16_units(struct text t)
{
	size_t n = text_chars(t);

	for (size_t i = 0; i < t.len; i++)
		n += (uint8_t)t.s[i] >= 0xf0;
	return n;
}

// Places a name takes in its folder: one, and one for each 13 characters.
static size_t fat_places(struct text name)
{
	return 1 + (utf16_units(name) + 12) / 13;
}

// The limit that a new file does not keep to; 0 for none.
static enum export_skip over_limit(struct job *j, struct text path)
{
	const struct text name = text_file_name(path);
	const struct text folder = { path.s, path.len - name.len };
	size_t used = 2 + fat_places(name);
	struct dirent *e;

	if (utf16_units(path) > FAT32_NAME_MAX)
		return EXPORT_PATH_LENGTH;

	DIR *dir = opendir(joined(j, text_of(j->drive.root), folder).s);
	while (dir && (e = readdir(dir))) {
		if (strcmp(e->d_name, ".") != 0 && strcmp(e->d_name, "..") != 0)
			used += fat_places(text_of(e->d_name));
	}
	if (dir)
		closedir(dir);
	return used > FAT32_FOLDER_MAX ? EXPORT_FOLDER_FULL : 0;
}

// ---------------------------------------------------------------------------------------
// Pictures
// ---------------------------------------------------------------------------------------

#define PICTURE_FOLDER "/PIONEER/Artwork/"

// The number in "/PIONEER/Artwork/00002/a21.jpg"; 0 for another name.
static uint32_t picture_number(struct text path)
{
	const struct text name = text_file_name(path);

	if (name.len < 6 || name.len > 14 || name.s[0] != 'a' || !ends_with(name, TEXT(".jpg")))
		return 0;
	for (size_t i = 1; i < name.len - 4; i++) {
		if (name.s[i] < '0' || name.s[i] > '9')
			return 0;
	}
	return digits(name, 1, name.len - 4);
}

// The larger picture is beside the small one: a21_m.jpg.
static struct text large_picture(struct job *j, struct text path)
{
	const struct text name = text_file_name(path);
	const struct text ext = extension(name);
	const size_t cut = ext.s ? path.len - ext.len - 1 : path.len;

	return joined(j, joined(j, (struct text){ path.s, cut }, TEXT("_m")), (struct text){ path.s + cut, path.len - cut });
}

static struct text new_picture_path(struct job *j)
{
	uint32_t n = 0;

	for (size_t i = 0; i < j->lib.track_count; i++) {
		const uint32_t used = picture_number(j->lib.tracks[i].artwork_path);

		n = used > n ? used : n;
	}
	for (;;) {
		char s[64];

		n++;
		snprintf(s, sizeof(s), PICTURE_FOLDER "%05u/a%u.jpg", (unsigned)(n / 20 + 1), (unsigned)n);

		const struct text path = library_text(&j->lib, s, strlen(s));
		if (j->lib.failed || (drive_look(&j->drive, path) != DRIVE_PRESENT && drive_look(&j->drive, large_picture(j, path)) != DRIVE_PRESENT))
			return path;
	}
}

static bool is_shared(const struct job *j, struct text picture, uint32_t id)
{
	for (size_t i = 0; i < j->lib.track_count; i++) {
		if (j->lib.tracks[i].id != id && text_equal(j->lib.tracks[i].artwork_path, picture))
			return true;
	}
	return false;
}

// One file for each picture: the tracks of an album share it. `path` is the track's present
// one, and is replaced.
static bool set_picture(struct job *j, size_t index, const struct export_picture *from, uint32_t id, struct text *path)
{
	struct export_picture p = *from;
	const struct text *known = p.key.len ? records_find(&j->pictures, p.key) : NULL;

	if (known && drive_look(&j->drive, *known) == DRIVE_PRESENT) {
		*path = *known;
		return true;
	}
	if (p.key.len && j->req->load_picture && !j->req->load_picture(j->req->context, index, &p))
		return fail(j, STOPPED);
	if (!p.small.len || !p.large.len)
		return true;
	if (!starts_with(*path, TEXT(PICTURE_FOLDER)) || drive_look(&j->drive, *path) == DRIVE_BAD_PATH || is_shared(j, *path, id))
		*path = new_picture_path(j);
	if (!write_bytes(j, *path, p.small) || !write_bytes(j, large_picture(j, *path), p.large))
		return false;
	for (size_t i = j->pictures.count; i-- > 0;) {
		if (text_equal(j->pictures.list[i].value, *path))
			records_remove(&j->pictures, i);
	}
	if (p.key.len)
		records_set(&j->pictures, &j->lib, library_text(&j->lib, p.key.s, p.key.len), *path);
	return true;
}

// ---------------------------------------------------------------------------------------
// Analysis
// ---------------------------------------------------------------------------------------

static const struct text analysis_ext[ANALYSIS_FILES] = { { ".DAT", 4 }, { ".EXT", 4 }, { ".2EX", 4 } };

// The path of analysis files without the extension; empty when a track has none.
static struct text analysis_base(const struct job *j, struct text path)
{
	if (!ends_with(path, TEXT(".DAT")) && !ends_with(path, TEXT(".dat")))
		return (struct text){ 0 };
	if (!starts_with(path, TEXT("/PIONEER/USBANLZ/")) && !starts_with(path, TEXT("/.PIONEER/USBANLZ/")))
		return (struct text){ 0 };
	if (drive_look(&j->drive, path) == DRIVE_BAD_PATH)
		return (struct text){ 0 };
	return (struct text){ path.s, path.len - 4 };
}

static bool has_sections(struct analysis_bytes b)
{
	size_t at;

	return b.len && anlz_check(b.data, b.len, &at) == ANLZ_OK;
}

// Builds a track's files. `base` is the place of the ones on the drive, or empty.
static enum anlz_status make_analysis(struct job *j, struct buf out[ANALYSIS_FILES], const struct export_track *t, struct text path, struct text base)
{
	struct analysis a = t->analysis;
	struct buf files[ANALYSIS_FILES] = { { 0 } };
	struct analysis_cues cues = { 0 };
	enum anlz_status status = ANLZ_OK;
	bool present = false;

	a.path = path;
	for (size_t i = 0; i < ANALYSIS_FILES; i++) {
		if (base.len)
			(void)drive_load(&j->drive, joined(j, base, analysis_ext[i]), &files[i]);
		a.drive[i] = bytes_of(&files[i]);
		present = present || has_sections(a.drive[i]);
	}
	if (j->req->keep_cues && present) {
		struct analysis_bytes ext = has_sections(a.drive[ANALYSIS_EXT]) ? a.drive[ANALYSIS_EXT] : (struct analysis_bytes){ 0 };
		struct analysis_bytes dat = has_sections(a.drive[ANALYSIS_DAT]) ? a.drive[ANALYSIS_DAT] : (struct analysis_bytes){ 0 };

		status = analysis_read_cues(&cues, ext, dat);
		a.cues = cues.list;
		a.cue_count = cues.count;
	}
	if (status == ANLZ_OK)
		status = analysis_write(out, &a);
	analysis_free_cues(&cues);
	for (size_t i = 0; i < ANALYSIS_FILES; i++)
		buf_free(&files[i]);
	return status;
}

// Notes which cues the drive has now, to see later whether they were changed on a player.
static bool note_cues(struct job *j, const struct buf files[ANALYSIS_FILES], struct text path)
{
	struct analysis_cues cues = { 0 };
	char code[CUES_CODE];
	bool ok = analysis_read_cues(&cues, bytes_of(&files[ANALYSIS_EXT]), bytes_of(&files[ANALYSIS_DAT])) == ANLZ_OK && analysis_cues_code(code, &cues);

	if (ok)
		records_set(&j->cues, &j->lib, path, library_text(&j->lib, code, strlen(code)));
	analysis_free_cues(&cues);
	return ok || fail(j, "the cues that were written could not be read again");
}

// A MessagePack map with the one key "embedding".
static bool is_embedding(struct analysis_bytes b)
{
	return b.len > 11 && memcmp(b.data, "\x81\xa9" "embedding", 11) == 0;
}

static bool write_analysis(struct job *j, const struct buf files[ANALYSIS_FILES], const struct export_track *t, struct text path, struct text *base)
{
	struct buf b = { 0 };
	bool ok = true;

	if (!base->len) {
		ok = drive_new_analysis_path(&j->drive, &b, path);
		*base = library_text(&j->lib, b.data, b.len);
		buf_free(&b);
	}
	for (size_t i = 0; ok && i < ANALYSIS_FILES; i++)
		ok = write_bytes(j, joined(j, *base, analysis_ext[i]), bytes_of(&files[i]));
	if (ok && is_embedding(t->embedding))
		ok = write_bytes(j, joined(j, *base, TEXT(".3EX")), t->embedding);
	return good(j) && ok && note_cues(j, files, path);
}

// ---------------------------------------------------------------------------------------
// One track
// ---------------------------------------------------------------------------------------

// The number of times a row was exported is one of its texts.
static void count_export(struct job *j, struct text *count)
{
	const struct text t = text_trim(*count);
	char s[16];

	if (!t.len || t.len > 9)
		return;
	for (size_t i = 0; i < t.len; i++) {
		if (t.s[i] < '0' || t.s[i] > '9')
			return;
	}

	const uint32_t n = digits(t, 0, t.len) + 1;
	const int len = snprintf(s, sizeof(s), "%u", (unsigned)(n > 999999 ? 999999 : n));
	*count = library_text(&j->lib, s, (size_t)len);
}

static bool set_row(struct job *j, size_t index, const struct export_track *t, size_t at, uint32_t id, struct text path, struct text base)
{
	const struct lib_track old = j->lib.tracks[at];
	const struct text full = joined(j, text_of(j->drive.root), path);
	struct lib_track row = t->info;
	struct stat st;

	row.id = id;
	row.title = title_of(t);
	row.key = text_clip(text_trim(row.key), MAX_KEY);
	row.date_added = full_date(j, row.date_added);
	if (!row.date_added.len)
		row.date_added = text_of(j->date);
	row.release_date = full_date(j, row.release_date);
	row.analyze_date = text_of(j->date);
	row.rating = row.rating > 5 ? 5 : row.rating;
	row.color = row.color > TRACK_COLORS ? TRACK_COLORS : row.color;
	row.year = row.year > 9999 ? 9999 : row.year;
	row.sample_depth = row.sample_depth ? row.sample_depth : 16;
	row.file_type = file_type(extension(text_of(t->file)));
	row.file_path = path;
	row.analyze_path = joined(j, base, analysis_ext[ANALYSIS_DAT]);
	row.artwork_path = old.artwork_path;
	row.play_count = old.play_count;
	row.from_drive = old.from_drive;
	memcpy(row.drive_head, old.drive_head, sizeof(row.drive_head));
	memcpy(row.drive_texts, old.drive_texts, sizeof(row.drive_texts));
	if (row.from_drive)
		count_export(j, &row.drive_texts[2]);
	set_tags(j, &row, t);
	if (!good(j) || !set_picture(j, index, &t->picture, id, &row.artwork_path))
		return good(j);
	if (stat(full.s, &st) != 0)
		return fail(j, "a file that was copied is gone");
	row.file_size = (uint64_t)st.st_size > UINT32_MAX ? UINT32_MAX : (uint32_t)st.st_size;
	j->lib.tracks[at] = row;
	return good(j);
}

static uint32_t new_id(const struct library *lib)
{
	return lib->track_count ? lib->tracks[lib->track_count - 1].id + 1 : 1;
}

static bool add_track(struct job *j, size_t index)
{
	const struct export_track *t = &j->req->tracks[index];
	const struct text file = text_of(t->file);
	struct stat st;

	if (!host_file(t->file, &st)) {
		// The playlists keep the copy on the drive.
		for (size_t i = 0; i < j->lib.track_count; i++) {
			if (j->sources[i].len && text_equal(j->sources[i], file) && drive_look(&j->drive, j->lib.tracks[i].file_path) == DRIVE_PRESENT) {
				j->ids[index] = j->lib.tracks[i].id;
				return true;
			}
		}
		return skip(j, t, EXPORT_NO_FILE);
	}
	if (!file_type(extension(file)))
		return skip(j, t, EXPORT_FILE_TYPE);
	if (j->req->fat32 && (uint64_t)st.st_size > FAT32_FILE_MAX)
		return skip(j, t, EXPORT_FILE_SIZE);

	size_t at = find_row(j, t, (uint64_t)st.st_size);
	struct text path = { 0 };
	struct text base = { 0 };
	enum drive_file present = DRIVE_BAD_PATH;
	if (at != NOT_FOUND) {
		path = j->lib.tracks[at].file_path;
		present = drive_look(&j->drive, path);
		base = analysis_base(j, j->lib.tracks[at].analyze_path);
	}
	if (present == DRIVE_BAD_PATH) {
		struct buf b = { 0 };

		if (!drive_new_media_path(&j->drive, &b, t->info.artist, t->info.album, name_of(t))) {
			buf_free(&b);
			return good(j);
		}
		path = library_text(&j->lib, b.data, b.len);
		buf_free(&b);

		const enum export_skip limit = j->req->fat32 ? over_limit(j, path) : 0;
		if (limit)
			return skip(j, t, limit);
	}

	struct export_track loaded = *t;
	if (j->req->load && !j->req->load(j->req->context, index, &loaded))
		return fail(j, STOPPED);

	// Before the copy, which takes longer and is of no use without it.
	struct buf files[ANALYSIS_FILES] = { { 0 } };
	const enum anlz_status status = make_analysis(j, files, &loaded, path, base);
	bool ok = status == ANLZ_OK && good(j);
	if (ok && (present != DRIVE_PRESENT || (j->req->copy_changed && changed(j, &st, path)))) {
		ok = drive_copy(&j->drive, t->file, joined(j, path, TEXT("")).s);
		j->report->copied++;
	} else {
		j->report->updated += ok;
	}
	ok = ok && write_analysis(j, files, &loaded, path, &base);
	for (size_t i = 0; i < ANALYSIS_FILES; i++)
		buf_free(&files[i]);
	if (status == ANLZ_ERR_WAVE)
		return skip(j, t, EXPORT_NO_WAVEFORM);
	if (status != ANLZ_OK)
		return fail(j, anlz_strerror(status));
	if (!ok)
		return good(j) && fail(j, "a track could not be written");

	uint32_t id;
	if (at == NOT_FOUND) {
		id = new_id(&j->lib);
		if (!id)
			return fail(j, "the drive has no ids left for new tracks");
		at = j->lib.track_count;

		struct lib_track *row = library_add_track(&j->lib);
		if (!row)
			return good(j);
		row->id = id;
	} else {
		id = j->lib.tracks[at].id;
	}
	j->taken[at] = true;
	j->sources[at] = file;
	j->ids[index] = id;
	return set_row(j, index, &loaded, at, id, path, base);
}

// ---------------------------------------------------------------------------------------
// Playlists
// ---------------------------------------------------------------------------------------

static uint32_t track_on_drive(const struct job *j, int64_t id)
{
	size_t from = 0;
	size_t to = j->req->track_count;

	while (from < to) {
		size_t mid = from + (to - from) / 2;

		if (j->order[mid].id < id)
			from = mid + 1;
		else
			to = mid;
	}
	return from < j->req->track_count && j->order[from].id == id ? j->ids[j->order[from].index] : 0;
}

static bool is_claimed(const uint32_t *claimed, size_t count, uint32_t id)
{
	for (size_t i = 0; i < count; i++) {
		if (claimed[i] == id)
			return true;
	}
	return false;
}

static struct node_link *find_link(const struct job *j, int64_t id)
{
	for (size_t i = 0; id && i < j->link_count; i++) {
		if (j->links[i].id == id)
			return &j->links[i];
	}
	return NULL;
}

// The node this playlist became before, or one with its name that no other playlist became.
static size_t find_node(const struct job *j, const struct export_node *n, uint32_t parent, const uint32_t *claimed, size_t claimed_count)
{
	const struct node_link *link = find_link(j, n->id);
	size_t by_name = NOT_FOUND;

	for (size_t i = 0; i < j->lib.node_count; i++) {
		const struct lib_node *node = &j->lib.nodes[i];
		bool other = false;

		if (node->parent != parent || node->folder != n->folder || is_claimed(claimed, claimed_count, node->id))
			continue;
		if (link && link->node == node->id)
			return i;
		if (by_name != NOT_FOUND || !text_equal(node->name, n->name))
			continue;
		for (size_t k = 0; n->id && k < j->link_count; k++)
			other = other || (j->links[k].node == node->id && j->links[k].id != n->id);
		if (!other)
			by_name = i;
	}
	return by_name;
}

static struct lib_node *add_node(struct library *lib, uint32_t parent, bool folder)
{
	uint32_t id = 1;
	uint32_t seq = 0;

	for (size_t i = 0; i < lib->node_count; i++) {
		id = lib->nodes[i].id >= id ? lib->nodes[i].id + 1 : id;
		seq += lib->nodes[i].parent == parent;
	}

	struct lib_node *node = library_add_node(lib);
	if (node) {
		node->id = id;
		node->parent = parent;
		node->seq = seq;
		node->folder = folder;
	}
	return node;
}

static bool set_nodes(struct job *j)
{
	const size_t count = j->req->node_count;
	uint32_t *ids = calloc(count + 1, sizeof(*ids));

	if (!ids)
		j->lib.failed = true;
	for (size_t i = 0; i < count && good(j); i++) {
		const struct export_node *n = &j->req->nodes[i];
		struct lib_node *node;

		if (n->parent > i || (n->parent && !j->req->nodes[n->parent - 1].folder)) {
			fail(j, "a playlist is not in an earlier folder");
			break;
		}

		const uint32_t parent = n->parent ? ids[n->parent - 1] : 0;
		const size_t at = find_node(j, n, parent, ids, i);
		node = at != NOT_FOUND ? &j->lib.nodes[at] : add_node(&j->lib, parent, n->folder);
		if (!node)
			break;
		ids[i] = node->id;
		node->name = n->name;
		if (!n->folder) {
			node->entry_count = 0;
			node->entries = library_ids(&j->lib, n->track_count);
			for (size_t k = 0; node->entries && k < n->track_count; k++) {
				const uint32_t id = track_on_drive(j, n->tracks[k]);

				if (id)
					node->entries[node->entry_count++] = id;
			}
		}
		if (n->id) {
			struct node_link *link = find_link(j, n->id);

			link = link ? link : &j->links[j->link_count++];
			*link = (struct node_link){ n->id, node->id };
		}
	}
	free(ids);
	return good(j) && !j->report->error[0];
}

// ---------------------------------------------------------------------------------------
// Removing
// ---------------------------------------------------------------------------------------

static bool file_in_use(const struct job *j, struct text path)
{
	for (size_t i = 0; i < j->lib.track_count; i++) {
		if (same_path(j, j->lib.tracks[i].file_path, path))
			return true;
	}
	return false;
}

// A path that is not on the drive is left alone: the database can come from anyone.
static bool delete_file(struct job *j, struct text path)
{
	if (drive_look(&j->drive, path) != DRIVE_PRESENT || file_in_use(j, path))
		return good(j);
	return drive_delete(&j->drive, joined(j, path, TEXT("")).s) || good(j);
}

static bool delete_files(struct job *j, const struct lib_track *gone)
{
	const struct text base = analysis_base(j, gone->analyze_path);
	const struct text picture = gone->artwork_path;
	bool ok = delete_file(j, gone->file_path);

	for (size_t i = 0; ok && base.len && i < ANALYSIS_FILES; i++)
		ok = delete_file(j, joined(j, base, analysis_ext[i]));
	if (ok && base.len)
		ok = delete_file(j, joined(j, base, TEXT(".3EX")));
	if (ok && (starts_with(picture, TEXT(PICTURE_FOLDER)) || starts_with(picture, TEXT("/." "PIONEER/Artwork/"))) && !is_shared(j, picture, 0))
		ok = delete_file(j, large_picture(j, picture)) && delete_file(j, picture);
	return ok;
}

static bool remove_nodes(struct job *j)
{
	const size_t before = j->lib.node_count;
	size_t count = 0;

	if (!j->req->remove_node_count)
		return true;

	uint32_t *ids = library_remove_nodes(&j->lib, j->req->remove_nodes, j->req->remove_node_count, &count);
	j->report->removed_lists = before - j->lib.node_count;
	if (!good(j) || !j->req->remove_unused)
		return good(j);
	count = library_unused_tracks(&j->lib, ids, count);

	struct lib_track *gone = calloc(count + 1, sizeof(*gone));
	size_t n = 0;
	if (!gone)
		j->lib.failed = true;
	for (size_t i = 0; i < count && gone; i++) {
		const struct lib_track *t = library_find_track(&j->lib, ids[i]);

		if (t)
			gone[n++] = *t;
	}
	j->report->removed_tracks = library_remove_tracks(&j->lib, ids, count);

	// The newer database can still use the files.
	bool ok = good(j);
	for (size_t i = 0; i < n && ok && !j->report->onelibrary; i++)
		ok = delete_files(j, &gone[i]);
	free(gone);
	return ok;
}

// ---------------------------------------------------------------------------------------
// Settings and notes
// ---------------------------------------------------------------------------------------

static bool write_notes(struct job *j, struct text path, const struct records *r, enum record_kind kind)
{
	struct buf b = { 0 };

	records_write(&b, r, kind);
	if (b.failed)
		j->lib.failed = true;

	bool ok = good(j) && write_bytes(j, path, bytes_of(&b));
	buf_free(&b);
	return ok;
}

// Before tracks are removed: `sources` belongs to the list as it is now.
static bool write_sources(struct job *j)
{
	struct records r = { 0 };

	for (size_t i = 0; i < j->lib.track_count; i++) {
		if (j->sources[i].len)
			records_set(&r, &j->lib, j->lib.tracks[i].file_path, j->sources[i]);
	}

	bool ok = write_notes(j, TEXT(SOURCES), &r, RECORD_TEXTS);
	records_free(&r);
	return ok;
}

static bool write_links(struct job *j)
{
	struct records r = { 0 };

	for (size_t i = 0; i < j->link_count; i++) {
		bool present = false;
		char id[24];
		char node[16];

		for (size_t k = 0; k < j->lib.node_count && !present; k++)
			present = j->lib.nodes[k].id == j->links[i].node;
		if (!present)
			continue;
		snprintf(id, sizeof(id), "%lld", (long long)j->links[i].id);
		snprintf(node, sizeof(node), "%u", (unsigned)j->links[i].node);
		records_set(&r, &j->lib, library_text(&j->lib, id, strlen(id)), library_text(&j->lib, node, strlen(node)));
	}

	bool ok = write_notes(j, TEXT(NODES), &r, RECORD_NUMBERS);
	records_free(&r);
	return ok;
}

// Forgets cues and pictures that no track has.
static bool write_track_notes(struct job *j)
{
	struct records paths = { 0 };
	struct records pictures = { 0 };
	const struct text none = { 0 };

	for (size_t i = 0; i < j->lib.track_count; i++) {
		records_set(&paths, &j->lib, j->lib.tracks[i].file_path, none);
		records_set(&pictures, &j->lib, j->lib.tracks[i].artwork_path, none);
	}
	for (size_t i = j->cues.count; i-- > 0;) {
		if (!records_find(&paths, j->cues.list[i].key))
			records_remove(&j->cues, i);
	}
	for (size_t i = j->pictures.count; i-- > 0;) {
		if (!records_find(&pictures, j->pictures.list[i].value))
			records_remove(&j->pictures, i);
	}
	records_free(&paths);
	records_free(&pictures);
	return write_notes(j, TEXT(CUES), &j->cues, RECORD_TEXTS) && write_notes(j, TEXT(PICTURES), &j->pictures, RECORD_TEXTS);
}

static bool write_settings(struct job *j)
{
	struct settings s = j->req->settings;
	bool ok = true;

	for (enum settings_file f = 0; f < SETTINGS_FILES && ok; f++) {
		const struct text path = joined(j, TEXT("/PIONEER/"), text_of(settings_file_name(f)));
		struct buf b = { 0 };

		if (drive_load(&j->drive, path, &b))
			(void)settings_keep_unknown(&s, f, b.data, b.len);
		b.len = 0;
		settings_write(&b, &s, f);
		if (b.failed)
			j->lib.failed = true;
		ok = good(j) && write_bytes(j, path, bytes_of(&b));
		buf_free(&b);
	}
	return ok;
}

static void set_drive_names(struct job *j)
{
	if (j->req->device_name)
		j->lib.device_name = text_clip(text_trim(*j->req->device_name), MAX_LABEL);
	if (j->req->color_names) {
		j->lib.has_color_names = true;
		for (size_t i = 0; i < TRACK_COLORS; i++)
			j->lib.color_names[i] = text_clip(text_trim(j->req->color_names[i]), MAX_LABEL);
	}
	if (j->req->browse) {
		j->lib.has_browse = true;
		j->lib.browse = *j->req->browse;
	}
}

// ---------------------------------------------------------------------------------------
// The export
// ---------------------------------------------------------------------------------------

static bool go_on(struct job *j, size_t done)
{
	const struct export_request *r = j->req;

	return !r->progress || r->progress(r->context, done, r->track_count) || fail(j, STOPPED);
}

static bool sort_tracks(struct job *j)
{
	const size_t n = j->req->track_count;

	j->order = calloc(n + 1, sizeof(*j->order));
	j->ids = calloc(n + 1, sizeof(*j->ids));
	j->report->skipped = calloc(n + 1, sizeof(*j->report->skipped));
	if (!j->order || !j->ids || !j->report->skipped)
		j->lib.failed = true;
	if (!good(j))
		return false;
	for (size_t i = 0; i < n; i++)
		j->order[i] = (struct place){ j->req->tracks[i].id, i };
	qsort(j->order, n, sizeof(*j->order), by_id);
	for (size_t i = 1; i < n; i++) {
		if (j->order[i].id == j->order[i - 1].id)
			return fail(j, "two tracks have the same id");
	}
	return true;
}

static bool run(struct job *j)
{
	const struct export_request *r = j->req;

	if (!sort_tracks(j))
		return false;
	if (!drive_begin(&j->drive, r->root))
		return good(j) && false;
	j->drive.spell = r->spell;
	j->drive.spell_context = r->context;
	if (!read_drive(j) || !enough_space(j))
		return good(j) && false;
	j->report->onelibrary = drive_look(&j->drive, TEXT(ONELIBRARY)) == DRIVE_PRESENT;
	set_categories(j);
	for (size_t i = 0; i < r->track_count; i++) {
		if (!good(j) || !go_on(j, i) || !add_track(j, j->order[i].index) || !good(j))
			return false;
	}
	if (!set_nodes(j) || !write_sources(j) || !remove_nodes(j))
		return false;
	if (j->lib.node_count > MAX_NODES)
		return fail(j, "a drive cannot have more than 1000 playlists and folders");
	set_drive_names(j);
	if (!write_track_notes(j) || !write_links(j) || !write_settings(j) || !go_on(j, r->track_count))
		return false;
	return drive_commit(&j->drive, &j->lib, text_of(j->date)) || (good(j) && false);
}

bool export_run(struct export_report *report, const struct export_request *request)
{
	struct job *j = calloc(1, sizeof(*j));
	const time_t now = time(NULL);
	struct tm tm;

	*report = (struct export_report){ 0 };
	if (!j) {
		snprintf(report->error, sizeof(report->error), "out of memory");
		return false;
	}
	j->req = request;
	j->report = report;
	j->drive.log = -1;

	bool ok = localtime_r(&now, &tm) && strftime(j->date, sizeof(j->date), "%Y-%m-%d", &tm);
	ok = ok ? run(j) : fail(j, "the date is not known");
	if (!ok)
		(void)good(j);

	// It adds to the message when not everything could be put back.
	const size_t before = strlen(j->drive.error);
	drive_end(&j->drive);
	const size_t len = strlen(report->error);
	if (strlen(j->drive.error) > before)
		snprintf(report->error + len, sizeof(report->error) - len, "%s", j->drive.error + before);
	if (ok) {
		report->tracks = j->lib.track_count;
		for (size_t i = 0; i < j->lib.node_count; i++)
			report->playlists += !j->lib.nodes[i].folder;
	} else if (!report->error[0]) {
		fail(j, "the export failed");
	}
	library_free(&j->lib);
	records_free(&j->cues);
	records_free(&j->pictures);
	free(j->sources);
	free(j->taken);
	free(j->ids);
	free(j->order);
	free(j->links);
	free(j);
	return ok;
}
