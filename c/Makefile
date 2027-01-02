CC ?= cc
CFLAGS ?= -O2 -g
WARN = -Wall -Wextra -Wpedantic -Wconversion -Wshadow
SAN = -fsanitize=address,undefined -fno-sanitize-recover=all
B = build

LIB_SRC = src/buf.c src/text.c src/pdb.c src/library.c src/library_read.c src/library_write.c src/library_tags.c src/library_edit.c src/rows.c src/anlz.c src/analysis.c src/grid.c src/settings.c src/files.c src/drive.c src/json.c src/stored.c src/records.c src/notes.c src/contents.c src/change.c src/unused.c src/edits.c src/import.c src/export.c src/tags.c src/tags_id3.c src/tags_mpeg.c src/tags_vorbis.c src/tags_mp4.c src/tags_iff.c src/unpack.c src/zip.c src/pack.c src/xml.c src/rekordbox_rule.c src/fold.c src/key_name.c src/rule.c src/text_number.c src/playlist_file.c src/itunes.c src/edit_file.c src/order.c src/found.c src/related.c src/sound_file.c src/sound_read.c src/sound_read_flac.c src/sound_read_alac.c src/sound_read_mp3.c src/mp3.c src/sound_read_mp4.c src/sound_read_aac.c src/aac.c src/unmix.c src/sound_read_ogg.c src/vorbis.c src/demo.c src/preview.c src/run.c src/mounts.c src/desktop.c src/collection.c src/fft.c src/key_spectrum.c src/key_model.c src/key.c src/loudness.c src/waveform.c src/beats.c src/beats_follow.c src/picture.c src/stb_image.c src/dates.c src/folders.c src/hash.c src/spell.c
# The library on the computer. Needs sqlite3.h, and SQLite when a program uses it.
DB_SRC = src/backup.c src/database.c src/database_analysis.c src/database_file.c src/database_open.c src/database_sampler.c src/database_statement.c src/database_trash.c src/database_write.c src/rekordbox.c
# Playing sound. Needs ALSA.
SOUND_SRC = src/sound_out.c
# Downloads. Need OpenSSL.
NET_SRC = src/download.c
# The windows of the app. Need SDL 3.
UI_SRC = ui/places.c ui/window.c ui/input.c ui/keys.c ui/draw.c ui/choose.c
# What the app draws with. Needs no SDL.
PAINT_SRC = ui/mesh.c ui/color.c ui/theme.c ui/paint.c ui/controls.c ui/signs.c ui/area.c ui/react.c ui/menu.c ui/list.c ui/tip.c ui/sheet.c ui/dialog.c ui/prefs_side.c ui/prefs_parts.c ui/midi.c ui/managers.c ui/track_info.c ui/automix_settings.c ui/filter.c ui/field.c ui/number.c ui/button.c ui/slider.c ui/bar.c ui/stb_truetype.c ui/font.c ui/logo.c ui/text.c ui/label.c ui/marks.c ui/panel.c ui/footer.c ui/header.c ui/recorder.c ui/menubar.c ui/icons.c ui/tiles.c ui/player_parts.c ui/transport.c ui/title.c ui/deck_title.c ui/perf_title.c ui/perf_deck.c ui/perf_pads.c ui/perf_play.c ui/platter.c ui/overview.c ui/perf_grid.c ui/sampler.c ui/sequencer.c ui/fx_parts.c ui/beat_fx.c ui/color_fx.c ui/merge_fx.c ui/groove.c ui/mix_link.c ui/wave_strip.c ui/wave_marks.c ui/pad_editor.c ui/automix.c ui/table.c ui/similar.c ui/list_title.c ui/columns.c ui/track_row.c ui/browse.c ui/scroll.c ui/wave_view.c ui/edit_panel.c ui/edit_wave.c ui/tree.c ui/deck_row.c ui/deck_side.c ui/decks.c ui/simple.c ui/mixer.c ui/mixer_row.c ui/cues.c ui/info.c ui/strip_parts.c ui/loops.c ui/strip.c ui/strip_grid.c ui/grid_icons.c ui/strip_stems.c ui/main_view.c ui/grid.c ui/focus.c ui/layers.c ui/mouse.c ui/held.c ui/motion.c ui/wake.c ui/layout.c ui/scene.c
APP_SRC = src/file.c src/rewrite.c src/export_list.c
HDR = $(wildcard src/*.h) $(wildcard ui/*.h) $(wildcard third_party/*.h)
LIB_OBJ = $(LIB_SRC:src/%.c=$(B)/%.o)
DB_OBJ = $(DB_SRC:src/%.c=$(B)/%.o)
APP_OBJ = $(APP_SRC:src/%.c=$(B)/%.o)

# A checkout of https://github.com/Holzhaus/rekordcrate, for the tests on real files.
REKORDCRATE ?=
DATA = $(REKORDCRATE)/data
DEMO = $(DATA)/complete_export/demo_tracks/PIONEER/USBANLZ

.PHONY: all database test test-files parity clean

all: $(B)/libcrecordbox.a $(B)/rbtool

$(B)/%.o: src/%.c $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(CFLAGS) -c $< -o $@

$(B)/libcrecordbox.a: $(LIB_OBJ)
	rm -f $@
	$(AR) rcs $@ $^

$(B)/rbtool: $(B)/rbtool.o $(APP_OBJ) $(B)/libcrecordbox.a
	$(CC) $(CFLAGS) $(LDFLAGS) $^ -lm -o $@

$(B)/parity: tests/parity.c $(APP_OBJ) $(B)/libcrecordbox.a $(HDR)
	$(CC) -std=c11 $(WARN) $(CFLAGS) $(LDFLAGS) $(filter-out %.h,$^) -lm -o $@

# The tests stop at the first mistake with memory or numbers. Their sources are compiled once for all of them.
$(B)/san/%.o: %.c $(HDR)
	@mkdir -p $(@D)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g -c $< -o $@

# These calculate a lot.
$(B)/san2/%.o: %.c $(HDR)
	@mkdir -p $(@D)
	$(CC) -std=c11 $(WARN) $(SAN) -O2 -g -c $< -o $@

$(B)/test_format: tests/test_format.c $(LIB_SRC:%.c=$(B)/san/%.o) $(APP_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_drive: tests/test_drive.c src/file.c $(LIB_SRC) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -DDRIVE_FAULTS -O1 -g $(filter-out %.h,$^) -lm -o $@

# For the exports of tests/parity_export.sh.
$(B)/rbtool_san: $(B)/san/src/rbtool.o $(APP_SRC:%.c=$(B)/san/%.o) $(LIB_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_tags: tests/test_tags.c $(LIB_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/libcrecordbox_db.a: $(DB_OBJ)
	rm -f $@
	$(AR) rcs $@ $^

database: $(B)/libcrecordbox_db.a

$(B)/test_backup $(B)/test_database $(B)/test_database_file $(B)/test_database_trash $(B)/test_database_more $(B)/test_database_open $(B)/test_database_write $(B)/test_rekordbox: $(B)/%: tests/%.c $(DB_SRC:%.c=$(B)/san/%.o) $(B)/san/src/buf.o $(B)/san/src/text.o $(B)/san/src/json.o $(B)/san/src/stored.o $(B)/san/src/files.o $(B)/san/src/unpack.o $(B)/san/src/zip.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lsqlite3 -lm -o $@

$(B)/test_key $(B)/test_loudness $(B)/test_waveform $(B)/test_beats $(B)/test_stored $(B)/test_zip $(B)/test_pack $(B)/test_xml $(B)/test_rekordbox_rule $(B)/test_rule $(B)/test_playlist_file $(B)/test_itunes $(B)/test_sounds $(B)/test_picture $(B)/test_dates $(B)/test_folders $(B)/test_hash $(B)/test_spell $(B)/test_files $(B)/test_edit_file $(B)/test_mounts $(B)/test_order $(B)/test_found $(B)/test_related $(B)/test_sound_file $(B)/test_sound_read: $(B)/%: tests/%.c $(LIB_SRC:%.c=$(B)/san2/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O2 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_places: tests/test_places.c $(B)/san/ui/places.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -o $@

$(B)/test_text: tests/test_text.c $(PAINT_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_layers: tests/test_layers.c $(B)/san/ui/layers.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_focus: tests/test_focus.c $(B)/san/ui/focus.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_mouse: tests/test_mouse.c $(B)/san/ui/mouse.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_motion: tests/test_motion.c $(B)/san/ui/motion.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_held: tests/test_held.c $(B)/san/ui/held.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_wake: tests/test_wake.c $(B)/san/ui/wake.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_layout: tests/test_layout.c $(B)/san/ui/layout.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_scene: tests/test_scene.c $(B)/san/ui/scene.o $(B)/san/ui/color.o $(B)/san/ui/mesh.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_grid: tests/test_grid.c $(B)/san/ui/grid.o $(B)/san/ui/paint.o $(B)/san/ui/mesh.o $(B)/san/ui/color.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_main_view: tests/test_main_view.c $(B)/san/ui/main_view.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_react: tests/test_react.c $(B)/san/ui/react.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_download: tests/test_download.c $(NET_SRC:%.c=$(B)/san/%.o) $(B)/san/src/buf.o $(B)/san/src/text.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lssl -lcrypto -lpthread -o $@

$(B)/test_sound_out: tests/test_sound_out.c $(SOUND_SRC:%.c=$(B)/san/%.o) $(B)/san/src/buf.o $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lasound -lpthread -lm -o $@

$(B)/test_menu: tests/test_menu.c $(PAINT_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_button: tests/test_button.c $(PAINT_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_slider: tests/test_slider.c $(PAINT_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_footer $(B)/test_header $(B)/test_recorder $(B)/test_menubar $(B)/test_tiles $(B)/test_strip $(B)/test_strip_grid $(B)/test_strip_stems $(B)/test_transport $(B)/test_title $(B)/test_deck_title $(B)/test_perf_title $(B)/test_perf_deck $(B)/test_perf_pads $(B)/test_perf_play $(B)/test_platter $(B)/test_overview $(B)/test_perf_grid $(B)/test_sampler $(B)/test_fx $(B)/test_groove $(B)/test_mix_link $(B)/test_wave_strip $(B)/test_wave_marks $(B)/test_pad_editor $(B)/test_automix $(B)/test_table $(B)/test_similar $(B)/test_list_title $(B)/test_columns $(B)/test_track_row $(B)/test_browse $(B)/test_wave_view $(B)/test_edit $(B)/test_dialog $(B)/test_prefs $(B)/test_midi $(B)/test_track_info $(B)/test_tree $(B)/test_deck_row $(B)/test_deck_side $(B)/test_decks $(B)/test_simple $(B)/test_mixer $(B)/test_mixer_row $(B)/test_cues $(B)/test_info: $(B)/%: tests/%.c tests/fake_panel.h $(PAINT_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_list: tests/test_list.c $(PAINT_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_field: tests/test_field.c $(PAINT_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_area: tests/test_area.c $(PAINT_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_logo: tests/test_logo.c $(B)/san/ui/logo.o $(B)/san/ui/stb_truetype.o ui/logo.h ui/logo_outline.h
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_tip: tests/test_tip.c $(PAINT_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

$(B)/test_paint: tests/test_paint.c $(PAINT_SRC:%.c=$(B)/san/%.o) $(HDR)
	@mkdir -p $(B)
	$(CC) -std=c11 $(WARN) $(SAN) -O1 -g $(filter-out %.h,$^) -lm -o $@

test: $(B)/test_format $(B)/test_sound_out $(B)/test_download $(B)/test_drive $(B)/test_tags $(B)/test_database $(B)/test_database_write $(B)/test_database_trash $(B)/test_stored $(B)/test_zip $(B)/test_pack $(B)/test_xml $(B)/test_rekordbox_rule $(B)/test_rule $(B)/test_playlist_file $(B)/test_itunes $(B)/test_sounds $(B)/test_picture $(B)/test_dates $(B)/test_folders $(B)/test_hash $(B)/test_spell $(B)/test_files $(B)/test_edit_file $(B)/test_mounts $(B)/test_order $(B)/test_found $(B)/test_related $(B)/test_sound_file $(B)/test_sound_read $(B)/test_backup $(B)/test_database_open $(B)/test_database_file $(B)/test_database_more $(B)/test_rekordbox $(B)/test_key $(B)/test_loudness $(B)/test_waveform $(B)/test_beats $(B)/test_places $(B)/test_paint $(B)/test_text $(B)/test_react $(B)/test_button $(B)/test_slider $(B)/test_footer $(B)/test_header $(B)/test_recorder $(B)/test_menubar $(B)/test_tiles $(B)/test_strip $(B)/test_strip_grid $(B)/test_strip_stems $(B)/test_transport $(B)/test_title $(B)/test_deck_title $(B)/test_perf_title $(B)/test_perf_deck $(B)/test_perf_pads $(B)/test_perf_play $(B)/test_platter $(B)/test_overview $(B)/test_perf_grid $(B)/test_sampler $(B)/test_fx $(B)/test_groove $(B)/test_mix_link $(B)/test_wave_strip $(B)/test_wave_marks $(B)/test_pad_editor $(B)/test_automix $(B)/test_table $(B)/test_similar $(B)/test_list_title $(B)/test_columns $(B)/test_track_row $(B)/test_area $(B)/test_logo $(B)/test_browse $(B)/test_wave_view $(B)/test_edit $(B)/test_dialog $(B)/test_prefs $(B)/test_midi $(B)/test_track_info $(B)/test_tree $(B)/test_deck_row $(B)/test_deck_side $(B)/test_decks $(B)/test_simple $(B)/test_mixer $(B)/test_mixer_row $(B)/test_cues $(B)/test_info $(B)/test_menu $(B)/test_list $(B)/test_tip $(B)/test_field $(B)/test_main_view $(B)/test_grid $(B)/test_focus $(B)/test_layers $(B)/test_mouse $(B)/test_held $(B)/test_motion $(B)/test_wake $(B)/test_layout $(B)/test_scene
	$(B)/test_format
	$(B)/test_drive
	$(B)/test_tags
	$(B)/test_key
	$(B)/test_loudness
	$(B)/test_waveform
	$(B)/test_beats
	$(B)/test_places
	$(B)/test_paint
	$(B)/test_react
	$(B)/test_main_view
	$(B)/test_grid
	$(B)/test_focus
	$(B)/test_layers
	$(B)/test_mouse
	$(B)/test_held
	$(B)/test_motion
	$(B)/test_wake
	$(B)/test_layout
	$(B)/test_scene
	$(B)/test_menu
	$(B)/test_list
	$(B)/test_tip
	$(B)/test_field
	$(B)/test_text ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_button ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_slider
	$(B)/test_footer ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_header ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_recorder ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_menubar ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_tiles
	$(B)/test_strip ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_strip_grid ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_strip_stems ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_transport ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_title ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_deck_title ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_perf_title ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_perf_deck ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_perf_pads ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_perf_play ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_platter ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_overview ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_perf_grid ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_sampler ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_fx ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_groove ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_mix_link ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_wave_strip ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_wave_marks ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_pad_editor ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_automix ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_table ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_area
	$(B)/test_logo
	$(B)/test_browse ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_list_title ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_columns ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_track_row ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_area $(B)/test_browse ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_wave_view ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_edit ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_dialog ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_prefs ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_midi ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_track_info ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_tree ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_deck_row ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_deck_side ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_decks ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_simple ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_mixer ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_mixer_row ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_cues ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_info ../app/assets/fonts/Inter-Regular.ttf
	$(B)/test_database
	$(B)/test_database_open
	$(B)/test_database_file
	$(B)/test_database_more
	$(B)/test_rekordbox
	$(B)/test_database_write
	$(B)/test_database_trash
	$(B)/test_stored
	$(B)/test_zip
	$(B)/test_pack
	$(B)/test_xml
	$(B)/test_rekordbox_rule
	$(B)/test_rule
	$(B)/test_playlist_file
	$(B)/test_itunes
	$(B)/test_sounds
	$(B)/test_sound_out
	$(B)/test_download
	$(B)/test_picture
	$(B)/test_dates
	$(B)/test_folders
	$(B)/test_hash
	$(B)/test_spell
	$(B)/test_files
	$(B)/test_edit_file
	$(B)/test_mounts
	$(B)/test_order
	$(B)/test_found
	$(B)/test_related
	$(B)/test_sound_file
	$(B)/test_sound_read
	$(B)/test_backup

test-files: $(B)/test_format
	@test -d "$(DATA)" || { printf '%s\n' "set REKORDCRATE to a rekordcrate checkout" >&2; exit 1; }
	find "$(DATA)" \( -name '*.pdb' -o -name 'ANLZ0000.*' \) -exec $(B)/test_format {} +
	$(B)/test_format --beats $(DEMO)/P016/0000875E/ANLZ0000.DAT $(DEMO)/P016/0000875E/ANLZ0000.EXT
	$(B)/test_format --beats $(DEMO)/P053/0001D21F/ANLZ0000.DAT $(DEMO)/P053/0001D21F/ANLZ0000.EXT

parity: $(B)/parity $(B)/test_drive $(B)/test_tags $(B)/rbtool_san
	@test -d "$(DATA)" || { printf '%s\n' "set REKORDCRATE to a rekordcrate checkout" >&2; exit 1; }
	cargo build --release --locked --manifest-path tests/rustref/Cargo.toml --target-dir $(B)/rustref
	tests/parity.sh $(B)/parity $(B)/rustref/release/rustref $(B)/test_drive $(B)/test_tags "$(DATA)"
	tests/parity_export.sh $(B)/rbtool_san $(B)/rustref/release/rustref "$(DATA)"

clean:
	rm -rf $(B)
