// The MIDI window and its table and lists, and the windows of duplicated and missing files. Its argument is a font.

#include "../ui/managers.h"
#include "../ui/midi.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

#define T(s) { s, sizeof(s) - 1 }

static const float WIDTHS[MIDI_COLUMNS] = { 200, 100, 100, 150, 100, 200 };

static struct panel new_panel(float x, float y, bool light)
{
	s = (struct seen){ .click = { x, y } };
	return (struct panel){ .text = text, .scale = 1.25f, .light = light, .families = { family, family, family, family },
		.host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

static void window(void)
{
	const struct rect r = { 10, 20, 10 + MIDI_WIDTH, 20 + MIDI_HEIGHT };
	const struct fx_text tabs[] = { T("DECK"), T("BROWSE"), T("MIXER") };
	struct midi_window w = { .device = T("DDJ-400"), .note = T("DDJ-400: it may not respond."), .tabs = tabs, .tab_count = 3, .tab = 1, .live = true,
		.has_device = true, .has_row = true, .tips = true };
	const struct point at[] = { { 0, 0 }, { 100, 50 }, { 900, 50 }, { 50, 575 }, { 200, 575 }, { 350, 575 }, { 500, 575 }, { 700, 575 }, { 900, 575 }, { 20, 85 } };

	for (uint32_t i = 0; i < 10; i++) {
		struct panel p = new_panel(i ? 10 + at[i].x : 0, 20 + at[i].y, false);

		CHECK(midi_window_show(&p, r, &w) == i);
		CHECK(s.controls == 11 && strstr(s.written, "DDJ-400|") && strstr(s.written, "BROWSE|"));
		check_panel(&p, r, PANEL_LETTERS);
	}
	w.has_row = false;
	for (uint32_t i = 1; i < 10; i++) {
		struct panel p = new_panel(10 + at[i].x, 20 + at[i].y, false);

		CHECK(midi_window_show(&p, r, &w) == (i == MIDI_DUPLICATE || i == MIDI_DELETE ? MIDI_NOTHING : i));
		check_panel(&p, r, PANEL_LETTERS);
	}
	w.live = false;
	for (uint32_t i = 1; i < 10; i++) {
		struct panel p = new_panel(10 + at[i].x, 20 + at[i].y, false);

		CHECK(midi_window_show(&p, r, &w) == (i == MIDI_TAB ? i : MIDI_NOTHING));
		check_panel(&p, r, PANEL_LETTERS);
	}
}

static void table(void)
{
	const struct rect all = { 0, 0, MIDI_WIDTH, MIDI_HEIGHT }, r = midi_heads_place(all), place = midi_rows_place(all);
	const struct rect body = { place.x0, place.y0, place.x1, place.y0 + 21 * MIDI_ROW_HEIGHT };
	struct midi_heads h = { .sorted = 2, .live = true };
	struct midi_row rows[21] = { 0 };
	struct midi_rows t = { rows, 21, { 0 }, true };

	CHECK(r.y1 == place.y0 && place.y1 < all.y1 && r.x0 == place.x0);
	memcpy(h.widths, WIDTHS, sizeof(WIDTHS));
	memcpy(t.widths, WIDTHS, sizeof(WIDTHS));
	for (uint32_t i = 0; i < MIDI_COLUMNS; i++) {
		const struct rect cell = midi_cell(r, WIDTHS, i);
		struct panel p = new_panel((cell.x0 + cell.x1) / 2, r.y0 + 5, false);
		const struct midi_heads_done done = midi_heads_show(&p, r, &h);

		CHECK(done.what == MIDI_HEADS_SORT && done.column == i);
		CHECK(!strcmp(s.written, "Function|Deck|MIDI IN|Type|MIDI OUT|Comment|"));
		check_panel(&p, r, PANEL_LETTERS);
	}
	h.live = false;

	struct panel p = new_panel(r.x0 + 20, r.y0 + 5, false);

	CHECK(midi_heads_show(&p, r, &h).what == MIDI_HEADS_NOTHING);
	check_panel(&p, r, PANEL_LETTERS);

	// As many as there is room for, all different, are not too much for a panel.
	for (uint32_t i = 0; i < 21; i++)
		rows[i] = (struct midi_row){ i + 40, { T("PlayPause"), T("1"), T("900B"), T("Button"), T("900B"), T("Play") }, { false, i % 2, false, true }, i == 3,
			i == 5 ? MIDI_COMMENT + 1 : 0 };
	for (uint32_t i = 0; i < 21; i += 5)
		for (uint32_t n = 0; n < MIDI_COLUMNS; n++) {
			const struct rect cell = midi_cell(body, WIDTHS, n);

			p = new_panel((cell.x0 + cell.x1) / 2, body.y0 + MIDI_ROW_HEIGHT * (float)i + 10, false);

			const struct midi_rows_done done = midi_rows_show(&p, body, &t);
			const bool reacts = n > 0 && !(n == MIDI_DECK && !(i % 2)) && !(i == 5 && n == MIDI_COMMENT);

			CHECK(done.row == i + 1 && done.column == (reacts ? n : MIDI_COLUMNS));
			check_panel(&p, body, PANEL_LETTERS);
		}
	t.live = false;
	p = new_panel(body.x0 + 20, body.y0 + 10, false);
	CHECK(midi_rows_show(&p, body, &t).row == 0);
	check_panel(&p, body, PANEL_LETTERS);
}

static void lists(void)
{
	const struct midi_item items[] = { { T("Deck"), true, false, false }, { T("Play"), false, true, false }, { T("(none)"), false, false, true } };
	const struct rect r = { 0, 0, 190, 3 * MIDI_ROW_HEIGHT };

	for (uint32_t i = 0; i < 3; i++) {
		struct panel p = new_panel(20, MIDI_ROW_HEIGHT * (float)i + 5, false);

		CHECK(midi_items_show(&p, r, items, 3) == (i < 2 ? i + 1 : 0) && !strcmp(s.written, "Deck|Play|(none)|"));
		check_panel(&p, r, PANEL_LETTERS);
	}
}

static void duplicates(void)
{
	const struct rect r = { 5, 5, 835, 605 };
	const struct point at[] = { { 0, 0 }, { 60, 580 }, { 200, 580 }, { 780, 580 } };

	for (uint32_t chosen = 0; chosen < 3; chosen++)
		for (uint32_t i = 0; i < 4; i++) {
			const struct duplicates d = { chosen + 1, chosen, false };
			struct panel p = new_panel(at[i].x, at[i].y, i % 2);
			const bool can = i == 0 || i == 3 || chosen >= i;

			CHECK(duplicates_show(&p, r, &d) == (can ? (enum duplicates_done)i : DUPLICATES_NOTHING));
			CHECK(!strncmp(s.written, chosen ? chosen > 1 ? "3 Tracks|" : "2 Tracks|" : "1 Track|", 8));
			check_panel(&p, r, PANEL_LETTERS);
		}
	for (int chosen = 0; chosen < 2; chosen++) {
		struct panel p = new_panel(5 + 415 + 50, 605 - 60, false);

		CHECK(duplicates_merge_show(&p, r, chosen) == (chosen ? DUPLICATES_MERGE : DUPLICATES_NOTHING));
		check_panel(&p, r, PANEL_LETTERS);
		p = new_panel(5 + 415 - 50, 605 - 60, false);
		CHECK(duplicates_merge_show(&p, r, chosen) == DUPLICATES_CANCEL);
		check_panel(&p, r, PANEL_LETTERS);
	}

	const struct rect a = duplicates_list(r, false), b = duplicates_list(r, true);
	const struct fx_text names[] = { T(""), T("Track Title"), T("Location") };
	const float widths[] = { 20, 200, 600 };
	const struct rect heads = { 0, 0, 820, 22 };
	struct panel p = new_panel(0, 0, false);

	CHECK(a.x0 == b.x0 && a.y0 < b.y0 && a.y1 == b.y1 && a.y1 < r.y1);
	duplicates_heads_show(&p, heads, names, widths, 3);
	CHECK(!strcmp(s.written, "Track Title|Location|"));
	check_panel(&p, heads, PANEL_LETTERS);

	p = new_panel(0, 0, false);

	const struct paint paint = panel_paint(&p);

	duplicates_path(&paint, (struct point){ 20, 20 }, false);
	check_panel(&p, (struct rect){ 15, 12, 25, 28 }, PANEL_COLORS);
}

static void missing(void)
{
	const struct rect r = { 0, 0, MISSING_WIDTH, MISSING_HEIGHT };
	const float x[] = { 0, 60, 190, 310, 530 };

	for (int can = 0; can < 2; can++)
		for (uint32_t i = 0; i < 5; i++) {
			const struct missing m = { (uint32_t)can, !can, can, can };
			struct panel p = new_panel(x[i], i ? 500 : 0, i % 2);

			CHECK(missing_show(&p, r, &m) == (can || i == 4 ? (enum missing_done)i : MISSING_NOTHING));
			CHECK(!strncmp(s.written, can ? "1 Track|" : "0 Tracks|Searching…|", can ? 8 : 20));
			check_panel(&p, r, PANEL_LETTERS);
		}

	struct missing_track tracks[20];
	const struct rect list = missing_list(r), rows = { 0, 0, 900, 20 * MISSING_ROW_HEIGHT }, heads = { 0, 0, 900, MISSING_HEAD_HEIGHT };

	CHECK(list.x0 > r.x0 && list.y1 < r.y1);
	for (uint32_t i = 0; i < 20; i++)
		tracks[i] = (struct missing_track){ 100 + i, T("A title"), T("An artist"), T(""), T("/music/a/long/way/down.mp3"), i % 3 == 0 };

	struct panel p = new_panel(0, 0, false);

	CHECK(missing_width(&p, tracks, 20) > 3 * 120 + 100 && missing_width(&p, tracks, 0) == 3 * 120 + 16);
	missing_heads_show(&p, heads);
	CHECK(!strcmp(s.written, "Track Title|artist|album|location|"));
	check_panel(&p, heads, PANEL_LETTERS);
	for (uint32_t i = 0; i < 20; i++) {
		p = new_panel(300, MISSING_ROW_HEIGHT * (float)i + 5, true);
		CHECK(missing_rows_show(&p, rows, tracks, 20) == i + 1);
		check_panel(&p, rows, PANEL_LETTERS);
	}
}

int main(int argc, char **argv)
{
	uint8_t *font = argc > 1 ? read_file(argv[1]) : NULL;

	if (!font) {
		printf("usage: test_midi FONT\n");
		return 1;
	}
	text = text_new();
	family = text_add_family(text, &(struct text_face){ .data = font, .scale = 1 }, 1);
	window();
	table();
	lists();
	duplicates();
	missing();
	text_free(text);
	free(font);
	printf("%s\n", failures ? "FAILED" : "midi: all ok");
	return failures > 0;
}
