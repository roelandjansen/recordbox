#define _DEFAULT_SOURCE
#include "change.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "analysis.h"

#define ONELIBRARY "/PIONEER/rekordbox/exportLibrary.db"

#define MAX_LABEL 63

const struct text analysis_extensions[ANALYSIS_FILES] = { { ".DAT", 4 }, { ".EXT", 4 }, { ".2EX", 4 } };

static bool good(const struct drive *d, const struct library *lib)
{
	return !d->failed && !lib->failed;
}

// ---------------------------------------------------------------------------------------
// Files of a track
// ---------------------------------------------------------------------------------------

struct text change_analysis_base(const struct drive *d, struct text path)
{
	if (!text_ends_with(path, TEXT(".DAT")) && !text_ends_with(path, TEXT(".dat")))
		return (struct text){ 0 };
	if (!text_starts_with(path, TEXT("/PIONEER/USBANLZ/")) && !text_starts_with(path, TEXT("/.PIONEER/USBANLZ/")))
		return (struct text){ 0 };
	if (drive_look(d, path) == DRIVE_BAD_PATH)
		return (struct text){ 0 };
	return (struct text){ path.s, path.len - 4 };
}

struct text change_large_picture(struct library *lib, struct text path)
{
	const struct text ext = text_extension(text_file_name(path));
	const size_t cut = ext.s ? path.len - ext.len - 1 : path.len;

	return library_join(lib, library_join(lib, (struct text){ path.s, cut }, TEXT("_m")), (struct text){ path.s + cut, path.len - cut });
}

bool change_picture_used(const struct library *lib, struct text picture, size_t except)
{
	for (size_t i = 0; i < lib->track_count; i++) {
		if (i != except && text_equal(lib->tracks[i].artwork_path, picture))
			return true;
	}
	return false;
}

bool change_same_path(const struct path_rule *rule, struct text a, struct text b)
{
	return rule->same ? rule->same(rule->context, a, b) : text_same_letters(a, b);
}

// ---------------------------------------------------------------------------------------
// Removing
// ---------------------------------------------------------------------------------------

static bool file_in_use(const struct library *lib, const struct path_rule *rule, struct text path)
{
	for (size_t i = 0; i < lib->track_count; i++) {
		if (change_same_path(rule, lib->tracks[i].file_path, path))
			return true;
	}
	return false;
}

// A path that is not on the drive is left alone: the database can come from anyone.
static bool delete_file(struct drive *d, struct library *lib, const struct path_rule *rule, struct text path)
{
	if (!good(d, lib))
		return false;
	if (drive_look(d, path) != DRIVE_PRESENT || file_in_use(lib, rule, path))
		return true;

	const struct text full = library_join(lib, path, TEXT(""));
	return good(d, lib) && drive_delete(d, full.s);
}

static bool delete_files(struct drive *d, struct library *lib, const struct path_rule *rule, const struct lib_track *gone)
{
	const struct text base = change_analysis_base(d, gone->analyze_path);
	const struct text picture = gone->artwork_path;
	bool ok = delete_file(d, lib, rule, gone->file_path);

	for (size_t i = 0; ok && base.len && i < ANALYSIS_FILES; i++)
		ok = delete_file(d, lib, rule, library_join(lib, base, analysis_extensions[i]));
	if (ok && base.len)
		ok = delete_file(d, lib, rule, library_join(lib, base, TEXT(".3EX")));
	if (ok && (text_starts_with(picture, TEXT(PICTURE_FOLDER)) || text_starts_with(picture, TEXT("/.PIONEER/Artwork/"))) && !change_picture_used(lib, picture, SIZE_MAX))
		ok = delete_file(d, lib, rule, change_large_picture(lib, picture)) && delete_file(d, lib, rule, picture);
	return ok;
}

bool change_has_onelibrary(const struct drive *d)
{
	return drive_look(d, TEXT(ONELIBRARY)) == DRIVE_PRESENT;
}

bool change_remove_tracks(struct drive *d, struct library *lib, const struct path_rule *rule, uint32_t *ids, size_t *count)
{
	const size_t wanted = library_sort_ids(ids, *count);
	struct lib_track *gone = calloc(wanted + 1, sizeof(*gone));
	size_t n = 0;

	*count = 0;
	if (!gone)
		lib->failed = true;
	if (!good(d, lib)) {
		free(gone);
		return false;
	}
	for (size_t i = 0; i < wanted; i++) {
		const struct lib_track *t = library_find_track(lib, ids[i]);

		if (t)
			gone[n++] = *t;
	}
	*count = library_remove_tracks(lib, ids, wanted);

	// The newer database can still use the files.
	bool ok = true;
	if (!change_has_onelibrary(d)) {
		for (size_t i = 0; i < n && ok; i++)
			ok = delete_files(d, lib, rule, &gone[i]);
	}
	free(gone);
	return ok;
}

bool change_remove_nodes(struct drive *d, struct library *lib, const struct path_rule *rule, const uint32_t *ids, size_t count, bool unused, size_t *lists, size_t *tracks)
{
	const size_t before = lib->node_count;
	size_t found = 0;

	*lists = 0;
	*tracks = 0;
	if (!count)
		return good(d, lib);

	uint32_t *in_them = library_remove_nodes(lib, ids, count, &found);
	if (!good(d, lib))
		return false;
	*lists = before - lib->node_count;
	if (!unused)
		return true;
	*tracks = library_unused_tracks(lib, in_them, found);
	return change_remove_tracks(d, lib, rule, in_them, tracks);
}

// ---------------------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------------------

bool change_settings(struct drive *d, struct library *lib, const struct settings *settings)
{
	struct settings s = *settings;

	for (enum settings_file f = 0; f < SETTINGS_FILES && good(d, lib); f++) {
		const char *name = settings_file_name(f);
		const struct text path = library_join(lib, TEXT("/PIONEER/"), (struct text){ name, strlen(name) });
		struct buf b = { 0 };

		if (drive_load(d, path, &b))
			(void)settings_keep_unknown(&s, f, b.data, b.len);
		b.len = 0;
		settings_write(&b, &s, f);
		if (b.failed)
			lib->failed = true;
		if (good(d, lib))
			(void)drive_write(d, path.s, &b);
		buf_free(&b);
	}
	return good(d, lib);
}

void change_names(struct library *lib, const struct text *device_name, const struct text *color_names, const struct lib_browse *browse)
{
	if (device_name)
		lib->device_name = text_clip(text_trim(*device_name), MAX_LABEL);
	if (color_names) {
		lib->has_color_names = true;
		for (size_t i = 0; i < TRACK_COLORS; i++)
			lib->color_names[i] = text_clip(text_trim(color_names[i]), MAX_LABEL);
	}
	if (browse) {
		lib->has_browse = true;
		lib->browse = *browse;
	}
}

bool change_date(char date[16])
{
	const time_t now = time(NULL);
	struct tm tm;

	return localtime_r(&now, &tm) && strftime(date, 16, "%Y-%m-%d", &tm);
}

// ---------------------------------------------------------------------------------------
// A change on its own
// ---------------------------------------------------------------------------------------

static bool stop(struct change_report *report, enum change_problem problem, const char *why)
{
	report->problem = problem;
	snprintf(report->error, sizeof(report->error), "%s", why);
	return false;
}

static bool run(struct drive *d, struct library *lib, struct change_report *report, const struct change_request *r)
{
	char date[16];
	size_t count = r->track_count;

	if (!change_date(date))
		return stop(report, CHANGE_FAILED, "the date is not known");
	if (!drive_begin(d, r->root))
		return false;
	if (!drive_read(d, lib))
		return stop(report, CHANGE_UNREADABLE, d->error);
	for (size_t i = 0; i < r->history_count; i++) {
		if (!library_remove_histories(lib, &r->histories[i], 1))
			return stop(report, CHANGE_NO_HISTORY, "the history is not on the drive");
	}
	if (!change_remove_nodes(d, lib, &r->paths, r->nodes, r->node_count, r->remove_unused, &report->removed_lists, &report->removed_tracks))
		return false;
	if (count) {
		uint32_t *ids = library_ids(lib, count);

		if (!ids)
			return false;
		memcpy(ids, r->tracks, count * sizeof(*ids));
		if (!change_remove_tracks(d, lib, &r->paths, ids, &count))
			return false;
		report->removed_tracks += count;
	}
	change_names(lib, r->device_name, r->color_names, r->browse);
	if (r->settings && !change_settings(d, lib, r->settings))
		return false;
	return good(d, lib) && drive_commit(d, lib, (struct text){ date, strlen(date) });
}

bool change_run(struct change_report *report, const struct change_request *request)
{
	struct drive *d = calloc(1, sizeof(*d));
	struct library lib = { 0 };

	*report = (struct change_report){ 0 };
	if (!d)
		return stop(report, CHANGE_FAILED, "out of memory");
	d->log = -1;

	const bool ok = run(d, &lib, report, request);
	const bool full = lib.failed && !d->failed;
	const size_t before = strlen(d->error);

	// It adds to the message when not everything could be put back.
	drive_end(d);
	if (!ok) {
		const size_t len = strlen(report->error);

		report->removed_lists = 0;
		report->removed_tracks = 0;
		if (len)
			snprintf(report->error + len, sizeof(report->error) - len, "%s", d->error + before);
		else
			stop(report, CHANGE_FAILED, full ? "out of memory" : d->error);
	}
	library_free(&lib);
	free(d);
	return ok;
}
