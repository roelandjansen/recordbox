// All colours and sizes that more than one part of the app uses. Included more than once, so without #pragma once:
// theme.h makes C names of them (THEME_BG), and app/build.rs Rust ones (theme::BG), with the comment above each. So
// each entry is one line. Where a colour comes from is in docs/theme.md.
//
// COLOR(name, dark appearance, light appearance)
// FIXED(name, the same in both)
// GRAYS(last, light): dark greys up to `last` turn into `light`, for what has no colour here
// SIZE(name, points)

#ifndef COLOR
#define COLOR(name, dark, light)
#endif
#ifndef FIXED
#define FIXED(name, rgb)
#endif
#ifndef GRAYS
#define GRAYS(last, light)
#endif
#ifndef SIZE
#define SIZE(name, points)
#endif

//
// Backgrounds
//

// Panels.
COLOR(BG, 0x000000, 0xffffff)
// Even rows of lists.
COLOR(BG1, 0x0f0f0f, 0xffffff)
// Items, odd rows, panes, windows.
COLOR(BG2, 0x1e1e1e, 0xf0f0f0)
// The header bar: mode, layout, clock.
COLOR(HEADER, 0x0f0f0f, 0xf0f0f0)
// Text fields of the browser.
COLOR(FIELD, 0x000000, 0xe1e1e1)
// Other text fields, and the track of scroll bars.
COLOR(EXTREME, 0x000000, 0xe1e1e1)
// A slot of the sampler.
COLOR(SLOT, 0x000000, 0xffffff)
// Behind the waveforms.
COLOR(WAVE_BG, 0x000000, 0x000000)
// The strip with the zoom buttons over the waveform.
COLOR(ZOOM_BG, 0x000000, 0xffffff)

//
// Texts and signs
//

// Texts and signs. White in the dark appearance only.
COLOR(WHITE, 0xffffff, 0x000000)
// Longer texts.
COLOR(TEXT, 0xf0f0f0, 0x000000)
// Texts that matter less.
COLOR(DIM, 0x969696, 0x000000)
// Captions, such as "BPM".
COLOR(DIM2, 0xaaaaaa, 0x9b9b9b)
// What cannot be used now.
COLOR(OFF, 0x646464, 0x646464)
// White that stays white, on blue and on coloured pads.
COLOR(ON_ACCENT, 0xffffff, 0xffffff)
// Categories and tabs of Preferences that are not selected.
COLOR(PREF_CAT, 0xaaaaaa, 0x000000)
// Labels of the information window.
COLOR(INFO_LBL, 0xaaaaaa, 0x000000)
// Icons of the tree.
COLOR(TREE_ICON, 0xa0a0a0, 0x000000)

//
// Controls
//

// The blue of what is on or selected.
COLOR(BLUE, 0x1473eb, 0x1473eb)
// The face of a button that is off.
COLOR(BTN, 0x282828, 0xc8c8c8)
// Frames, handles of scroll bars, filter buttons.
COLOR(SCROLL, 0x323232, 0xc8c8c8)
// The handle of a scroll bar, and the face of egui's plain buttons.
COLOR(THUMB, 0x282828, 0x969696)
// An item of a menu or list under the mouse.
COLOR(HOVER, 0x3a3a3a, 0xffffff)
// An item of a menu whose own menu is open beside it.
COLOR(MENU_OPEN, 0x2d2d2d, 0xdcdcdc)
// The outline of windows.
COLOR(WIN_EDGE, 0x3a3a3a, 0xbebebe)
// Lines between parts of a card, and its scroll bar.
COLOR(SEP, 0x323232, 0xbebebe)
// Switches and radio buttons that are off, the outline of check boxes.
COLOR(GREY, 0x969696, 0x000000)
// The arrow of a drop-down list.
COLOR(ARROW, 0x878787, 0x000000)
// The arrow of one that cannot be used.
COLOR(ARROW_OFF, 0x4a4a4a, 0xc8c8c8)
// The arrow of one that does nothing.
COLOR(ARROW_DIM, 0x2e2e2e, 0xbebebe)
// The track of a slider.
COLOR(TRACK, 0x0f0f0f, 0xffffff)
// The outline of a dialog's button, and then its face from top to bottom: as it is, under the mouse, pressed.
COLOR(BUTTON_EDGE, 0x000000, 0xffffff)
COLOR(BUTTON_TOP, 0x242427, 0xc8c8c8)
COLOR(BUTTON_BOTTOM, 0x1a1a1c, 0xffffff)
COLOR(BUTTON_TOP_OVER, 0x2e2e32, 0xbebebe)
COLOR(BUTTON_BOTTOM_OVER, 0x232326, 0xc8c8c8)
COLOR(BUTTON_TOP_DOWN, 0x161618, 0xffffff)
COLOR(BUTTON_BOTTOM_DOWN, 0x1c1c1e, 0xf0f0f0)
// The light line along the top of that button.
COLOR(BUTTON_SHINE, 0x323335, 0xbebebe)
// The box around the "?" of a heading.
COLOR(HINT, 0x646464, 0x000000)
// Around what the keyboard is for.
COLOR(FOCUS_RING, 0x3c8cff, 0x1473eb)
// The cursor of text fields.
COLOR(CARET, 0xc0deff, 0x00537d)

//
// Lists and dragging
//

// The selected row.
COLOR(ROW_SEL, 0x294c6a, 0x294c6a)
// The row under the mouse, over its own colour.
COLOR(ROW_HOVER, 0x232323, 0xe6e6e6)
// A lit tile of the browser.
COLOR(TILE_ON, 0x1473eb, 0x1473eb)
// Where something can be dropped.
COLOR(DROP_WASH, 0x1473eb, 0x1473eb)
// Under the label of what is dragged.
COLOR(SHADOW, 0x000000, 0x000000)
// Where a column will be, or how wide.
COLOR(GUIDE, 0x1473eb, 0x1473eb)
// The bubble with a value: its face, outline and text.
COLOR(READOUT_BG, 0x242424, 0xffffff)
COLOR(READOUT_EDGE, 0x4a4a4a, 0xa0a0a0)
COLOR(READOUT_TX, 0xffffff, 0x000000)

//
// Decks
//

// The beat that plays now.
COLOR(BEAT_BLUE, 0x007de1, 0x007de1)
FIXED(CUE_ORANGE, 0xffb937)
FIXED(PLAY_GREEN, 0x2dd728)
FIXED(CUE_MARK, 0xf8a030)
FIXED(LOOP, 0xff8205)
FIXED(BAR_RED, 0xff0000)
FIXED(CAUTION_BG, 0x571718)
FIXED(CAUTION_TX, 0xe04848)
FIXED(WAVE_LOW, 0x0055e1)
FIXED(WAVE_MID, 0xffa202)
FIXED(WAVE_HIGH, 0xf4ead5)

//
// Greys that have no name here
//

GRAYS(0x1b, 0xffffff)
GRAYS(0x23, 0xf0f0f0)
GRAYS(0x2d, 0xc8c8c8)
GRAYS(0x3f, 0xbebebe)
GRAYS(0x4f, 0xc8c8c8)
GRAYS(0x5c, 0x787878)
GRAYS(0x6e, 0x000000)
GRAYS(0x79, 0x787878)
GRAYS(0xa4, 0x000000)
GRAYS(0xb8, 0x9b9b9b)
GRAYS(0xd4, 0x323232)
GRAYS(0xff, 0x000000)

//
// Sizes
//

SIZE(TEXT_SMALL, 10.0)
SIZE(TEXT_BODY, 12.0)
SIZE(TEXT_HEADING, 16.0)
// The same in Preferences and dialogs.
SIZE(DIALOG_TEXT_SMALL, 11.0)
SIZE(DIALOG_TEXT_BODY, 13.0)
SIZE(DIALOG_TEXT_HEADING, 17.0)
// Between controls, across and down.
SIZE(GAP_X, 6.0)
SIZE(GAP_Y, 4.0)
// Around the text of a button.
SIZE(BUTTON_PAD_X, 8.0)
SIZE(BUTTON_PAD_Y, 3.0)
SIZE(DIALOG_BUTTON_PAD_X, 6.5)
SIZE(DIALOG_BUTTON_PAD_Y, 2.0)
// How wide a scroll bar is.
SIZE(SCROLL_BAR, 8.0)
SIZE(DIALOG_SCROLL_BAR, 6.0)
// Between the edge of a dialog and what is in it, and how round its corners are.
SIZE(DIALOG_MARGIN, 16.0)
SIZE(DIALOG_RADIUS, 4.0)
// A row with a switch, radio button or check box in Preferences.
SIZE(ROW_H, 19.0)
// A card of Preferences without a scroll bar.
SIZE(CARD_W, 628.0)

#undef COLOR
#undef FIXED
#undef GRAYS
#undef SIZE
