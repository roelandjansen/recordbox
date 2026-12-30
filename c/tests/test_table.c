// The lists of the browser: columns, names, rows, and what the mouse does. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/table.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct panel new_panel(float x, float y)
{
	s = (struct seen){ .click = { x, y } };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

#define T(s) { s, sizeof(s) - 1 }
#define COLUMNS 7

static const enum table_kind kinds[] = { TABLE_AUTOMIX, TABLE_SAMPLES, TABLE_SOURCE, TABLE_FILES, TABLE_DEVICE };

static void test_columns(void)
{
	struct table_column c[TABLE_COLUMNS];

	for (size_t k = 0; k < sizeof(kinds) / sizeof(*kinds); k++) {
		for (float width = 100; width < 2000; width += 37) {
			const uint32_t count = table_columns(kinds[k], width, c);
			float all = 0;

			CHECK(count >= 4 && count <= TABLE_COLUMNS);
			for (uint32_t i = 0; i < count; i++) {
				CHECK(c[i].width >= 20);
				all += c[i].width;
			}
			// They fit if there is room for them.
			CHECK(width < 920 || all <= width);
		}
	}
}

static void test_head(void)
{
	struct table_column c[TABLE_COLUMNS];
	const struct rect r = { 10, 20, 710, 320 };
	const struct rect place = table_place(r);
	struct table_head t = { .title = T("Sampler (0 Tracks)"), .columns = c, .empty = T("Nothing here") };
	struct panel p = new_panel(0, 0);

	CHECK(fabsf(place.y0 - 64.5f) < 0.01f && fabsf(place.x0 - 10) < 0.01f && fabsf(place.x1 - 710) < 0.01f && fabsf(place.y1 - 320) < 0.01f);
	t.column_count = table_columns(TABLE_SAMPLES, 700, c);
	table_head_show(&p, r, &t);
	check_panel(&p, r, PANEL_LETTERS);
	CHECK(strcmp(s.written, "Sampler (0 Tracks)|#|Track Title|BPM|Time|Location|Nothing here|") == 0);
	CHECK(s.controls == 0);
	// Without columns only the title, which leaves room for a button.
	t = (struct table_head){ .title = T("The name of a playlist in another program that is rather long"), .note = T("Available Space 1.0 GB"), .room = 380 };
	p = new_panel(0, 0);
	table_head_show(&p, r, &t);
	check_panel(&p, r, PANEL_LETTERS);
	CHECK(strncmp(s.written, "Available Space 1.0 GB|", 23) == 0 && strstr(s.written, "…|") && !strstr(s.written, "long"));
}

static void test_rows(void)
{
	static struct table_row rows[100];
	static struct fx_text cells[100 * COLUMNS];
	const struct fx_text some[2 * COLUMNS] = {
		T("7"), T(""), T("A title"), T("Somebody"), T("128.00"), T("03:20"), T("Am"),
		T("8"), T(""), T("A title that is much too long for the room that it has in such a pane"), T(""), T("128.00"), T(""), T(""),
	};
	struct table_column c[TABLE_COLUMNS];
	struct table_rows t = { rows, 2, some, c, 0, 1, false, 15, PANEL_FONT, 10.5f };
	const struct rect r = { 10, 20, 410, 320 };
	const struct rect all = { 10, 20, 410, 1520 };
	struct panel p = new_panel(20, 40);

	t.column_count = table_columns(TABLE_AUTOMIX, 400, c);
	CHECK(t.column_count == COLUMNS);
	rows[0] = (struct table_row){ .number = 7 };
	rows[1] = (struct table_row){ .number = 8, .sign = TABLE_DECK_2_PLAYS, .selected = true };
	table_rows_show(&p, r, &t);
	CHECK(s.controls == 2);
	CHECK(strncmp(s.written, "7|A title|Somebody|128.00|03:20|Am|8|2|A title that", 51) == 0);
	CHECK(strstr(s.written, "…|128.00|") && !strstr(s.written, "pane"));
	check_panel(&p, r, PANEL_LETTERS);
	// Many need no more parts than two, with each of the signs.
	for (uint32_t i = 0; i < 100; i++) {
		rows[i] = (struct table_row){ .number = i + 1, .sign = i % (TABLE_TICK + 1), .selected = i % 2, .missing = i % 5 == 0 };
		cells[i * COLUMNS + 2] = (struct fx_text)T("A");
		cells[i * COLUMNS + 6] = (struct fx_text)T("C");
	}
	t.cells = cells;
	t.count = 100;
	p = new_panel(0, 0);
	table_rows_show(&p, all, &t);
	CHECK(p.part_count <= 2);
	CHECK(s.controls == 100);
	check_panel(&p, all, PANEL_LETTERS);
	// Without signs.
	t.sign_column = UINT32_MAX;
	p = new_panel(0, 0);
	table_rows_show(&p, all, &t);
	CHECK(strncmp(s.written, "A|C|A|C|", 8) == 0);
	check_panel(&p, all, PANEL_LETTERS);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_table: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_columns();
	test_head();
	test_rows();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "table: all ok");
	return failures ? 1 : 0;
}
