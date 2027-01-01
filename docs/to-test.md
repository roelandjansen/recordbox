# To test by hand

What the tests in the repository cannot check: it needs real hardware, a real desktop, or music that plays.
What works moves to the second list.

## To do

| What | How | Since |
|---|---|---|
| Backup and restore | Library > Backup Library with the music files: the bar moves within a large file too, Cancel stops at once and leaves no file. Then Restore Library, also from a backup that an older version made: the library, the pictures and missing music files are there again, and files that exist stay as they are | backup in C |
| Removing and restoring a track | Remove a track that is in playlists, in a history, and has cues, a grid, tags and matches; then Track > Restore Removed Tracks: all of it is there again, also the key that Enhanced found. Also one that an older version removed | removed tracks in C |
| Smooth drawing | PERFORMANCE with two tracks that play, and a long list that is scrolled: as smooth as before; also with Preferences open beside it | everything drawn through painter.rs |
| Dragging | In the browser, drag a track over the list: only its own row is lit; drag a number, such as the BPM in a dialog, with Shift: it goes ten times slower | which control is dragged asked from C |
| Everything larger | Ctrl with + and − makes the whole window larger and smaller, Ctrl with 0 as it was | pictures made by context.rs |
| The form of the mouse's cursor | Over a field to type in, the edges of columns and of dialogs, a jog wheel; on Wayland too | windows asked through output.rs |
| Typing with an input method or a compose key | In the search field: é, ß, or Japanese if that is set up; its window shows at the field | windows asked through output.rs |
| The wheel and a touch pad | Lists, waveforms (with Ctrl: zoom) and knobs: as fast and as smooth as before | mouse in C |
| The keys Tab and the arrows | In a dialog: Tab and Shift+Tab go around in it and never to what is behind it, Return and Escape press its buttons; in a field the arrows move the cursor, on a slider they change it; typing in the search field while a dialog is not open | keyboard focus in C |
| A long menu or drop-down list near the bottom of the window | It moves up into the window; every item can be chosen, and a click next to the items does nothing | layers in C |
| MIDI button in the top row | PERFORMANCE, with a controller connected: MIDI is bright, opens its window and closes it; it closes when the controller is unplugged | header row in C |
| New, save and render in the top row | EDIT, with a project open: each button does its work, and lights up under the mouse | header row in C |
| Recorder strip, the rest | EXPORT and PERFORMANCE, while music plays: the indicator moves and holds its peaks, the level knob, the times run | recorder strip in C |
| REC while it waits for sound | Preferences: start recording when there is sound. Press REC: the button blinks until the music starts | recorder strip in C |
| Menus at the top | With the mouse and with Tab, Enter and the arrow keys, on Wayland | menu bar in C |
| Preview of recordings | In Recordings: a click in the Preview column plays from there, a click elsewhere or Escape stops it, Play in the right-click menu; also a recording of an hour or more | recordings-preview |
| Tiles beside the browser | Each source at the left, the windows at the right, the sign to sync; those in the sub-browser; Automix in PERFORMANCE | tiles in C |
| Strip below the waveform | EXPORT, while music plays: a hot cue starts at once when it is pressed, also with quick taps; with Gate Cue it plays while it is held; Shift and a click deletes it. Loops with AU and MA; IN and OUT blink while the arrow keys move that end | CUE/LOOP strip in C |
| The tab GRID | EXPORT, with a track that is not perfect: TAP along with the music, type a BPM, move and stretch the beats, also with the button held; the metronome sounds at its three levels | GRID in C |
| STEMS | EXPORT: STEMS in the strip, SEPARATE, the progress and STOP; then switch parts off and on while music plays, with MUTE and with SOLO; EXPORT the vocals | STEMS in C |
| CUE and PLAY | EXPORT, with sound: PLAY; hold CUE while it stands on the cue point, and let go; CUE while it plays; the jumps while it plays | column in C |
| Title line | EXPORT: a track with artwork, once wide and once high; the cover fades in and keeps its shape | title line in C |
| MEMORY and HOT CUE | EXPORT, with sound: click a cue and a loop while it plays; make a loop active with its ∞ and let the track run into it; double-click for a comment | cue panel in C |
| INFO | EXPORT: give a track a rating, a colour and a comment, restart, and see them again; a track with many tags | INFO in C |
| Two decks: their titles | EXPORT with 2 Players and Dual Player, with sound: BEAT SYNC and MASTER while both play; KEY SYNC and the shift of the key; a double click on the key takes the shift away | top of the decks in C |
| Two decks: their buttons | EXPORT with 2 Players, with sound: hold the pitch bends and let go; hold − and + of the tempo; hold the two buttons that move the grid; loops, also IN and OUT; type a tempo | row of the decks in C |
| Two decks: the rest | EXPORT with 2 Players and Dual Player, with sound: hold CUE; the crossfader while both play; in the Dual Player A-GAIN, HIGH, MID, LOW and jumps for both; scroll linked waveforms | rest of the decks in C |
| Simple player | EXPORT with Simple Player, with sound: PLAY; the times run; a click on them switches the bright one; a click on the artwork unloads the track; a very long title | simple player in C |
| Mixer | PERFORMANCE, with sound, 2 and 4 decks: the knobs, the faders and the meters; Shift while turning or pushing, for small steps; STEM with separated stems; CUE with headphones; a click on TRIM for A-GAIN, also in the vertical layouts | mixer in C |
| Row below the mixer | PERFORMANCE, with sound: the crossfader while two decks play, also with Shift; Ctrl and a click puts it in the middle; a deck on the left, on the right and on both sides; MIX and LEVEL with headphones; the crossfader while Automix goes from one track to the next | row below the mixer in C |
| Titles of the decks | PERFORMANCE, 2 and 4 decks: BEAT SYNC, MASTER and KEY SYNC while two tracks play; the arrows for the key, and a click between them to reset it; a click on the title or the artwork loads the selected track; the title dragged to the sampler; a long title ends in "…" and shows whole in its tip | titles in C |
| Stems of the decks | PERFORMANCE, with a separated track that plays: VOCAL, INST, BASS and DRUMS in the row and as pads (choose STEMS in the list below the pads), with MUTE and with SOLO, and with 3 stems instead of 4 (Preferences) | stems in C |
| HOT CUE pads of the decks | PERFORMANCE, with a track: press an empty pad and a set one, also while paused (it plays until let go), the cross, the menu of the right button, the wheel and the bar below the pads, a long comment; PAD Display; the edit view of KEYBOARD, where a pad chooses the cue | HOT CUE pads in C |
| Comment on a pad | PERFORMANCE, right click on a set HOT CUE pad, "Add comments": the field is on the pad; type, Enter. Also in PAD Display and in 2Deck Vertical | comment field on the pads |
| BEAT JUMP, BEAT LOOP and key pads | PERFORMANCE, with a track that plays: jumps while a loop runs (orange arrows), a loop on and off, KEY SHIFT, KEYBOARD with a hot cue chosen by the cog and from the list; in PAD Display the buttons for the pages, with Shift for BEAT JUMP | these pads in C |
| USER and MEMORY CUE pads | PERFORMANCE: MEMORY CUE in the list of modes, with a track that has memory cues and loops: call one while the track plays and while it does not, delete one with its cross. USER: give pads something in the pad editor, press them, also with Shift | these pads in C |
| SLICER and ACT. CENSOR pads | PERFORMANCE, with a track that plays: SLICER: hold pads, also two at once, change the length and the roll, the loop and the arrows, right click for Slicer Capture. ACT. CENSOR: IN and OUT, each effect, its beat with the arrows, CLEAR, ON/OFF | these pads in C |
| PAD FX, SAMPLER and SEQ. CALL pads | PERFORMANCE, with a track that plays: PAD FX: hold pads, also two at once, banks 1 and 2, the second page, and the gear to change a pad. SAMPLER: play samples, Shift to stop, and an empty pad while the deck loops takes the loop. SEQ. CALL: start patterns, Shift to stop, right click for the name, the cross of a saved one | these pads in C |
| Loop box and platter | PERFORMANCE, with a track that plays: start and end a loop, halve and double it, MA with IN, OUT and RELOOP. Scratch on the ring of the platter, drag it to another deck, drag the BPM up and down, - and + (also held) and RESET, the tempo range, CUE held, SLIP, Q and MT | these in C |
| Overview of the track | click and drag in it: in EXPORT with one, two and the simple player, and in PERFORMANCE. There a playing deck stays where it is while Needle Lock is on in the preferences (search for it there), and moves with it off; a loop ends if you go out of it; the cue point stays. Phrases with names and the vocal row (View menu), the blue line while a track is separated | this in C, Needle Lock in PERFORMANCE |
| Tab GRID in PERFORMANCE | in each layout: a sign on every button and nothing cut off. Set, CENTER, TAP in time, typing a BPM, moving the beats and changing their distance (also held), x2 and 1/2, whole and partial, undo and redo, the lock; the metronome and its volume with sound; A-GAIN; CUT, the kind of a phrase, CLEAR | this in C with its own signs |
| Sampler in PERFORMANCE | drag tracks to slots, PLAY (also held, with a gate), EDIT, the colours, record a pattern with REC, save and delete it, drag it to a deck; metronome; GAIN and the fader, also with Shift; a window as narrow as it goes | this in C |
| Effects in PERFORMANCE | FX panel open, a track playing: FX1 on deck 1 with one and with three effects, their lists, LEVEL and the arrows; the camera keeps the knobs; RELEASE FX while the button is held; AUTO and a tapped tempo; CFX for all channels and for each its own; MERGE FX on, its knob, off again; Shift while turning COLOR and SAMPLE VOL; Preferences > View > Layout > Effect Panel with one row; Preferences > Controller > Effect with one RELEASE FX | effects in C |
| GROOVE CIRCUIT in PERFORMANCE | Preferences > Extensions > STEMS: enable it, then its tile at the top. Drag tracks to slots, play them with the beat, SINGLE and MULTI, the banks, GAIN of a slot and of all (also with Shift), eject, the release FX while held, its list and beats; save, load, rename and delete a preset; DRUM CAPTURE (third page at the left of the waveforms) by pressing a slot and by dragging the area to it; four decks and a narrow window | this in C |
| Tiles at the top of PERFORMANCE | each sign says what it opens, in both appearances | they had none |
| MIX POINT LINK in PERFORMANCE | the tile with the link at the top. Play deck 1, set its MIX OUT point and a MIX IN point on deck 2 by clicking the waveforms and with the arrows, press MIX POINT LINK: deck 2 starts by itself at the right beat, with the bars counting down; SILENT and EDIT, moving the waveforms, the overview and its wheel, clearing the points; two and four decks | this in C, the start itself is as it was |
| The strip over the waveforms of PERFORMANCE | at their left, or at the top in the vertical layouts: its three pages, hiding it, zoom, Matching (two rings) with a track on both decks, Capture (scissors): then drag a running loop from the waveform to a slot of the sampler | this in C |
| The marks over the waveforms of PERFORMANCE | SLICER pads: the sections over the waveform, also in the vertical layouts; ACT. CENSOR; Automix: the fade ranges; Capture: drag a loop or the slicer's part to the sampler, DRUM CAPTURE to a slot of GROOVE CIRCUIT | this in C |
| The PAD EDITOR | PERFORMANCE: PAD in the top bar. Click the arrow of a mode button and choose USER 1; TEMPLATES fills its pads, and a click on a pad changes one. USER 1 is then in the decks' lists of modes: press its pads | this in C, and its lists, which were empty on Linux |
| The Automix playlist | PERFORMANCE: the last sign at the right of the list of tracks. Drag tracks to it, choose some, press Delete, right-click one; start it, save it, clear it, and open its settings. Delete must only remove from this list, and not ask about the collection | this in C, and what Delete does |
| The trees of the browser | Open each source at the left (collection, playlists, related tracks, explorer, samples, devices, histories, recordings) and its folders; make, rename and drag playlists; also Column View and the sub-browser | their rows in C |
| The small lists of the browser | Samples, iTunes or rekordbox xml, explorer, recordings and Automix: select (also with Ctrl and Shift), double click, right click, scroll, drag a sample or recording to a deck, click in the Preview of a recording; make the letters of the lists larger in Preferences | one table in C |
| Backup and restore | Preferences: make a backup, change something, restore it; start the program again and look whether the cues, playlists and pictures are there. Also an import from rekordbox xml with a playlist | the file of the library is opened, copied and replaced in C |
| Sampler lists and ACT. CENSOR | Make a list in the Sampler tree, add samples, rename and delete it, import a pack of samples; censor a part of a track in the pads, load the track again. Remove a track that has censored parts and add another file: it has none | their queries ported to C; an id is never used for a second track |
| Packs of samples | In the Sampler tree, import a pack (a zip file with sampler_pack.xml), also one with letters such as é in its names: its folder, lists and samples are there and play. The same pack again gives a second folder. Load a preset of GROOVE CIRCUIT from a pack | reading packs in C |
| Library of rekordbox | With a library of rekordbox 6 or 7 in `~/.local/share/Pioneer/rekordbox`: start the program with the sync on, and compare tracks, cues, My Tags, playlists and histories with rekordbox. Start it again: nothing counts as changed | copying and reading it is ported to C; only tested with libraries that the tests make |
| A device in the browser | Open the tracks, a playlist and a history of a real USB stick; select with Ctrl and Shift, right click; look at the free space; pull the stick out while its list shows | the shared table in C |
| Related Tracks and Track Suggestion beside the list | Open both with their tiles at the right; each button and list of the top, the gear, artwork, stars; double click, drag to a deck, right click | in C |
| The row above the list of tracks | Traffic Light and its deck; the four tiles; search with each choice behind the lens, and Ctrl+F; the arrows beside the name of a playlist; the tile of the Playlist Palette at the right; make the window narrow; also in the sub-browser | in C |
| The names of the columns | A click sorts, a second one turns that around; drag a name to another place, also to the last one, and start the program again; drag an edge from both sides; the menu of the right button; the filter at the left; also in the sub-browser | in C |
| The rows of the list of tracks | The stars; the button on the artwork and a click in the preview; edit a cell in place, also with an arrow key at once: the cursor stays; tracks with real artwork, both ways to show it; the signs while tracks are analyzed, of a missing file, a locked one and one of the Tag List, with their tips; Traffic Light; drag tracks to a deck and within a playlist; the duplicates window | in C |
| The column browser and the scroll bar of the list | Choose a genre, an artist and an album, and All again; a collection with many artists; the same in the sub-browser; drag the handle of the bar at its end and beside it, with a long list | in C |
| The enlarged waveforms | With sound: drag it while it plays and while it stands still, in all layouts; drag a hot cue by its letter and a memory cue by its triangle, and Escape while dragging; loop adjust; the wheel, with Ctrl too; "Click on the waveform for PLAY and CUE"; phrases and vocals on them (Preferences > View) | in C |
| EDIT mode | With sound: play, the loop, a row of the palette; drag a track from the list and one with real artwork; select by dragging, move the ruler, the wheel sideways; drag a range to the palette and back; rename a row; the pads and their second tab; save, open and render; close the browser and the palette | in C |
| Dialogs | Move them, pull their edges and corners, close with the cross, Enter and Escape; with a real stick: Property, Sync Manager, delete a track, import, the question to synchronize; a Hot Cue Bank List; tips and lists in a dialog; Automix settings; the filter (Alt+F) |
| Preferences | Every page and tab; the search; the lists of categories and of ways to sort (DJ System); change a key, and Copy, Rename, Export and Import of a mapping (Keyboard); in Light too |
| MIDI setting | With a controller: choose it, LEARN, ADD, DUPLICATE and DELETE a row, type in a cell, sort and pull columns, IMPORT and EXPORT; move and close the window |
| File managers | Display All Duplicated Files: choose, Delete, merge; Display All Missing Files: Relocate, Auto Relocate, the menu of a row |
| Information window, Palette | Summary: type a title; a long location with the bar below; reload the tags. Palette: assign a playlist by click and by dragging, drop tracks on it |
| Stars in the Information window | The page Info: give a track stars, take them away, and the same for several tracks | loose shapes in C |
| Scrolling | With a wheel and with a touchpad: the list of tracks sideways too, the tree, Preferences, a long menu list; drag the bars, press beside their handle; the arrow keys keep the chosen track in view | scrolling lists in C |
| Menus | All menus with the mouse; one that has no room at the edge of the screen; a menu in a menu; Escape; the colours of a track, by a click in the column Color | menus in C |
| Foot of the window while something runs | Analyse or export: the text, and "Stop Analyzing" or "Stop Exporting" | footer in C |
| Input methods | Type accents, and Chinese or Japanese if installed, in a search field, on Wayland | fields in C |
| Files from the file manager | Drop music files on the browser | SDL windows |
| USB stick in a player | CDJ-3000X: playlists, cues, waveforms, keys, history. Later | export in C |

## Works

| What | When |
|---|---|
| Level meters of the channels, with music | 2026-12-28 |
| Master level meter in the top row, with music | 2026-12-28 |
| REC makes a recording, and it shows in Recordings | 2026-12-28 |
| USB sticks: found and ejected | 2026 |
| Playing with SDL windows, a second track, dragging the waveform | 2026 |
