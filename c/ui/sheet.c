#include "sheet.h"

#include "theme.h"

void sheet_show(const struct paint *p, struct rect r, enum sheet_kind kind, float radius, struct color ground, bool light)
{
	const struct point move = kind == SHEET_DIALOG ? (struct point){ 10, 20 } : (struct point){ 6, 10 };
	const struct color shadow = { 0, 0, 0, light ? 25 : 96 };

	paint_shadow(p, (struct rect){ r.x0 + move.x, r.y0 + move.y, r.x1 + move.x, r.y1 + move.y }, radius, kind == SHEET_DIALOG ? 15 : 8, shadow);
	paint_box(p, r, radius, ground, SHEET_EDGE, theme_color(THEME_WIN_EDGE, light));
}
