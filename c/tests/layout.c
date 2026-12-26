// Sizes of the structs that the app hands to export_run(), and the places of their fields. The
// test in app/src/export/c_export.rs compares them with its own.

#include <stddef.h>

#include "export.h"

#define SIZE(type) sizeof(struct type)
#define AT(type, field) offsetof(struct type, field)

extern const size_t recordbox_layout[];
extern const size_t recordbox_layout_count;

const size_t recordbox_layout[] = {
	SIZE(text), AT(text, len),
	SIZE(buf), AT(buf, len), AT(buf, cap), AT(buf, failed),
	SIZE(lib_track), AT(lib_track, artist), AT(lib_track, key), AT(lib_track, title), AT(lib_track, analyze_date),
	AT(lib_track, file_path), AT(lib_track, artwork_path), AT(lib_track, track_no), AT(lib_track, file_size), AT(lib_track, disc_no),
	AT(lib_track, play_count), AT(lib_track, rating), AT(lib_track, autoload), AT(lib_track, tags), AT(lib_track, tag_count),
	AT(lib_track, from_drive), AT(lib_track, drive_head), AT(lib_track, drive_texts),
	SIZE(lib_browse), AT(lib_browse, category_count), AT(lib_browse, sorts), AT(lib_browse, sort_count),
	SIZE(analysis_beat), AT(analysis_beat, bpm), AT(analysis_beat, beat),
	SIZE(analysis_cue), AT(analysis_cue, start_us), AT(analysis_cue, end_us), AT(analysis_cue, color), AT(analysis_cue, active_loop), AT(analysis_cue, comment),
	SIZE(analysis_wave), AT(analysis_wave, small), AT(analysis_wave, rgb), AT(analysis_wave, bands), AT(analysis_wave, blue_detail), AT(analysis_wave, blue_count),
	AT(analysis_wave, rgb_detail), AT(analysis_wave, bands_detail), AT(analysis_wave, detail_count), AT(analysis_wave, gain),
	SIZE(analysis_bytes), AT(analysis_bytes, len),
	SIZE(analysis), AT(analysis, samples), AT(analysis, beats), AT(analysis, beat_count), AT(analysis, bar_start), AT(analysis, cues), AT(analysis, cue_count),
	AT(analysis, wave), AT(analysis, phrases), AT(analysis, vocals), AT(analysis, rekordbox), AT(analysis, grid_same), AT(analysis, drive),
	SIZE(export_tag), AT(export_tag, name),
	SIZE(export_category), AT(export_category, tags), AT(export_category, tag_count),
	SIZE(export_picture), AT(export_picture, small), AT(export_picture, large),
	SIZE(export_track), AT(export_track, file), AT(export_track, name), AT(export_track, info), AT(export_track, tags), AT(export_track, tag_count),
	AT(export_track, analysis), AT(export_track, picture), AT(export_track, embedding),
	SIZE(export_node), AT(export_node, parent), AT(export_node, folder), AT(export_node, name), AT(export_node, tracks), AT(export_node, track_count),
	SIZE(export_request), AT(export_request, fat32), AT(export_request, tracks), AT(export_request, track_count), AT(export_request, nodes), AT(export_request, node_count),
	AT(export_request, settings), AT(export_request, browse), AT(export_request, device_name), AT(export_request, color_names), AT(export_request, categories),
	AT(export_request, category_count), AT(export_request, copy_changed), AT(export_request, keep_cues), AT(export_request, remove_nodes),
	AT(export_request, remove_node_count), AT(export_request, remove_unused), AT(export_request, load), AT(export_request, load_picture),
	AT(export_request, spell), AT(export_request, same_path), AT(export_request, progress), AT(export_request, context),
	SIZE(export_skipped), AT(export_skipped, reason),
	SIZE(export_report), AT(export_report, updated), AT(export_report, removed_lists), AT(export_report, removed_tracks), AT(export_report, tracks),
	AT(export_report, playlists), AT(export_report, onelibrary), AT(export_report, skipped), AT(export_report, skipped_count), AT(export_report, error),
};

const size_t recordbox_layout_count = sizeof(recordbox_layout) / sizeof(*recordbox_layout);
