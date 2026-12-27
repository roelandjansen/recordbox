# Colours and sizes

All colours and sizes that more than one part of the app uses are in one list,
[`c/ui/theme_list.h`](../c/ui/theme_list.h), with their value in the dark and in the light appearance. C reads the list
through `c/ui/theme.h` (`THEME_BG`), and `app/build.rs` makes the Rust names of it (`theme::BG`). Colours that only one
panel uses are still in that panel, and move when the panel does.

A grey without a name is given as its dark value (`gy(0x1E1E1E)`, in C `theme_gray`). The `GRAYS` lines of the list say
what it becomes in the light appearance: what most entries of rekordbox's colour table with the nearest dark grey turn into.

## Where the colours come from

Dark values are measured on rekordbox 7.2.19. Light values are those of its colour table, for the entry named here.

| Name | From (D: dark, L: light) |
|---|---|
| `BG` | Panel background: id 0x03000008 (`PlayerPanelL::paint`, `BrowseBasicView::paint`, 83 users) D #000000 L #FFFFFF. |
| `PREF_CAT` | Preferences' category and tab labels (not selected): `PreferenceCategoryComponent::lookAndFeelChanged` 0x10136e690 sets 0x0300011A, L #000000 (D: recordbox's measured #AAAAAA; the table has #646464); selected labels are 0x03000119, white in both (ON_ACCENT). |
| `INFO_LBL` | Labels of the information window: `browse::InfoComponent::InfoComponent` sets 0x01000284, L #000000 (D: recordbox's #AAAAAA). |
| `HEADER` | The header bar (mode, layout, panel toggles, clock): 0x0300002D, the colour `MainComponent::paint` 0x100961ef0 sets last, D #0F0F0F L #F0F0F0. |
| `FIELD` | Text fields of the browser (search): 0x030000D4 (`browse::SearchFilter::SearchFilter`) L #E1E1E1; its Dark value is transparent over recordbox's black field. |
| `SLOT` | A sampler slot's face: 0x030000B1 (`SamplerControlComp::paint`) D #000000 L #FFFFFF. |
| `BG1` | Even list rows: 0x030000CA (`browse::ListViewer::paintRowBackground`) D #0F0F0F L #FFFFFF. |
| `BG2` | Item / odd row / pane background: 0x03000009 (242 users, Preferences items, browser panes) and 0x030000CB (odd list rows) D #1E1E1E L #F0F0F0. |
| `BTN` | Button face (off): 0x03000012 (`TrackListHeader`, `AttributeFilterList`, `AuthButton`) D #282828 L #C8C8C8. |
| `SCROLL` | Frames, scroll thumbs, filter buttons: 0x03000011 (`BrowseInfoView`, `BrowseMytagFilter`, `ResetColumnFilterButton`) D #323232 L #C8C8C8. |
| `OFF` | Dim / disabled text and glyphs: 0x03000021 ("Not Loaded.") D #646464 L #646464. |
| `DIM` | Secondary text: 0x01000284 (68 users) D #969696 L #000000. |
| `DIM2` | Captions ("BPM"): 0x030000A3 D #AAAAAA L #9B9B9B. |
| `TEXT` | Body text: 0x0300009D D #F0F0F0 L #000000. |
| `WHITE` | Text and glyphs: 0x0300000B (404 users) D #FFFFFF L #000000. |
| `ON_ACCENT` | White that stays white (on the accent blue, on coloured pads): 0x03000064 D/L #FFFFFF. |
| `BLUE` | The accent blue (0x03000015, 0x03000023, …: the same in both). |
| `ROW_SEL` | Selected row in rekordbox's browser (tree and track list), sampled from the references. Not themed: `ListViewer::paintRowBackground` fills selected rows with fixed constants. |
| `WAVE_BG` | Behind the waveforms: black in both appearances (`PlayerWaveView::paint` 0x100c8f978 fills `Colour(0, 0, 0)`; EXPORT's `PlayerPanelL::paint` 0x102282eb4 fills the waveform rectangle with `Colours::black`, the rest of the player is 0x03000008). |
| `ZOOM_BG` | The zoom buttons' strip over the waveform: 0x01000900 (`WaveViewArea::ZoomControlView::paint` 0x100c96f7c) D #000000 in recordbox (#0F0F0F in the table) L #FFFFFF. |
| `TREE_ICON` | rekordbox's tree glyph grey (skins: rgb 160): 0x03000025 (`BrowseTreeShortcut::createIcon`) D #A0A0A0 L #000000. |
| `HOVER` | Hovered item of egui's own widgets (menu and list items): `PopupMenu::highlightedBackground` 0x01000900, L #FFFFFF. |
| `MENU_OPEN` | Item of a menu whose own menu is open beside it; the values are those of egui. |
| `WIN_EDGE` | egui's window outline. L: no JUCE id; #BEBEBE, the table's light value for the #323232 frames (0x03000030). |
| `EXTREME` | egui's scroll bar track and text field: `ScrollBar::backgroundColourId` 0x01000300 (and the browser's search field 0x030000D4), L #E1E1E1. |
| `THUMB` | egui's scroll bar thumb and plain button face: `ScrollBar::thumbColourId` 0x01000400, L #969696. |
