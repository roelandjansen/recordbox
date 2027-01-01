# A toolkit for the user interface in C

Date: 20261228

**Chosen: SDL 3, with our own controls on top.** Its windows are the standard ones since December 2026. Every panel has been moved,
and the program itself has nothing of egui any more; only its tests compare with it.

## What the app needs

Measured in `app/src` by text search, so the counts are approximate and include some tests:

| Use | Places |
|---|---|
| Shapes drawn by hand (rectangles, lines, circles) | about 970 |
| Text drawn at an exact place | about 490 |
| Meshes and free shapes (waveforms, icons) | about 250 |
| Areas that handle the mouse themselves | about 430 |
| Standard buttons and labels | about 340 |
| Menus and context menus | about 90 |
| Windows and dialogs | about 65 |
| Sliders, number fields, drop-down lists, check boxes | about 55 |
| Scrolling areas | about 50 |
| File dialogs | about 45 |
| Text fields | about 40 |

- The interface is about 39,000 lines of Rust: the `ui_*` files, icons, theme, movement and menus.
- It looks like rekordbox because nearly everything is drawn by hand, at measured places. The app already has its own set of
  controls (`ui_kit.rs`, `ui_feel.rs`, `motion.rs`), and uses few of egui's.
- It redraws the whole window for each picture (immediate mode). All code is written that way.

So the toolkit must draw well and fast, and leave the look to us. Ready-made controls matter less: text fields, menus and
scrolling are the ones we would miss.

## The candidates

| | SDL 3 + SDL_ttf | GTK 4 | Nuklear | Dear ImGui | raylib | LVGL |
|---|---|---|---|---|---|---|
| Language | C | C | C | C++, with C bindings | C | C |
| Licence, all fit GPLv3 | zlib | LGPL 2.1+ | MIT or public domain | MIT | zlib | MIT |
| Version looked at | 3.4.22 / 3.2.2 | 4.14 | 4.13.4 | 1.93.1 | 6.2 | 9.6.1 |
| Redraws like our code | yes | no | yes | yes | yes | no |
| Drawing by hand | direct | through its own scene | limited | good | direct | made for small screens |
| Text fields, menus, scrolling | make them | included | included, plain | included | very few | included |
| Window, mouse, keyboard | included | included | needs SDL or similar | needs SDL or similar | included | needs SDL or similar |
| File dialogs, dropped files | included | included | no | no | dropped files only | no |

- **SDL 3:** does the window, input, file dialogs and drawing on the graphics card, and nothing about the look. That is what
  we need. We make the controls, as we already do for most.
- **GTK 4:** the most complete, and the only one here with good support for screen readers. But it keeps its own tree of controls
  with its own look, so all code would have to be turned around, and its controls fought to look like rekordbox. A good choice for a
  normal desktop program, not for this one.
- **Nuklear:** nice small C, but it still needs SDL below it, and we would replace most of its controls.
- **Dear ImGui:** the closest to egui, and strong. It is C++, though, so the C part would be only a layer on top.
- **raylib:** like SDL, but aimed at games: no file dialogs, and weaker for text and desktop use.
- **LVGL:** made for devices with small screens.

## What SDL costs us

- **Controls to make:** text field (cursor, selection, clipboard, input of other scripts), menus, scrolling, long lists, dialogs.
  The text field is the hardest.
- **Screen readers:** SDL gives them nothing. egui can, so this is a step back if anybody uses it.
- **Packages:** Ubuntu 26.04 and later have SDL 3. Ubuntu 24.04 does not, so there it has to be built along with the app.
  SDL_ttf needs FreeType, and HarfBuzz for scripts such as Arabic.
- **The work itself:** 39,000 lines is more than everything ported so far. The panels also use some 400 different fields and functions
  of the app's state, which stays in Rust for now.

## How to do it without breaking the app

1. **SDL under the existing interface.** A small C part opens the window, passes on mouse and keyboard, and draws. egui stays, but
   only works out the picture: it gives triangles and textures, which SDL can draw (`SDL_RenderGeometryRaw`). The app stays
   complete, and nothing looks different.
2. **Our controls in C:** drawing, text, theme and the set of controls, each compared with a picture of the Rust one.
   Done: drawing, the theme (`c/ui/theme.h`, see [theme.md](theme.md)), how the controls of Preferences and the dialogs look (`c/ui/controls.h`), and text (`c/ui/text.h`): the texts that the app places itself, in all windows, and most of those in Preferences (`c/ui/label.h`). The app uses them always, not only with SDL. Tests compare all of it with what egui made: about 15,000 drawings triangle by triangle, and 21,000 texts letter by letter and pixel by pixel. In the window, only the edges of round knobs are a little different (egui has ready pictures of small discs, C draws them), and some lines are one pixel higher or lower: egui gives sizes that come out at the same number of pixels the line height of the one that was used first, C gives each its own.
   Text needs no SDL_ttf, as was planned at first: `stb_truetype.h`, one file, reads the fonts. Joined letters, as in Arabic, are not there; egui does not have them either.
   How controls react is done too (`c/ui/react.h`): which one the mouse is for, hover, press, click, double click, dragging, and Enter or the space bar on the control that has the keyboard. The switches, radio buttons, check boxes, sliders, knobs, buttons and "?" hints of Preferences and the dialogs use it. A test plays the same random mouse and key events to egui and to C, on screens where things lie across each other, come, go and move: 90,000 pictures in each run, and once 450,000, with the same result in all. egui still keeps the places of all controls and the order of windows and menus, moves the keyboard from one control to the next, and does the rest of the app.
   Menus are done as well (`c/ui/menu.h`): the menu bar, the menus of the right mouse button, and the menus that open beside an item. C decides which one is open and where, and draws the items. egui still has the layer of each menu, its frame and the lines between items, and the few check boxes and texts in menus. A test plays the same random mouse and Escape events to egui's menus and to these: in 24,000 pictures the same menus are open, at the same places, and the same is chosen.
   So are the lists to choose from, with the field that opens them (`c/ui/list.h`), and the items in them, also where the app uses such an item as a tab. egui still has the layer, the frame and the scrolling of the open list. A test like that of the menus gave the same in 24,000 pictures. One thing is better than in egui: a list can have fields that open another one, as the settings of MERGE FX do, and stays open meanwhile.
   Tips are done (`c/ui/tip.h`): when one shows, where, and its text. egui still has their layer and frame. In 24,000 random pictures the same tips showed at the same places as with egui.
   Fields to type in are done (`c/ui/field.h`, `c/ui/number.h`, `app/src/c_field.rs`): text, cursor, selection, undo, input methods, which part of a long text shows, and the fields for numbers. egui still says which field has the keyboard, and passes on what is typed. A test types, clicks and drags the same at random in egui's fields and in these: 12,000 pictures in each run and once 190,000. In two of these the mouse was within 0.002 of a pixel of the middle of a letter, and the cursor came at the other side of it; in some others a text is one pixel aside, where it is half way between two. What is different on purpose:
   - Words can have all letters: a double click on "Beyoncé" selects all of it.
   - Line breaks that are pasted become spaces.
   - A field that shows another item, or that opens again, does not undo to the old text.
   - In numbers a comma is a decimal point too; the arrow keys change whole numbers by one (egui rounded the step away) and stay within the limits; and a number that is reached with the Tab key is selected, so that typing replaces it.
   - The height at which the mouse is in the field does not matter.
   So are texts that are cut to their room, with "…" for the rest (`text_fit` in `c/ui/text.h`, `app/src/c_label.rs`): the file details in the information window, and the dropdowns of Preferences. For the folder of the recordings the end stays, which says most. A tip shows the whole text. Two tests compare them with egui's. egui does not put the "…" at a whole pixel before it measures, so where a text only just fits, one letter more or less can stay. The details in the information window cannot be selected with the mouse any more; the right mouse button copies all of such a text.
   So are the usual buttons, boxes to tick and radio buttons outside of Preferences (`c/ui/button.h`, `app/src/c_button.rs`), also in menus and for the fields with numbers. A test shows random ones to egui and to these, with the same mouse and keys, and compares their places, clicks, triangles and letters. In the app, buttons with letters of size 11.5 are up to 1 pixel lower than before: egui gives those letters the line height of size 12.
   So are all other labels (`Label` in `app/src/c_label.rs`): lines at the left, in the middle or at the right, broken where there is no more room. A test compares random ones with egui's in rows, columns and tables. Two differences: their text cannot be selected with the mouse any more, but the right mouse button offers to copy it (not in menus and lists); and in a layout that is filled, egui spreads the words of longer texts over the full width, which nothing in the app needs.
   So are the sliders with a round knob (`c/ui/slider.h`, `app/src/c_slider.rs`), the bars that show how far something is, what turns while one waits, and the lines between items (`c/ui/bar.h`, `app/src/c_bar.rs`). Tests compare them with egui's: places, triangles, and the values that the mouse and the arrow keys give.
   To do: the title and the close button of windows, scroll bars, and what egui still decides about places and layers.
3. **Panel by panel,** in the same window. A panel in C gets a plain struct with what it shows, and gives back what the user did.
   Small ones first, the browser and the waveforms last.
   The first one is the row at the foot of the window (`c/ui/footer.h`, `app/src/c_footer.rs`). What all panels need is in `c/ui/panel.h`: shapes, texts and pictures one over the other, and controls, for which the program tells what the mouse does and shows the tips (`app/src/c_panel.rs`). A test shows random footers as they were drawn before and in C, and compares triangles, letters and clicks. New is that a message that is too long ends in "…" and has a tip with all of it, instead of running over the totals.
   The row at the top is the second (`c/ui/header.h`, `app/src/c_header.rs`), in EXPORT, PERFORMANCE and EDIT: the mode, the layout, the tiles that show and hide panels, the volume, the levels and the clock. The program still opens the two lists. Its signs, such as the gear, the arrows and the knob, are in `c/ui/marks.h`, and the players use them too. The same kind of test compares it. New is that all its tips go when "Show Tooltips" is off in Preferences; before, only some did.
   The third is the strip with which one records (`c/ui/recorder.h`, `app/src/c_recorder.rs`), in EXPORT and PERFORMANCE.
   The fourth is the titles of the menus at the top (`c/ui/menubar.h`, `app/src/c_menubar.rs`). What is in the menus is still in `app/src/menus.rs`.
   The fifth is the columns of tiles beside the browser and in the sub-browser (`c/ui/tiles.h`, `app/src/c_tiles.rs`), with their icons in `c/ui/icons.h`.
   The sixth is the strip below the waveform of the player in EXPORT (`c/ui/strip.h`, `app/src/c_strip.rs`): its tabs, and CUE/LOOP with the hot cues, the memory cues and the loops. The program opens the menu of a hot cue and the two lists. What the tab GRID shows is in `c/ui/strip_grid.h` and `app/src/c_strip_grid.rs`; its field for the BPM is still put there by the program, as fields in panels are not there yet. What STEMS shows is in `c/ui/strip_stems.h` and `app/src/c_strip_stems.rs`. New is that a status that is too long ends in "…", with all of it in its tip, instead of running under the buttons; and its tips go with "Show Tooltips" as the others do.
   The seventh is the column of buttons at the left of that player (`c/ui/transport.h`, `app/src/c_transport.rs`): previous and next track, the jumps, CUE and PLAY. The colours, buttons and round buttons that the panels of the players share are in `c/ui/player_parts.h`.
   The eighth is the top of that player (`c/ui/title.h`, `app/src/c_title.rs`): the artwork, the title and the artist, the times, the key and the tempo, and the zoom buttons over the waveform. New is that a title or an artist that is too long ends in "…", with all of it in its tip.
   The ninth is the panel at the right of the players in EXPORT, for one and for two of them (`c/ui/cues.h`, `app/src/c_cues.rs`): its tabs, MEMORY and HOT CUE. The program draws the menus and the field for a comment over it. New is that a comment that is too long ends in "…", with all of it in its tip, instead of running through the cross.
   The tenth is INFO in that panel, which the simple player has too (`c/ui/info.h`, `app/src/c_info.rs`): the rating, the colour, the comment and the tags. The program draws the field for the comment over it. New is that tags that are too long end in "…", with all of them in their tip.
   The eleventh is the top of each deck when EXPORT has two (`c/ui/deck_title.h`, `app/src/c_deck_title.rs`): the artwork, the texts, BEAT SYNC and MASTER, and in the Dual Player KEY SYNC and the shift of the key. New is that a title or an artist that is too long ends in "…", with all of it in its tip. The artwork is now in `c/ui/player_parts.h`, for this and for the top of a single player.
   The twelfth is the row of buttons of each of these decks (`c/ui/deck_row.h`, `app/src/c_deck_row.rs`): the grid, MEMORY, loops, the tempo, bends, MT, RST and Q. The buttons for loops are the same as in the strip of a single player, so both now have them from `c/ui/loops.h` and `app/src/c_loops.rs`. The program draws the field for the tempo over it. New is that all of the tempo is selected when it is clicked, so that typing replaces it, and that RELOOP/EXIT fits in its button.
   The thirteenth is the rest around the waveforms of two decks. What each has is CUE and PLAY, and in the Dual Player the jumps, A-GAIN and the switches of the bands (`c/ui/deck_side.h`, `app/src/c_deck_side.rs`). What they share is the crossfader, the zoom buttons, the link of the waveforms and jumps for both (`c/ui/decks.h`, `app/src/c_decks.rs`). The zoom buttons are the same as over a single player (`c/ui/player_parts.h`). With these, only the waveforms of the two layouts are still in Rust.
   The fourteenth is the simple player (`c/ui/simple.h`, `app/src/c_simple.rs`): PLAY, the artwork, the texts and the times. Its sheet with the rating, the colour and the comment was in C already (`c/ui/info.h`), so only its waveform is still in Rust.
   The fifteenth is the first of PERFORMANCE: the mixer (`c/ui/mixer.h`, `app/src/c_mixer.rs`), in its four layouts, whose places are now in C too. For its knobs and faders `c/ui/panel.h` got two functions: `panel_glide`, for a value that goes softly to where it is put, and `panel_slide`, for a fader that follows the mouse. A knob is `player_knob` in `c/ui/player_parts.h`. The values beside them still come from the program, which knows how many dB they are. New is that A-GAIN shows where TRIM was; in the two vertical layouts it was over HIGH, and a click on TRIM did nothing.
   The sixteenth is the row below it (`c/ui/mixer_row.h`, `app/src/c_mixer_row.rs`): MIX and LEVEL of the headphones, the crossfader, and the buttons that put a deck on one of its sides. The ring of LEVEL now lights up under the mouse like that of all other knobs; before, it was drawn twice, and the second one hid it. Also new: a fader that is moved in small steps, with Shift, stays there when it is let go; before, it jumped to the mouse.
   The seventeenth is the top of a deck in PERFORMANCE (`c/ui/perf_title.h`, `app/src/c_perf_title.rs`): the number, the artwork, the title, the artist, the times, KEY SYNC with the shift of the key, BEAT SYNC and MASTER, in all layouts, whose places for it are now in C. The waveform of the whole track below it is still of the program. New is that a title or an artist that is too long ends in "…" and is whole in its tip; before, it was cut off.
   The eighteenth are small parts of a deck in PERFORMANCE (`c/ui/perf_deck.h`, `app/src/c_perf_deck.rs`): the row of its stems, the pads for STEMS, and the tabs PAD and GRID. A button for a stem is `player_stem` in `c/ui/player_parts.h`, also for the strip in EXPORT. An older drawing of the pads for HOT CUE, BEAT JUMP and BEAT LOOP and of their list, which `ui_pads.rs` had replaced, is gone; only SP.SCRATCH, which a controller can choose, still showed it, and has the HOT CUE pads of `ui_pads.rs` now.
   The nineteenth are the pads for HOT CUE and the button for the list of pad modes (`c/ui/perf_pads.h`, `app/src/c_perf_pads.rs`). They scroll, so a panel can now cut off what is outside of a place (`panel_cut`) and knows how far the mouse wheel was turned; the browser needs both later. A comment that is too long ends with "…" and is whole in its tip, and the sign of a loop always shows.
   The twentieth are the pads for BEAT JUMP, BEAT LOOP, KEY SHIFT and KEYBOARD, the buttons for their pages, and the two controls of KEYBOARD (also in `c/ui/perf_pads.h`, with `app/src/c_label_pads.rs`). "Add comments" in the menu of a HOT CUE pad now opens a field on that pad; before, it only showed in EXPORT.
   The twenty-first are the pads for USER and MEMORY CUE (same files). A long comment of a memory cue now ends in "…" and shows whole as its tip; before, it ran under the cross. "CUE" beside the star in the track list is a little smaller, so that all of it shows.
   The twenty-second are the pads for SLICER and ACT. CENSOR and the rows below them (same files). In 2Deck Vertical the last pad is no longer cut off, the arrows for ROLL and all of ACT. CENSOR have tips, and a long name of a mode no longer touches the arrow of its button. What these modes show on the enlarged waveform stays in Rust until the waveforms.
   The twenty-third are the pads for PAD FX, SAMPLER and SEQ. CALL (`c/ui/perf_play.[ch]`, `app/src/c_play_pads.rs`), and with them all pads of PERFORMANCE. A long name of a sample or pattern ends in "…" and is shown whole as a tip, in 2Deck Vertical the last pad is no longer under the button for the modes, the buttons of PAD FX can be read in the light appearance, and a name of a pattern can have spaces while it is typed. The menus of PAD FX and of the names stay in Rust, as all menus do.
   The twenty-fourth are the box for loops and the platter with CUE, PLAY and the tempo (`c/ui/platter.[ch]`, `app/src/c_platter.rs`), so that of a deck in PERFORMANCE only its overview is left. The BPM is rounded instead of cut off (127.996 is 128.00), MA lights up under the mouse as AU does, and both have tips.
   The twenty-fifth is the whole track in small, for all players (`c/ui/overview.[ch]`, `app/src/c_overview.rs`), with its loops, cues, minutes, phrases and vocals, and how far separating is. The picture of its waveform is still made in Rust (`app/src/ui_wave/overview.rs`). A click on it in PERFORMANCE follows Needle Lock now, ends a loop that it goes out of, and leaves the cue point where it is.
   The twenty-sixth is the tab GRID of a deck in PERFORMANCE (`c/ui/perf_grid.[ch]`, `app/src/c_perf_grid.rs`). Its signs came from an installed rekordbox, so that most of its buttons were empty on Linux; they are our own now, those of the strip in EXPORT with one more. In a narrow deck its columns are closer together, where the last ones were cut off. The BPM can be read in the light appearance too.
   The twenty-seventh is the sampler of PERFORMANCE (`c/ui/sampler.[ch]`, `c/ui/sequencer.[ch]`, `app/src/c_sampler.rs`): its 16 slots, its controls, the panel for a sample and the sequencer. In a window narrower than 1260 points its parts no longer lie over each other or go off the edge. The cross that deletes a pattern works, where it was gone once the mouse was on it. GAIN and the fader also move with Shift held, a long name ends in "…" and is shown whole as a tip, and what shows while the mouse is near stays when a tip opens over it, in all panels.
   The twenty-eighth is the effects of PERFORMANCE (`c/ui/beat_fx.[ch]`, `c/ui/color_fx.[ch]`, `c/ui/merge_fx.[ch]`, with what they share in `c/ui/fx_parts.[ch]`; `app/src/c_fx.rs`): FX1 and FX2, the CFX row and MERGE FX. Their lists and the settings of MERGE FX are still opened by Rust, and what is chosen is kept in `app/src/ui_fx.rs`. With Shift held COLOR also leaves the middle and SAMPLE VOL also moves, where they stood still. In a narrow window a name gets smaller letters if it does not fit its button, and all controls have a tip.
   The twenty-ninth is GROOVE CIRCUIT of PERFORMANCE with DRUM CAPTURE (`c/ui/groove.[ch]`, `app/src/c_groove.rs`): the four slots, their knobs, the banks and the release FX. Its lists and menus are still opened by Rust; the windows, what is dropped on the slots and the capture area on the waveform are in `app/src/ui_groove.rs`. A knob turns slowly with Shift, a name that is too long ends in "…", and in a narrow window the numbers of a slot no longer go through its knob. Without the factory loops of rekordbox, which only come with it, the panel opens without an error. The tiles of the panels in the header have signs of their own, where they were blank.
   The thirtieth is MIX POINT LINK of PERFORMANCE (`c/ui/mix_link.[ch]`, `app/src/c_mix_link.rs`): the row at the top, the overview with the times, the decks with their points, and all that is over the waveforms. The waveforms themselves are still drawn by Rust, in between. "MIX IN :" and "MIX OUT :" are no longer squeezed, a guide without room for its lines is cut off and whole in its tip, and the keys that slide the overview stop at the end of the longest track.
   The thirty-first is what is over the enlarged waveforms of PERFORMANCE (`c/ui/wave_strip.[ch]`, `app/src/c_wave_strip.rs`): the strip with zoom, Matching, Capture and DRUM CAPTURE at the left or at the top, the letters of the hot cues, the beat counts, and the numbers of the decks. Matching, Capture and DRUM CAPTURE have signs of their own, where they were rings, the strip no longer covers the numbers of four decks side by side, and its tips follow the setting for tips.
   The thirty-second is what is over the waveform of a deck there (`c/ui/wave_marks.[ch]`, `app/src/c_wave_marks.rs`): the sections of the slicer, ACT. CENSOR, the ranges that Automix fades over, and the part that Capture or DRUM CAPTURE takes, with the label at the mouse while it is dragged. They are drawn with their waveform now, in all layouts and under the strip with zoom. Before, those of the slicer and of ACT. CENSOR never showed, as they were cut off at the edge of the deck.
   The thirty-third is the PAD EDITOR (`c/ui/pad_editor.[ch]`, `app/src/c_pad_editor.rs`). Its lists of modes and templates were read from a file of rekordbox for the Mac, so they were empty on Linux, and the pads of USER 1 to 8 could not be given anything. They are in the program now (`pads::EDITOR_MODES`). The window shows in all layouts of PERFORMANCE.
   The thirty-fourth is the Automix playlist beside the list of tracks in PERFORMANCE (`c/ui/automix.[ch]`, `app/src/c_automix.rs`): its buttons, the names of its columns, and its rows. The program scrolls it, and draws the window with its settings. New is that a title, an artist or a count that is too long ends in "…".
   The thirty-fifth are the rows of all trees of the browser (`c/ui/tree.[ch]`, `app/src/c_tree.rs`): the collection, playlists in Tree View and Column View, devices, histories, explorer, related tracks, recordings and samples. There were four functions for them, and now there is one. The program places the rows, and does what a click means. New is that a name that is too long ends in "…".
   The thirty-sixth are the lists of the browser that have the same look (`c/ui/table.[ch]`, `app/src/c_table.rs`): the rows of Automix, and the samples, the libraries of iTunes and rekordbox xml, the explorer and the recordings with their titles and the names of their columns. The program makes the texts of the rows that show, scrolls them, and does what a click means. New is that a text that is too long ends in "…"; the explorer and the recordings now look like the others, a row that is clicked in the explorer is selected, and a file that is in the collection has a tick there.
   The thirty-seventh are the tracks and histories on a device, with the same table, which also shows the free space now, and the windows of Related Tracks and Track Suggestion beside the list of tracks (`c/ui/similar.[ch]`, `app/src/c_similar.rs`). Their lists that open, and which tracks go with one, stay in the program. New is that names that are too long end in "…", and that the name of the source track uses all of the room at its left.
   The thirty-eighth is the row above the list of tracks (`c/ui/list_title.[ch]`, `app/src/c_list_title.rs`): its title, Traffic Light, the four ways to show the list, the place of the search, and the tile of the Playlist Palette. The field to type in is laid over it. New is that this tile also shows at Devices and Histories, where it was drawn outside of what shows.
   The thirty-ninth are the names of the columns over the list of tracks (`c/ui/columns.[ch]`, `app/src/c_columns.rs`): sorting, moving a column, its width, and the sign of the attributes. The mark of where a column goes and the line down the list are still drawn by the program. New is that moving a column works, and that its edge can be taken from both sides.
   The fortieth are the rows of the list of tracks and of the duplicates (`c/ui/track_row.[ch]`, `app/src/c_track_row.rs`): texts, status, artwork with its button, stars, colour, and the key that goes with the deck. The waveform of the Preview column is still drawn in them by the program, and so are the line where dragged tracks go and the field to edit a cell. New is that a text that is too long ends in "…", and that the stars are those of all other lists.
   The forty-first are the column browser (`c/ui/browse.[ch]`, `app/src/c_browse.rs`) and the scroll bar of the list of tracks (`c/ui/scroll.[ch]`, `app/src/c_scroll.rs`). New is that the number of tracks also shows after a name that is too long, that a chosen row has white text in Light, that the handle of the bar stays where it is held, and that scrolled rows do not cover the lower edge of the names of the columns. The filter bar already has controls that C draws; placing them comes with the dialogs, which do that the same way.
   The forty-second is what belongs to the enlarged waveforms, in all layouts (`c/ui/wave_view.[ch]`, `app/src/c_wave_view.rs`): beats, loops, cues, phrases, vocals and the line where it plays. One drawing now does it for the players across, for the two halves and for the upright ones, which was twice the same in Rust, as was what the mouse does. The waveform itself is still drawn by Rust, between the back and the rest, as it follows rekordbox. New is that upright an end of a loop that is moved has its name IN or OUT, that this name is at the base of the lower half too, and that the lines of beats upright have the same gray in Light.
   The forty-third is EDIT mode without its dialogs (`c/ui/edit_panel.[ch]`, `c/ui/edit_wave.[ch]`, `app/src/c_edit.rs`): the bar of the project, the track, the pads, the palette, and what belongs to the two waveforms. The waveforms themselves are still drawn by Rust, between the back and the rest, and so are the light where a track can be dropped and the field for the name of a row. New is that new, save, render, zoom in, zoom out and the bin have signs that can be told apart, that the arrow of the open zoom points down, that a loop shows as long as any of it is in view, that artwork keeps its shape, that names that are too long end in "…", that the BPM is rounded as a whole, and that a right click anywhere on a row of the palette opens its menu.
   The forty-fourth is the window of all dialogs, with the sheet that lists and tips are on (`c/ui/dialog.[ch]`, `c/ui/sheet.[ch]`, `app/src/c_dialog.rs`), the settings of Automix (`c/ui/automix_settings.[ch]`, `app/src/c_automix_settings.rs`), and the stars and colours of the filter (`c/ui/filter.[ch]`, `app/src/c_filter.rs`). egui still places the windows and knows which one is over the others, and the program still puts the controls in them. New is that a dialog opens in the middle, that one stays where it is when an edge is pulled past its smallest size, that a title that is too long ends in "…", that the questions about a device have the same buttons as the others, which answer to Enter and Escape, and that the colours of the filter light up under the mouse.
   The forty-fifth is Preferences (`c/ui/prefs_side.[ch]`, `c/ui/prefs_parts.[ch]`, `app/src/c_prefs.rs`): its pages, its tabs, the lists of what players show, the commands with their keys, and the small pictures on some pages. The switches, buttons, fields and texts of the pages were in C before; what a page has, where it is and what it does stays in the program. New is that the sign of the chosen page is also white in Light, as its name is, and that a head in the list of keys lights up under the mouse. What was read from an installed rekordbox for macOS is gone, as this version is for Linux.
   The forty-sixth are the windows with a look of their own (`c/ui/midi.[ch]`, `c/ui/managers.[ch]`, `c/ui/track_info.[ch]`, `app/src/c_midi.rs`, `app/src/c_managers.rs`, `app/src/c_track_info.rs`): MIDI setting with its table and lists, the Duplicated and the Missing File Manager, the page Summary of the Information window with its tabs, the Playlist Palette, and the threshold for recordings in Preferences. MIDI setting is now a window as the others are: it had the red dot of macOS to close it. Its warning about a player no longer runs under DEFAULT, texts that do not fit end in "…", the Duplicated File Manager says "1 Track" and "2 Tracks", and all pages of the Information window and the list count megabytes in the same way.
   The forty-seventh are all shapes that the program still drew by itself: grounds, edges, lines, where something can be dropped, and the small signs of the browser (`c/ui/signs.[ch]`, `app/src/c_draw.rs`). The program says where, and `c/ui/paint.c` draws them. The old signs are only in the tests, that compare them. New is that the stars of the Information window light up under the mouse, as those of the filter do. What Rust still draws are the waveforms, and the menus and fields of egui itself.
   The forty-eighth is how lists and pages are scrolled (`c/ui/area.[ch]`, `app/src/c_area.rs`): the wheel, dragging and rolling on, going to a row, which rows show, and the bar. It feels as with egui, by the same rules. New is that a list without a bar does not keep rolling at its end, that a press just beside the handle of a bar does not make the list jump, and that a press on the end of a very short handle does not either. The program still shows the content, and egui still gives the turns of the wheel smoothly.
   The forty-ninth are the sheets of menus and of the two lists that are not a menu (colours of a track, attributes in EDIT), the grounds of the panels, and what closes a menu (`app/src/c_menu.rs`, `c/ui/sheet.[ch]`). With that nothing of what egui draws itself is left, so the part of `app/src/ui_feel.rs` that searched its drawings for buttons, to light them up slowly, is gone. egui still has the layers of the windows, the places of what is on them, the mouse and the keyboard, and makes triangles of the waveforms that Rust draws.
4. **egui goes, with eframe and winit,** in parts.
   The first are eframe and winit: the older windows, which were kept for comparing, are gone, and with them the build without SDL (`--no-default-features`) and 163 packages that only they needed. The clipboard is always that of SDL.
   The second is `egui_extras`, which only drew SVG pictures. The logo is drawn by `c/ui/logo.c` from the outlines of its SVG, with what draws the letters, and is sharper when it is small. Every other SVG was read from an installed rekordbox on a Mac, so none ever showed on Linux: that is gone, and our own signs, which always stood in for them, are the only ones now.
   The third is egui's tessellator, which made triangles of shapes. All that shows is triangles already when the C library has drawn it, so these go straight to `c/ui/draw.c`, which draws together what can be. The last shapes that egui drew, the ground of every other row in two lists of keys and in the hot cue banks, are drawn by `striped` in `app/src/c_draw.rs`. What is left of egui: the layers of the windows, the places of what is on them, the mouse and the keyboard, and what it remembers.
   The fourth are the pictures (`app/src/pictures.rs`): covers, waveforms, the logo and the letters go straight to `c/ui/draw.c`, and shapes of one colour need no picture any more.
   The fifth are the fonts (`app/src/fonts.rs`): egui gets none, as it has no text to show, and our files with their licences are in `app/assets/fonts`. Hack, a font that nothing used, is gone.
   The sixth is accesskit, which told screen readers what is in a window: SDL does not pass that on. The program used it itself to let Return and Escape press a button of a dialog; `press_next` in `app/src/c_react.rs` does that now.
   The seventh is what the windows and controls remember between two pictures (open folders, text being typed): our own store in `app/src/keep.rs`.
   The eighth are the panels of the main window: `c/ui/main_view.c` divides it, and `app/src/c_main_view.rs` shows them.
   The ninth are rows and columns of cells: `c/ui/grid.c`, used by `app/src/c_grid.rs`.
   The tenth is which control the keyboard is for: `c/ui/focus.c`, used by `app/src/focus.rs`. New is that the Tab key goes around in a dialog; it went to the menu bar behind it after the last control. It does not stop any more at the ground of a dialog or a list either, where nothing could be seen of it.
   The eleventh are the layers of a window, for dialogs, menus, lists and tips: where they are, which is before which other and which one is under the mouse. They are in `c/ui/layers.c`, used by `app/src/c_layers.rs`. egui still draws them, in the order that C tells it. New is that the mouse counts for a list or menu where it shows, also when it had to be moved into the window.
   The twelfth is the list of controls: each says to C itself where it is and what it takes (`react_shows` in `c/ui/react.h`), so C does not read it from egui any more.
   The thirteenth is what the mouse did and the time: `c/ui/mouse.c`, used by `app/src/input.rs` (`ui.seen(|i| …)`).
   The fourteenth are the keys: which are held, which only repeat and which a command takes (`c/ui/held.c`). How the window is (its size, full screen, files dropped on it) comes the same way, so the program asks nothing of egui's input any more.
   The fifteenth is what the program asks of its windows: the form of the cursor, text for the clipboard, where somebody types, full screen, closing (`app/src/output.rs`). `app/src/windows.rs` does it after each picture.
   The sixteenth is when the next picture is due, so that nothing is drawn while nothing changes: `c/ui/wake.c`, used by `app/src/wake.rs` (`ctx.again()`, `ctx.again_after(…)`).
   The seventeenth is where each control goes: `c/ui/layout.c`, used by `app/src/ui.rs`. The `Ui` in there takes the place of the one of egui everywhere; the controls are told only to C now. In the tests each has one of egui with it, and both must agree after every step.
   The eighteenth is the list of all that a window shows, in the order of its layers: `c/ui/scene.c`, used by `app/src/painter.rs`. The `Painter` in there takes the place of the one of egui, and `app/src/windows.rs` draws what is on that list. So egui no longer knows what shows; only the tests still tell it.
   The nineteenth is what a control tells about clicks, dragging and the keyboard: `app/src/response.rs`, filled in from `c/ui/react.c`. The `Response` in there takes the place of the one of egui. The edge of a field or a list that has the keyboard is a little larger again; since the focus is kept in C, egui did not know of it.
   The twentieth is how things look where nothing else is said: the fonts, colours and distances in `app/src/style.rs`. They begin with the values of egui, and `theme.rs` puts those of the app in their place. Each `Ui` has such a style, so a part of a window can have one of its own.
   The twenty-first is what makes the pictures: `app/src/context.rs`. Its `Context` takes the place of the one of egui. It knows which window a picture is made of, makes one twice when a size was not known, and tells the parts above when one begins and ends. The second windows (Preferences and Split Screen) are opened by `app/src/windows.rs` itself. egui does not run any more: what is left of it in the program are its types, such as `Rect`, `Id` and `Event`.
   The twenty-second is that the program names egui in one file only, `app/src/gui.rs`, which hands on the types that are left: places and sizes, colours, names of controls, keys and events. They are replaced there by our own, in parts.
   The twenty-third is what comes in: the events, the keys and what is held with them, and how a window is (`app/src/gui/events.rs`, `app/src/gui/keys.rs`).
   The twenty-fourth is the names: the numbers by which a control or a layer is known, the kinds of layers, what a control wants to know of the mouse, how controls follow each other, and the fonts (`app/src/gui/places.rs`).
   The twenty-fifth is the last one: places, sizes and alignment (`app/src/gui/space.rs`), and colours, pictures and triangles (`app/src/gui/colour.rs`). Tests compare every calculation with egui's. With that egui is out of the program. It is built for the tests only, where the drawings and controls of before are still compared with the new ones.

As with the library, each step can be merged on its own, and we can stop after any of them.

## The trial

Step 1 is made: `c/ui` and `app/src/windows.rs`. These windows are the standard ones now, see the [README](../README.md).
Those of eframe were kept for comparing until step 4.

What was seen, on displays without a graphics card:

| | Result |
|---|---|
| Same picture | everything is at the same place. Only the edges of scaled pictures (icons, the overview waveform) differ a little in softness: eframe mixes them as light, SDL mixes the stored values |
| Double size, for sharp screens | the same |
| Keyboard, text, copy and paste, menus, double click, dragging, the mouse wheel | works |
| Input methods | Korean with ibus works on X11, also what is being composed shows; so do dead keys (´ and then e) |
| Dropping files | works on the track list and on the slots of the sampler. With eframe a file for a slot landed in the track list, as it does not tell where it was dropped |
| Preferences, Split Screen, full screen | works |
| Places and sizes of the windows | kept without moving over several starts, also when maximized; on X11, and on GNOME's Wayland through XWayland |
| Processor time, drawing included, as there is no graphics card | 44 s against 71 s with eframe, for about 1,020 pictures each |
| While nothing happens | none |

Not tried yet:

- a real graphics card, and how smooth the waveforms move there
- KDE's Wayland, and XWayland on a screen with a scale: the desktop may then make the window a little blurred
- dropping files with a real file manager (a small test program did it as they do), and on Wayland itself
- input methods on Wayland, and those for Chinese and Japanese with their lists of candidates

A press shorter than about 5 ms counts twice on X11, as SDL hears it from two devices. No hand is that fast, but `xdotool click` is; hold the button for 20 ms in scripts.

Known differences: SDL has no hand that takes hold of something as mouse pointer, so a cross of arrows is shown, and screen readers get
nothing.

## Sources

- SDL 3.4.22 [licence](https://github.com/libsdl-org/SDL/blob/release-3.4.22/LICENSE.txt),
  [drawing](https://github.com/libsdl-org/SDL/blob/release-3.4.22/include/SDL3/SDL_render.h),
  [file dialogs](https://github.com/libsdl-org/SDL/blob/release-3.4.22/include/SDL3/SDL_dialog.h),
  [Ubuntu packages](https://packages.ubuntu.com/search?keywords=libsdl3-dev)
- [SDL_ttf 3.2.2](https://github.com/libsdl-org/SDL_ttf/blob/release-3.2.2/include/SDL3_ttf/SDL_ttf.h)
- [GTK 4 drawing model](https://docs.gtk.org/gtk4/drawing-model.html)
- [Nuklear](https://github.com/Immediate-Mode-UI/Nuklear), [Dear ImGui](https://github.com/ocornut/imgui),
  [raylib](https://github.com/raysan5/raylib), [LVGL](https://github.com/lvgl/lvgl)

The remarks on how the toolkits other than SDL feel in use are judgement, not measured here.
