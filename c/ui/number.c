#include "number.h"

#include <float.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define DIGITS 15

struct number number_whole(double least, double most, double pixel)
{
	return (struct number){ least, most, 0.25, pixel, 0, 0 };
}

struct number number_with(double least, double most, double speed, int decimals, double pixel)
{
	// A pixel of the mouse is the smallest step.
	const double wanted = ceil(log10(pixel / fabs(speed)));
	const int own = wanted > 0 ? wanted < 15 ? (int)wanted : 15 : 0;

	if (decimals >= 0)
		return (struct number){ least, most, speed, pixel, decimals, decimals };
	return (struct number){ least, most, speed, pixel, own, own + 2 };
}

double number_inside(const struct number *n, double value)
{
	return value > n->least ? value < n->most ? value : n->most : n->least;
}

static double with_decimals(double value, int decimals)
{
	char text[400];

	snprintf(text, sizeof(text), "%.*f", decimals, value);
	return strtod(text, NULL);
}

// As far as one can see.
static bool nearly(float a, float b)
{
	const float most = fmaxf(fabsf(a), fabsf(b));

	return a == b || most <= 16 * FLT_EPSILON || fabsf(a - b) / most <= 16 * FLT_EPSILON;
}

size_t number_text(const struct number *n, double value, char text[NUMBER_TEXT])
{
	int decimals = n->decimals;

	while (decimals < n->most_decimals && !nearly((float)with_decimals(value, decimals), (float)value))
		decimals++;
	snprintf(text, NUMBER_TEXT, "%.*f", decimals, value);
	return strlen(text);
}

double number_step(const struct number *n, double value, int steps)
{
	// Less would be rounded away.
	const double step = fmax(n->speed, pow(10.0, -n->decimals));

	return number_inside(n, with_decimals(value + step * steps, n->decimals));
}

bool number_read(const struct number *n, const char *s, size_t length, double *value)
{
	char text[NUMBER_TEXT];
	size_t count = 0;
	bool digit = false;
	char *end;
	double v;

	for (size_t i = 0; i < length; i++) {
		char c = s[i];

		if (c == ' ' || c == '\t')
			continue;
		if (c == ',')
			c = '.';
		if (!(c >= '0' && c <= '9') && !strchr("+-.", c))
			return false;
		if (count + 1 == sizeof(text))
			return false;
		digit |= c >= '0' && c <= '9';
		text[count++] = c;
	}
	text[count] = '\0';
	if (!digit)
		return false;
	v = strtod(text, &end);
	if (*end)
		return false;
	*value = number_inside(n, v);
	return true;
}

//
// Dragging
//

static void digits_of(double v, int digits[DIGITS])
{
	for (int i = 0; i < DIGITS; i++) {
		digits[i] = (int)v;
		v = (v - floor(v)) * 10.0;
	}
}

// The number between these two that has the fewest digits, and rather one that ends in 5.
static double simplest(double least, double most)
{
	const double low = log10(least);
	const double high = log10(most);
	const double unit = pow(10.0, floor(high));
	int from[DIGITS];
	int to[DIGITS];
	double v = 0;
	int i = 0;

	if (least == most)
		return least;
	if (least <= 0 && most >= 0)
		return 0;
	if (least < 0)
		return -simplest(-most, -least);
	if (floor(low) != floor(high))
		return pow(10.0, round((low + high) / 2.0));
	if (low == round(low))
		return least;
	if (high == round(high))
		return most;

	digits_of(least / unit, from);
	digits_of(most / unit, to);
	for (; i < DIGITS && from[i] == to[i]; i++)
		v += to[i] * pow(10.0, -i);
	if (i < DIGITS) {
		const int a = from[i] + 1;

		v += (a <= 5 && to[i] >= 5 ? 5 : (a + to[i]) / 2) * pow(10.0, -i);
	}
	return v * unit;
}

void number_slow(struct number *n)
{
	n->speed /= 10.0;
	if (n->decimals < n->most_decimals)
		n->decimals++;
}

double number_drag(const struct number *n, double *exact, float moved)
{
	const double near = n->speed * n->pixel;

	*exact += (double)moved * n->speed;
	return number_inside(n, with_decimals(simplest(*exact - near, *exact + near), n->decimals));
}
