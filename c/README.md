# C format library

Reads, checks and writes the files a Pioneer CDJ/XDJ player uses on a USB drive. The Rust app reads
and changes drives with it: `app/build.rs` builds the library, `app/src/export/c_export.rs` calls it
for an export, `c_anlz.rs` to read the cues and beats in analysis files, `c_notes.rs` for its own
notes about a drive, and `c_drive.rs` for all else: reading a drive, removing playlists, tracks and
histories, its settings, unused files, cues that were changed on a player, copying tracks to the
computer, and recovering a change that was cut short. `c_tags.rs` reads the tags of music files, and
`app/src/db/c_database.rs` the library on the computer, which `app/src/db/c_write.rs` makes and changes.
`app/src/c_key.rs` finds the Enhanced key of a track with it, `c_loudness.rs` measures how loud it is,
`c_waveform.rs` makes the waveform that the app shows, and `c_beats.rs` finds beats with the method of the app itself.

| File | Contents |
|---|---|
| `src/pdb.[ch]` | page database: `export.pdb`, `exportExt.pdb` |
| `src/library*.[ch]`, `src/rows.[ch]` | tracks, playlists, histories and My Tags, read from the databases and written to them |
| `src/anlz.[ch]` | analysis files: `ANLZ0000.DAT`, `.EXT`, `.2EX` (sections, path, beat grid) |
| `src/analysis.[ch]` | the three analysis files of a track, made from its beats, cues, waveforms and phrases; reading cues |
| `src/grid.[ch]` | the beat grid of a track, read from its analysis files |
| `src/settings.[ch]` | the player settings on a drive: `MYSETTING.DAT` and the other three |
| `src/drive.[ch]` | changing a drive: copying music, writing files and databases, undoing or finishing a change that was cut short |
| `src/contents.[ch]` | what is on a drive, to be shown; the player settings on it |
| `src/change.[ch]` | removing playlists, tracks and histories from a drive, and writing its name, colours, menus and player settings |
| `src/unused.[ch]` | files on a drive that no track uses, and deleting them |
| `src/edits.[ch]` | cues that were changed on a player since the export |
| `src/import.[ch]` | copying tracks and their analysis files from a drive to the computer |
| `src/export.[ch]`, `src/records.[ch]` | a complete export: which tracks are new, changed or gone, playlists, My Tags, pictures, and the app's own notes on a drive |
| `src/notes.[ch]`, `src/json.[ch]` | the app's notes about a drive: its colour, what it is kept in sync with, and which playlists it has |
| `src/tags*.[ch]`, `src/unpack.[ch]` | what a music file says about itself: tags, picture, duration, sample rate and bitrate, of MP3, AAC, FLAC, OGG, MP4, WAV and AIFF; unpacking packed tags |
| `src/database.[ch]` | reading the library on the computer, a database of SQLite: tracks, cues, playlists, tags, histories. In a library of its own, `build/libcrecordbox_db.a` |
| `src/database_write.[ch]` | changing that library, each change completely or not at all. In the same library |
| `src/database_sampler.[ch]` | the samples of the sampler, their lists, and what packs of samples bring. In the same library |
| `src/database_analysis.[ch]` | the keys that two ways of analysis found, the censored parts of a track, and adding to all gains. In the same library |
| `src/database_trash.[ch]` | removing a track with everything that belongs to it, and putting it back. In the same library |
| `src/stored.[ch]` | how the library keeps beat grids and the rules of intelligent playlists (JSON) |
| `src/rekordbox_rule.[ch]` | the rule of an intelligent playlist of rekordbox, made into one of ours |
| `src/rule.[ch]` | which tracks are in an intelligent playlist |
| `src/fold.[ch]` | texts as they are compared and searched: without capitals and accents (the letters are in `src/fold_table.h`) |
| `src/key_name.[ch]` | the key that a name such as "Am" or "8A" stands for |
| `src/playlist_file.[ch]` | files with a playlist: m3u, pls and the table of rekordbox |
| `src/itunes.[ch]` | the library of iTunes, from the XML file that it writes |
| `src/edit_file.[ch]` | the project files of EDIT mode, which rekordbox has too |
| `src/order.[ch]` | searching lists and putting them in order |
| `src/sound_file.[ch]` | writing WAV, AIFF and FLAC files |
| `src/sound_read.[ch]`, `src/sound_read_flac.[ch]`, `src/sound_read_alac.[ch]`, `src/sound_read_mp3.[ch]`, `src/sound_read_aac.[ch]`, `src/sound_read_mp4.[ch]`, `src/sound_read_ogg.[ch]` | reading the sound of WAV, AIFF, FLAC, Apple Lossless, MP3, AAC and Ogg Vorbis files |
| `src/mp3.[ch]`, `src/mp3_tables.h` | the sound of one MP3 frame, after symphonia (MPL 2.0) |
| `src/aac.[ch]`, `src/aac_tables.h` | the sound of one AAC block, after symphonia (MPL 2.0) |
| `src/vorbis.[ch]` | the sound of one Vorbis block, after symphonia (MPL 2.0) |
| `src/unmix.[ch]` | from a spectrum to sound, for AAC and Vorbis, after symphonia (MPL 2.0) |
| `src/sound_out.[ch]` | playing sound, through ALSA; needs its library |
| `src/download.[ch]` | files from the internet, over HTTPS; needs OpenSSL 3 |
| `src/preview.[ch]` | listening to a track from the list of tracks |
| `src/demo.[ch]` | the demo loops |
| `src/picture.[ch]` | pictures: reading JPEG and PNG files with `third_party/stb_image.h`, other sizes, writing |
| `src/dates.[ch]` | dates and times where the computer is |
| `src/folders.[ch]` | the folders of the user, as the desktop has them: Music, Documents, and where programs keep their data |
| `src/hash.[ch]` | the code of a file that tells it apart (SHA-256) |
| `src/spell.[ch]`, `src/spell_table.h` | the two spellings of letters with accents, and whether two paths on a drive are the same file |
| `src/related.[ch]` | how well tracks go together, for Track Suggestion |
| `src/found.[ch]` | finding music, and files that were moved, in folders |
| `src/mounts.[ch]` | the USB drives and cards that are mounted, and taking them out |
| `src/desktop.[ch]` | what the app asks of the desktop: opening files, its settings, its fonts |
| `src/run.[ch]` | running other programs |
| `src/text_number.[ch]` | numbers that people or other programs wrote |
| `src/backup.[ch]` | backups of that library in one zip file, and putting one back. In the same library |
| `src/zip.[ch]`, `src/files.[ch]` | making and reading zip files of any size; writing to files, making folders and giving files their name or the first free one, which several parts do |
| `src/xml.[ch]` | reading XML element by element, and writing texts for it |
| `src/collection.[ch]` | the XML file with a whole collection that DJ programs exchange (rekordbox.xml): reading and writing it |
| `src/pack.[ch]` | packs of samples for the sampler: reading their list, and unpacking the samples |
| `src/rekordbox.[ch]` | the library of rekordbox on the same computer: copying it safely while rekordbox runs, and reading its tracks, cues, My Tags, playlists and histories from the copy. In the same library |
| `src/database_statement.[ch]` | what the files of the database share: running a statement, binding values, reading columns |
| `src/database_open.[ch]` | making a new library, and upgrading an older one after a copy was made. In the same library |
| `src/database_file.[ch]` | the file of the library: opening, closing, transactions, copies for backups and putting one back, parts of a stored waveform, and opening a copy of the library of rekordbox. In the same library |
| `src/key.[ch]`, `src/key_spectrum.[ch]`, `src/key_model.[ch]`, `src/fft.[ch]` | the Enhanced key of a track, from its samples: the spectrum, reading the network of [MusicalKeyCNN](https://github.com/a1ex90/MusicalKeyCNN) from a file of PyTorch, and running it |
| `src/loudness.[ch]` | how loud music is as a whole (EBU R128), and its peak |
| `src/waveform.[ch]` | the waveform that the app shows, in three bands |
| `src/beats*.[ch]` | tempo and beats with the method of the app itself, also of music whose tempo changes |
| `src/buf.[ch]`, `src/text.[ch]`, `src/bytes.h` | byte buffer, UTF-8/UTF-16 text, byte order |
| `ui/window.[ch]`, `ui/input.c`, `ui/keys.c`, `ui/draw.c` | the windows of the app with SDL 3: opening them, mouse and keyboard, drawing. See [docs/ui-toolkit.md](../docs/ui-toolkit.md). `make` does not build it, `cargo build` in `app` does |
| `ui/choose.[ch]` | choosing files and folders in the window of the desktop, while the app goes on. Built with the windows |
| `ui/places.[ch]` | where the windows were, for the next start |
| `ui/mesh.[ch]`, `ui/color.[ch]`, `ui/paint.[ch]` | shapes as triangles with soft edges: rectangles with round corners, circles, polygons, lines, gradients. No SDL needed |
| `ui/theme.[ch]`, `ui/theme_list.h` | the colours, dark and light, and the sizes that several parts of the app use, see [docs/theme.md](../docs/theme.md) |
| `ui/controls.[ch]` | how the switches, radio buttons, check boxes, sliders, buttons and arrows of Preferences and the dialogs look, without their texts |
| `ui/motion.[ch]` | values that go to their targets instead of jumping: light under the mouse, scrolling, panels |
| `ui/react.[ch]` | what controls do with the mouse and the keyboard: which one is meant, what is a click and what is dragging |
| `ui/menu.[ch]` | menus: which one is open and where, the menus beside their items, and how the items look |
| `ui/list.[ch]` | lists to choose from: which one is open, above or below its field, and when it closes |
| `ui/tip.[ch]` | tips: when one shows while the mouse rests on something, and where |
| `ui/field.[ch]` | fields to type in: text, cursor, selection, undo, input methods, and the part that shows |
| `ui/number.[ch]` | numbers in such fields: their text, reading them, steps and dragging |
| `ui/button.[ch]` | buttons with a text, boxes to tick and radio buttons |
| `ui/slider.[ch]` | sliders: the value for each place, the arrow keys, and how they look |
| `ui/bar.[ch]` | how far something is, and what turns while one waits |
| `ui/panel.[ch]` | what a part of the window that is wholly in C is drawn with: shapes, texts, pictures and controls |
| `ui/footer.[ch]` | the row at the foot of the window |
| `ui/header.[ch]` | the row at the top of the window |
| `ui/recorder.[ch]` | the strip with which one records |
| `ui/menubar.[ch]` | the titles of the menus |
| `ui/icons.[ch]` | the icons of the tiles beside the browser |
| `ui/tiles.[ch]` | those tiles: the sources, and the windows beside the list |
| `ui/strip.[ch]` | the strip below the waveform of the player: hot cues, memory cues and loops |
| `ui/strip_grid.[ch]` | the same strip with the tab GRID: beats and phrases |
| `ui/strip_stems.[ch]` | the same strip with STEMS: which parts of the track sound |
| `ui/strip_parts.[ch]` | what these have in common: places, Q and the menu |
| `ui/transport.[ch]` | the buttons at the left of that player: tracks, jumps, CUE and PLAY |
| `ui/title.[ch]` | the top of that player: artwork, title, times, key and tempo; and the zoom buttons |
| `ui/cues.[ch]` | the panel at the right of the players in EXPORT: MEMORY, HOT CUE and the tabs |
| `ui/info.[ch]` | INFO in that panel, and in the simple player: the rating, the colour, the comment and the tags |
| `ui/deck_title.[ch]` | the top of each of two decks in EXPORT: the artwork, the texts, BEAT SYNC, MASTER, KEY SYNC and the shift of the key |
| `ui/deck_row.[ch]` | the row of buttons of each of two decks in EXPORT: the grid, MEMORY, loops, the tempo, bends, MT, RST and Q |
| `ui/deck_side.[ch]` | CUE and PLAY of each of two decks, and in the Dual Player the jumps, A-GAIN and the switches of the bands |
| `ui/decks.[ch]` | what two decks share: the crossfader, zoom, the link of the waveforms, and jumps for both |
| `ui/simple.[ch]` | the simple player: PLAY, the artwork, the texts and the times |
| `ui/mixer.[ch]` | the mixer of PERFORMANCE: the knobs, CUE, the faders, the meters and STEM |
| `ui/mixer_row.[ch]` | the row below the mixer: MIX and LEVEL of the headphones, the crossfader and its sides |
| `ui/perf_title.[ch]` | the top of a deck in PERFORMANCE: the title, the times, the key, BEAT SYNC and MASTER |
| `ui/perf_deck.[ch]` | small parts of a deck in PERFORMANCE: the row of its stems, the pads for STEMS, the tabs PAD and GRID |
| `ui/perf_pads.[ch]` | the pads of a deck in PERFORMANCE: HOT CUE, BEAT JUMP, BEAT LOOP, KEY SHIFT, KEYBOARD, SLICER, ACT. CENSOR, USER and MEMORY CUE, the button for the list of modes, scrolling |
| `ui/perf_play.[ch]` | the same for PAD FX, SAMPLER and SEQ. CALL |
| `ui/platter.[ch]` | beside the pads: the box for loops, and the platter with CUE, PLAY and the tempo |
| `ui/overview.[ch]` | the whole track in small, with its loops, cues, phrases and vocals; it moves the deck |
| `ui/perf_grid.[ch]` | the tab GRID of a deck in PERFORMANCE: beats and phrases |
| `ui/sampler.[ch]` | the sampler of PERFORMANCE: its slots, its controls and the panel for a sample |
| `ui/sequencer.[ch]` | the sequencer of the sampler |
| `ui/beat_fx.[ch]` | FX1 and FX2 of PERFORMANCE, with RELEASE FX and the tempo |
| `ui/color_fx.[ch]` | the CFX row: a knob for each channel |
| `ui/merge_fx.[ch]` | MERGE FX |
| `ui/fx_parts.[ch]` | what these three have in common |
| `ui/groove.[ch]` | GROOVE CIRCUIT of PERFORMANCE, and DRUM CAPTURE |
| `ui/mix_link.[ch]` | MIX POINT LINK of PERFORMANCE, without the waveforms in it |
| `ui/wave_strip.[ch]` | What is over the waveforms of PERFORMANCE: the strip with zoom, and the numbers and beats of the decks |
| `ui/wave_marks.[ch]` | What is over the waveform of a deck there: the slicer, ACT. CENSOR, the ranges of Automix, and what can be dragged |
| `ui/pad_editor.[ch]` | The PAD EDITOR: the modes of the mode buttons, and what the pads do |
| `ui/automix.[ch]` | The top of the Automix playlist: its buttons and the names of its columns |
| `ui/table.[ch]` | The lists of the browser that have the same look: title, names of the columns, and rows |
| `ui/similar.[ch]` | Related Tracks and Track Suggestion beside the list of tracks: the top and the rows |
| `ui/list_title.[ch]` | The row above the list of tracks: title, Traffic Light, the ways to show the list, and the place of the search |
| `ui/columns.[ch]` | The names of the columns over the list of tracks: sorting, moving, and their widths |
| `ui/track_row.[ch]` | A row of the list of tracks and of the duplicates: texts, status, artwork, stars, colour |
| `ui/browse.[ch]` | The column browser: genres, artists and albums |
| `ui/scroll.[ch]` | The scroll bar of the list of tracks |
| `ui/area.[ch]` | How lists and pages are scrolled: the wheel, dragging, going to a row, and their bar |
| `ui/wave_view.[ch]` | What belongs to an enlarged waveform: beats, loops, cues, phrases, vocals |
| `ui/edit_panel.[ch]` | EDIT mode without its waveforms: the bar of the project, the track, the pads, the palette |
| `ui/edit_wave.[ch]` | What belongs to the two waveforms of EDIT mode, and its zoom |
| `ui/dialog.[ch]`, `ui/sheet.[ch]` | The window of a dialog: its title, its cross, its edges to pull; and the sheet with a shadow that dialogs, lists and tips are on |
| `ui/automix_settings.[ch]` | The settings of Automix |
| `ui/prefs_side.[ch]` | Preferences around its page: the pages with their signs, the place to search, and the tabs |
| `ui/prefs_parts.[ch]` | What only some pages of Preferences have: the two lists of categories or ways to sort, the commands with their keys, a knob, what counts as silence for a recording, and small pictures |
| `ui/midi.[ch]` | The window MIDI setting: its buttons and tabs, the table with the names of its columns, and its lists |
| `ui/managers.[ch]` | The Duplicated File Manager with the window to merge, and the Missing File Manager |
| `ui/track_info.[ch]` | The Information window with its page Summary, and the Playlist Palette |
| `ui/filter.[ch]` | The stars and the colours of the filter over the list of tracks |
| `ui/tree.[ch]` | The rows of the trees of the browser: playlists, devices, histories, folders, samples |
| `ui/loops.[ch]` | the buttons for a loop, for that row and for the strip of a single player |
| `ui/player_parts.[ch]` | what the panels of the players have in common: colours and buttons |
| `ui/grid_icons.[ch]` | the signs of the buttons that change the beats |
| `ui/marks.[ch]` | small signs: arrows, crosses, the gear, layouts, and the round knob |
| `ui/signs.[ch]` | the signs of the browser: folding a list, the search list, plus and plus small, again, cross, eject, tags, a colour, played |
| `ui/font.[ch]` | font files: sizes, and pictures of letters. `third_party/stb_truetype.h` reads the files |
| `ui/text.[ch]` | lines of text as triangles, at the left, in the middle or at the right, where to cut one that is too long, and the picture with all letters used so far |
| `ui/label.[ch]` | the texts of Preferences, laid out as in rekordbox |
| `src/rbtool.c` | command-line tool |
| `src/export_list.[ch]` | the list of `rbtool export` |

## Building

C11 and libc only (programs need `-lm`), but for `src/database*.c`: these need `sqlite3.h`, and SQLite when a program uses it. The app
has its own copy of SQLite; `make database` and `make test` need the one of the system (`libsqlite3-dev`).

```bash
make
```

This gives `build/libcrecordbox.a` and `build/rbtool`:

```
rbtool check FILE...          check databases and analysis files
rbtool info FILE              tables of a database, or sections of an analysis file
rbtool tracks FILE            tracks of export.pdb: id, artist, title, path
rbtool playlists FILE         folders and playlists of export.pdb, with their number of tracks
rbtool beats FILE             beats of an ANLZ0000.DAT: ms, beat in bar, BPM
rbtool cues FILE              cues of an ANLZ0000.EXT or .DAT: hot cue, start ms, end ms, name
rbtool rewrite FILE NEWFILE   read a file and write it again; never overwrites
rbtool export DRIVE LIST      put the tracks and playlists of a list on a drive
rbtool recover DRIVE          undo or finish a change of a drive that was cut short
```

A rewritten database holds the same rows, but not the deleted ones, and its pages are laid out
again. A rewritten analysis file is identical to the original.

## An export by hand

`rbtool export` puts tracks on a drive that a text file lists. The parts of a line have tabs
between them; lines that begin with `#` are comments.

| Line | Meaning |
|---|---|
| `track ID FILE` | a track, with a number of its own; the lines below it belong to it |
| `analysis BASE` | its analysis files, without the extension: `BASE.DAT`, `BASE.EXT` and `BASE.2EX`. Needed: the C code cannot measure waveforms |
| `title`, `artist`, `album`, `album-artist`, `genre`, `label`, `remixer`, `original-artist`, `composer`, `key`, `mix-name`, `comment`, `message`, `lyricist`, `date-added`, `release-date` | texts, as `title TEXT` |
| `duration` (s), `bpm100` (BPM × 100), `samples`, `sample-rate`, `sample-depth`, `bitrate`, `year`, `track-no`, `disc-no`, `rating` (0-5), `color` (0-8), `autoload` (0 or 1) | whole numbers |
| `cue SLOT START END COLOR TEXT` | `SLOT` is `A` to `H` or `memory`; times in ms, `END` 0 without a loop. Cues in the analysis files are not used |
| `tag CATEGORY NAME` | a My Tag |
| `picture KEY SMALL LARGE` | JPEG files of 80 and 240 pixels; the same key for the same picture |
| `embedding FILE` | a `.3EX` file of rekordbox 7 |
| `folder ID PARENT NAME` | a folder; `PARENT` is the id of an earlier folder, or 0 |
| `playlist ID PARENT NAME TRACK...` | a playlist, with the numbers of its tracks |
| `category NAME TAG...` | the My Tags of the drive |
| `remove-list ID` | a playlist or folder to remove, by its id on the drive |
| `device-name TEXT` | the name of the drive |
| `fat32`, `copy-changed`, `keep-cues`, `remove-unused` | alone on a line: keep to the limits of FAT32; copy files again that changed; keep the cues that tracks have on the drive; also remove the tracks of removed playlists |

What is on the drive already stays. A track or playlist that was exported before is updated.

## Changing a drive

```c
struct drive d;
bool ok = drive_begin(&d, "/media/usb") && drive_read(&d, &lib);
/* drive_copy(), drive_write(), drive_delete(), and changes to lib */
ok = ok && drive_commit(&d, &lib, TEXT("2024-12-31"));
drive_end(&d);          /* without a commit, puts everything back */
```

Every step is written to a journal on the drive first (`/.Recordbox/journal`). If the program
stops or the drive is pulled out, the next `drive_begin()` or `drive_recover()` undoes the change,
or finishes it when the new databases were already complete.

`change_run()` does all of this for removing something, and `export_run()` for an export.

## Tests

`make test` needs no files. It makes music files of every kind, and reads them and damaged copies of
them. It also stops a change of a drive at every step, and the recovery as well, and checks that the
drive is as before or complete. The other two need a checkout of
[rekordcrate](https://github.com/Holzhaus/rekordcrate), which has real rekordbox exports:

```bash
make test-files REKORDCRATE=/path/to/rekordcrate
```

```bash
make parity REKORDCRATE=/path/to/rekordcrate
```

- `test-files` rebuilds every file and feeds damaged copies to the readers, with the address and
  undefined-behaviour sanitizers on.
- `parity` runs the app's Rust code from before it used the C library (`old_library.rs`, `old_anlz.rs` and
  others in `tests/rustref/src`) and the C code on
  the same files and compares rows, strings and complete databases byte for byte: rewritten, and
  built from the library that was read, also with every track as a new one, with texts at the
  limits, and after 120 exports. The same goes
  for My Tags, the analysis files, the settings and the names of files. It also lets each program
  recover a drive the other one left at every step of a change. Beats and cues are also read from
  thousands of damaged copies of the analysis files, the notes from damaged ones, and the tags of music files
  from both. Last, it does the same series of
  exports with `rbtool`, with the app, and with the export the app had in Rust before
  (`old_export.rs`), and compares the complete drives after each. It also takes the same playlists,
  tracks and histories off a drive with the app and with its earlier code, and looks for unused
  files and changed cues with both. It needs cargo.

The tags of music files were read by the Rust crate [lofty](https://github.com/Serial-ATA/lofty-rs)
before. `parity` compares the C code with it on files the test makes, on those of `ffmpeg` if that is
installed, and on damaged copies. For files as they are, all has to be the same. Of the damaged
copies, up to 1 in 500 may differ: where a length is wrong, each guesses in its own way what belongs
to what. The C code reads more in some files: one bad field costs only that field, where lofty gives
up on the whole file. It also reads the BPM of MP3 (`TBPM`) and iTunes (`tmpo`) files, which the app did
not use before.

The app's own tests (`cargo test` in `app/`) also stop its export at every step, and check that the
structs in `c_api.rs` are those of the header files (`tests/layout.c`).
`app/src/db/old_open.rs`, `old_reads.rs` and `old_writes.rs` have the Rust code that made, read and changed the library before, and compare it with the C code.
`app/src/key_nn_old*.rs` do the same for the Enhanced key: the samples are equal, the spectrum differs by about a
millionth, and the keys are the same. `app/src/old_loudness.rs` has the two earlier measurements of loudness, which gave
the same as the C code. Which parts of a track are measured is still up to the app. `old_waveform.rs` has the earlier
waveform and `old_beats*.rs` the earlier search for beats, which give the same as the C code.

## Not done yet

- Measuring the waveforms of a player, and finding phrases, vocals, the standard key and the beats that rekordbox would find: they have to be given. The C code
  does not scramble vocal levels, and does not estimate waveforms for tracks analysed by old
  versions of the app; it reports an error when a waveform is missing.
- Making pictures smaller, which needs an image library: an export takes them in the two sizes a
  drive has
- The spelling of names on HFS+: the app does that for the library (`spell` in `export.h`); `rbtool`
  cannot use such drives

## Licence

GNU General Public License, version 3: see [LICENSE](../LICENSE). Most of this code is a port of
Adam Sardo's Rust code, whose MIT notice is in [LICENSE-MIT](../LICENSE-MIT).
