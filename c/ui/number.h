#pragma once

#include <stdbool.h>
#include <stddef.h>

//
// A number in a field: its text, reading what was typed, and changing it by dragging the mouse. The rules are those of egui
// 0.31, see app/THIRD-PARTY-NOTICES.md, but that a comma is a decimal point as well.
//

#define NUMBER_TEXT 64

struct number {
	double least;
	double most;
	double speed;			// for each point that the mouse is dragged
	double pixel;			// of the screen, in points; the mouse is no more exact
	int decimals;			// always shown
	int most_decimals;		// shown when there are that many
};

// Without decimals. `pixel`: as above.
struct number number_whole(double least, double most, double pixel);

// Always with this many decimals; below 0: as many as are of use at that speed.
struct number number_with(double least, double most, double speed, int decimals, double pixel);

double number_inside(const struct number *n, double value);

// Returns its length.
size_t number_text(const struct number *n, double value, char text[NUMBER_TEXT]);

// Up or down by this many steps, with the arrow keys.
double number_step(const struct number *n, double value, int steps);

// What was typed, within the limits. False: it is no number.
bool number_read(const struct number *n, const char *s, size_t length, double *value);

// Dragging it with shift: ten times slower, with one more decimal.
void number_slow(struct number *n);

// The mouse was dragged this far; `exact` is where it is without rounding, and starts as the value.
double number_drag(const struct number *n, double *exact, float moved);

// The number between these two that has the fewest digits, and rather one that ends in 5.
double number_simplest(double least, double most);
