// Sizes of the structs that the app shares with the library, and the places of their fields. The
// test in app/src/export/c_api.rs compares them with its own.

#include <stddef.h>

#include "backup.h"
#include "beats.h"
#include "change.h"
#include "collection.h"
#include "contents.h"
#include "database.h"
#include "edits.h"
#include "export.h"
#include "grid.h"
#include "hash.h"
#include "import.h"
#include "key.h"
#include "notes.h"
#include "pack.h"
#include "demo.h"
#include "edit_file.h"
#include "found.h"
#include "itunes.h"
#include "mounts.h"
#include "order.h"
#include "picture.h"
#include "playlist_file.h"
#include "preview.h"
#include "rekordbox_rule.h"
#include "related.h"
#include "sound_file.h"
#include "rule.h"
#include "midi_ports.h"
#include "sound_out.h"
#include "stored.h"
#include "tags.h"
#include "unused.h"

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
	SIZE(lib_node), AT(lib_node, parent), AT(lib_node, seq), AT(lib_node, folder), AT(lib_node, name), AT(lib_node, entries), AT(lib_node, entry_count),
	SIZE(lib_history), AT(lib_history, name), AT(lib_history, entries), AT(lib_history, entry_count),
	SIZE(lib_tag), AT(lib_tag, parent), AT(lib_tag, pos), AT(lib_tag, category), AT(lib_tag, name),
	SIZE(library), AT(library, track_count), AT(library, nodes), AT(library, node_count), AT(library, histories), AT(library, history_count), AT(library, tags), AT(library, tag_count),
	AT(library, device_name), AT(library, has_color_names), AT(library, color_names), AT(library, has_browse), AT(library, browse), AT(library, pages),
	AT(library, tag_pages), AT(library, blocks), AT(library, failed),
	SIZE(drive_contents), AT(drive_contents, sources), AT(drive_contents, error),
	SIZE(change_request), AT(change_request, nodes), AT(change_request, node_count), AT(change_request, remove_unused), AT(change_request, tracks), AT(change_request, track_count),
	AT(change_request, histories), AT(change_request, history_count), AT(change_request, settings), AT(change_request, browse), AT(change_request, device_name),
	AT(change_request, color_names),
	SIZE(change_report), AT(change_report, removed_tracks), AT(change_report, problem), AT(change_report, error),
	SIZE(unused_file), AT(unused_file, size),
	SIZE(unused_files), AT(unused_files, count), AT(unused_files, lib), AT(unused_files, error),
	SIZE(analysis_cues), AT(analysis_cues, count), AT(analysis_cues, comments),
	SIZE(cue_edit), AT(cue_edit, source), AT(cue_edit, title), AT(cue_edit, artist), AT(cue_edit, cues), AT(cue_edit, exported), AT(cue_edit, now),
	SIZE(cue_edits), AT(cue_edits, count), AT(cue_edits, contents),
	SIZE(record), AT(record, value),
	SIZE(import_report), AT(import_report, reused), AT(import_report, missing), AT(import_report, error),
	SIZE(sync_note), AT(sync_note, playlists), AT(sync_note, playlist_count), AT(sync_note, cues), AT(sync_note, automatic), AT(sync_note, library),
	SIZE(db_track), AT(db_track, texts), AT(db_track, file_size), AT(db_track, raw_samples), AT(db_track, duration), AT(db_track, sample_rate), AT(db_track, bitrate),
	AT(db_track, bit_depth), AT(db_track, year), AT(db_track, track_no), AT(db_track, disc_no), AT(db_track, play_count), AT(db_track, rating), AT(db_track, color),
	AT(db_track, autoload), AT(db_track, analyzed), AT(db_track, grid_locked), AT(db_track, key_manual), AT(db_track, key), AT(db_track, bpm), AT(db_track, gain),
	SIZE(db_cue), AT(db_cue, track), AT(db_cue, hot), AT(db_cue, slot), AT(db_cue, start), AT(db_cue, end), AT(db_cue, comment), AT(db_cue, color), AT(db_cue, active_loop),
	SIZE(db_playlist), AT(db_playlist, parent), AT(db_playlist, seq), AT(db_playlist, kind), AT(db_playlist, name), AT(db_playlist, smart),
	SIZE(db_tag), AT(db_tag, parent), AT(db_tag, seq), AT(db_tag, name),
	SIZE(db_history), AT(db_history, count), AT(db_history, name), AT(db_history, date),
	SIZE(db_removed), AT(db_removed, time), AT(db_removed, title), AT(db_removed, artist), AT(db_removed, path),
	SIZE(backup_request), AT(backup_request, library), AT(backup_request, pictures), AT(backup_request, music), AT(backup_request, progress), AT(backup_request, context),
	SIZE(backup_contents), AT(backup_contents, pictures), AT(backup_contents, music), AT(backup_contents, missing), AT(backup_contents, created), AT(backup_contents, list),
	SIZE(backup_unpacked), AT(backup_unpacked, music), AT(backup_unpacked, failed),
	SIZE(pack_track), AT(pack_track, mode), AT(pack_track, bpm), AT(pack_track, has_bpm), AT(pack_track, location), AT(pack_track, grid),
	SIZE(pack_list), AT(pack_list, attr), AT(pack_list, seq), AT(pack_list, parent),
	SIZE(pack_member), AT(pack_member, track),
	SIZE(pack), AT(pack, track_count), AT(pack, lists), AT(pack, list_count), AT(pack, members), AT(pack, member_count), AT(pack, folder), AT(pack, texts), AT(pack, grids), AT(pack, memory),
	SIZE(xml_attribute), AT(xml_attribute, value),
	SIZE(xml), AT(xml, written), AT(xml, depth), AT(xml, attributes), AT(xml, attribute_count), AT(xml, wrong), AT(xml, error), AT(xml, memory), AT(xml, list), AT(xml, names), AT(xml, at), AT(xml, rest), AT(xml, rest_end),
	SIZE(collection_item), AT(collection_item, parent), AT(collection_item, text), AT(collection_item, first), AT(collection_item, count),
	SIZE(collection), AT(collection, item_count), AT(collection, attributes), AT(collection, attribute_count), AT(collection, wrong), AT(collection, entries), AT(collection, xml), AT(collection, memory),
	SIZE(collection_mark), AT(collection_mark, start), AT(collection_mark, end), AT(collection_mark, number), AT(collection_mark, loop), AT(collection_mark, colored), AT(collection_mark, color),
	SIZE(stored_beat), AT(stored_beat, bpm), AT(stored_beat, beat),
	SIZE(stored_grid), AT(stored_grid, part_count), AT(stored_grid, beats), AT(stored_grid, beat_count), AT(stored_grid, beats_for), AT(stored_grid, bar_start), AT(stored_grid, memory),
	SIZE(stored_condition), AT(stored_condition, value2), AT(stored_condition, field), AT(stored_condition, test), AT(stored_condition, months),
	SIZE(stored_rule), AT(stored_rule, count), AT(stored_rule, all), AT(stored_rule, auto_update), AT(stored_rule, memory), AT(stored_rule, texts),
	SIZE(search), AT(search, memory),
	SIZE(order_row), AT(order_row, number), AT(order_row, second), AT(order_row, place),
	SIZE(order_value), AT(order_value, count),
	SIZE(sound), AT(sound, count), AT(sound, channels), AT(sound, bits), AT(sound, rate),
	SIZE(related_track), AT(related_track, artist), AT(related_track, remixer), AT(related_track, original_artist), AT(related_track, label), AT(related_track, album), AT(related_track, genre), AT(related_track, release_date), AT(related_track, bpm), AT(related_track, key), AT(related_track, year), AT(related_track, tags), AT(related_track, tag_count), AT(related_track, sound), AT(related_track, has_sound), AT(related_track, matched),
	SIZE(related_names), AT(related_names, list),
	SIZE(related), AT(related, other), AT(related, texts), AT(related, memory), AT(related, scratch), AT(related, bpm), AT(related, key), AT(related, year), AT(related, tags), AT(related, tag_count), AT(related, sound), AT(related, has_sound),
	SIZE(related_scores), AT(related_scores, era), AT(related_scores, mood), AT(related_scores, association),
	SIZE(found_file), AT(found_file, name),
	SIZE(found), AT(found, count), AT(found, memory), AT(found, paths), AT(found, names),
	SIZE(mount), AT(mount, point), AT(mount, fs), AT(mount, source), AT(mount, read_only),
	SIZE(usb_drive), AT(usb_drive, name), AT(usb_drive, fs),
	SIZE(mounts), AT(mounts, count), AT(mounts, memory), AT(mounts, text),
	SIZE(usb_drives), AT(usb_drives, drives), AT(usb_drives, folders),
	SIZE(itunes_track), AT(itunes_track, title), AT(itunes_track, artist), AT(itunes_track, album), AT(itunes_track, genre), AT(itunes_track, composer), AT(itunes_track, grouping), AT(itunes_track, comments), AT(itunes_track, bpm), AT(itunes_track, ms), AT(itunes_track, year), AT(itunes_track, rating),
	SIZE(itunes_list), AT(itunes_list, folder), AT(itunes_list, parent), AT(itunes_list, tracks), AT(itunes_list, count),
	SIZE(itunes), AT(itunes, track_count), AT(itunes, lists), AT(itunes, list_count), AT(itunes, xml), AT(itunes, memory),
	SIZE(demo_loop), AT(demo_loop, tempo), AT(demo_loop, root), AT(demo_loop, minor), AT(demo_loop, breaks), AT(demo_loop, bars),
	SIZE(preview), AT(preview, frames), AT(preview, rate), AT(preview, at), AT(preview, gain), AT(preview, playing),
	SIZE(sound_out_offer), AT(sound_out_offer, rate), AT(sound_out_offer, rates), AT(sound_out_offer, rate_count), AT(sound_out_offer, channels), AT(sound_out_offer, buffer_least), AT(sound_out_offer, buffer_most),
	SIZE(sound_out_form), AT(sound_out_form, rate), AT(sound_out_form, channels), AT(sound_out_form, buffer), AT(sound_out_form, bits),
	SIZE(midi_place), AT(midi_place, client), AT(midi_place, port),
	SIZE(midi_port), AT(midi_port, place), AT(midi_port, name), AT(midi_port, old_name),
	SIZE(midi_list), AT(midi_list, list), AT(midi_list, count), AT(midi_list, texts),
	SIZE(picture), AT(picture, width), AT(picture, height), AT(picture, pixels),
	SIZE(hash), AT(hash, state), AT(hash, len), AT(hash, rest),
	SIZE(edit_part), AT(edit_part, count),
	SIZE(edit_section), AT(edit_section, end), AT(edit_section, value), AT(edit_section, value_end),
	SIZE(edit_cue), AT(edit_cue, start), AT(edit_cue, end), AT(edit_cue, library_id), AT(edit_cue, status), AT(edit_cue, color), AT(edit_cue, color_table), AT(edit_cue, loop_numerator), AT(edit_cue, loop_denominator), AT(edit_cue, comment),
	SIZE(edit_censor), AT(edit_censor, end), AT(edit_censor, id), AT(edit_censor, effect), AT(edit_censor, on), AT(edit_censor, parameters),
	SIZE(edit_score), AT(edit_score, beats), AT(edit_score, position), AT(edit_score, volume), AT(edit_score, tempo), AT(edit_score, hot_cues), AT(edit_score, memory_cues), AT(edit_score, censors),
	SIZE(edit_palette), AT(edit_palette, name), AT(edit_palette, score),
	SIZE(edit_beat), AT(edit_beat, ms),
	SIZE(edit_file), AT(edit_file, quantize), AT(edit_file, track), AT(edit_file, uuid), AT(edit_file, title), AT(edit_file, artist), AT(edit_file, album), AT(edit_file, path), AT(edit_file, length_ms), AT(edit_file, tempo), AT(edit_file, bar_offset), AT(edit_file, first_bar), AT(edit_file, beats), AT(edit_file, beat_count), AT(edit_file, score), AT(edit_file, palettes), AT(edit_file, palette_count), AT(edit_file, sections), AT(edit_file, cues), AT(edit_file, censors), AT(edit_file, parameters),
	SIZE(edit_reading), AT(edit_reading, xml), AT(edit_reading, memory),
	SIZE(playlist_entry), AT(playlist_entry, title), AT(playlist_entry, artist), AT(playlist_entry, album), AT(playlist_entry, genre), AT(playlist_entry, key), AT(playlist_entry, date_added), AT(playlist_entry, bpm), AT(playlist_entry, duration), AT(playlist_entry, rating),
	SIZE(playlist), AT(playlist, count), AT(playlist, memory), AT(playlist, text), AT(playlist, paths),
	SIZE(rule_track), AT(rule_track, path), AT(rule_track, artist), AT(rule_track, album), AT(rule_track, album_artist), AT(rule_track, genre), AT(rule_track, label), AT(rule_track, remixer), AT(rule_track, original_artist), AT(rule_track, composer), AT(rule_track, comments), AT(rule_track, mix_name), AT(rule_track, grouping), AT(rule_track, file_type), AT(rule_track, date_added), AT(rule_track, release_date), AT(rule_track, bpm), AT(rule_track, duration), AT(rule_track, year), AT(rule_track, key), AT(rule_track, bitrate), AT(rule_track, sample_rate), AT(rule_track, play_count), AT(rule_track, rating), AT(rule_track, color), AT(rule_track, tags), AT(rule_track, tag_count),
	SIZE(rule), AT(rule, conditions), AT(rule, texts), AT(rule, scratch),
	SIZE(rb_rule_tag), AT(rb_rule_tag, category), AT(rb_rule_tag, name),
	SIZE(rb_rule_key), AT(rb_rule_key, name),
	SIZE(rb_rule_names), AT(rb_rule_names, tag_count), AT(rb_rule_names, keys), AT(rb_rule_names, key_count),
	SIZE(node_link), AT(node_link, node),
	SIZE(tags), AT(tags, found), AT(tags, year), AT(tags, track), AT(tags, disc), AT(tags, picture), AT(tags, has_picture), AT(tags, png), AT(tags, duration_ms),
	AT(tags, sample_rate), AT(tags, bitrate), AT(tags, bit_depth),
	SIZE(beats_anchor), AT(beats_anchor, bpm), AT(beats_anchor, beat), SIZE(beats), AT(beats, anchors), AT(beats, count),
	SIZE(key_answer), AT(key_answer, sure), AT(key_answer, checked), AT(key_answer, checked_key), AT(key_answer, checked_sure),
	SIZE(grid), AT(grid, count), AT(grid, bar_start),
	SIZE(anlz_section), AT(anlz_section, data), AT(anlz_section, len), AT(anlz_section, header_len),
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
	AT(export_request, apart), AT(export_request, progress), AT(export_request, context),
	SIZE(export_skipped), AT(export_skipped, reason),
	SIZE(export_report), AT(export_report, updated), AT(export_report, removed_lists), AT(export_report, removed_tracks), AT(export_report, tracks),
	AT(export_report, playlists), AT(export_report, onelibrary), AT(export_report, skipped), AT(export_report, skipped_count), AT(export_report, error),
};

const size_t recordbox_layout_count = sizeof(recordbox_layout) / sizeof(*recordbox_layout);
