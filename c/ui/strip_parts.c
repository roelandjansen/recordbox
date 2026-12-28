#include "strip_parts.h"

#include "marks.h"
#include "strip.h"

struct point strip_place(const struct player_view *v, float x)
{
	return (struct point){ v->r.x0 + (x - 80) * ((v->r.x1 - v->r.x0) / 1220), v->r.y0 + 24 };
}

struct rect strip_box(const struct player_view *v, float x, float w)
{
	return player_around(strip_place(v, x), w, 20);
}

void strip_quantize_and_menu(struct player_view *v, bool quantize)
{
	struct point at = strip_place(v, 1259.5f);
	struct paint paint;

	player_toggle(v, STRIP_QUANTIZE, strip_box(v, 1222.5f, 33), quantize, "Q", "Quantize ON/OFF");
	at.y -= 0.5f;
	paint = player_sign(v, STRIP_MENU, player_around(at, 21, 21), player_color(v, THEME_BTN), "Show Menu items");
	mark_menu(&paint, at, 1.625f, player_color(v, THEME_WHITE));
}
