#include "slider.h"

#include <math.h>

#include "number.h"

static float radius(const struct slider *s)
{
	return (s->area.y1 - s->area.y0) / 2.5f;
}

double slider_nearest(const struct slider *s, double value)
{
	value = value > s->least ? value < s->most ? value : s->most : s->least;
	if (s->step > 0)
		value = s->least + round((value - s->least) / s->step) * s->step;
	return value;
}

float slider_place(const struct slider *s, double value)
{
	const float from = s->area.x0 + radius(s);
	const float to = s->area.x1 - radius(s);
	float t = 0;

	if (s->least == s->most)
		t = 0.5f;
	else if (value >= s->most)
		t = 1;
	else if (value > s->least)
		t = (float)((value - s->least) / (s->most - s->least));
	return (1 - t) * from + t * to;
}

static double exact_value(const struct slider *s, float x)
{
	const float from = s->area.x0 + radius(s);
	const float to = s->area.x1 - radius(s);
	const float t = (x - from) / (to - from);

	if (s->least == s->most || !(x > from))
		return s->least;
	if (x >= to)
		return s->most;
	return (1.0 - (double)t) * s->least + (double)t * s->most;
}

double slider_value(const struct slider *s, float x, float near)
{
	if (near <= 0)
		return exact_value(s, x);
	return number_simplest(exact_value(s, x - near), exact_value(s, x + near));
}

double slider_speed(const struct slider *s, double value)
{
	const float x = slider_place(s, value);

	return exact_value(s, x + 0.5f) - exact_value(s, x - 0.5f);
}

double slider_keys(const struct slider *s, double value, int times)
{
	if (s->step > 0)
		return value + times * s->step;
	// (Less than half a point, so that it is not the same value again.)
	return slider_value(s, slider_place(s, value) + (float)times, 0.49f);
}

void slider_draw(const struct paint *p, const struct slider *s, double value, const struct slider_look *look)
{
	const float y = (s->area.y0 + s->area.y1) / 2;
	const float half = fmaxf(look->rail_height / 2, 0);
	const struct face knob = control_face_now(&look->knob);

	paint_rect(p, (struct rect){ s->area.x0, y - half, s->area.x1, y + half }, look->rail_radius, look->rail);
	paint_disc(p, (struct point){ slider_place(s, value), y }, radius(s) + knob.grow, knob.fill, knob.edge_width, knob.edge);
}
