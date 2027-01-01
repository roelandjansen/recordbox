#include "wake.h"

#include <math.h>

struct wake wake_new(void)
{
	return (struct wake){ .wait = HUGE_VAL, .again = true };
}

bool wake_begin(struct wake *w)
{
	w->at_once = w->wait <= 0;
	w->wait = w->again ? 0 : HUGE_VAL;
	w->again = false;
	return w->wait <= 0;
}

bool wake_ask(struct wake *w, double after, double picture)
{
	double wait;

	if (after <= 0)
		w->again = true;
	// Rather a little early than a picture too late.
	wait = fmax(after - picture, 0);
	if (!(wait < w->wait))
		return false;
	w->wait = wait;
	return true;
}

static float ease_out(float x)
{
	const float left = 1 - x;

	return 1 - left * left * left;
}

float wake_go(struct wake_way *w, bool there, double time, float steady, float takes)
{
	if (!w->known) {
		*w = (struct wake_way){ .time = time - (double)steady, .at = there, .known = true };
	} else {
		const float passed = fminf((float)(time - w->time), steady);
		const float at = w->at + (there ? passed : -passed) / takes;

		w->at = isfinite(at) ? fminf(fmaxf(at, 0), 1) : (float)there;
		w->time = time;
	}
	return there ? ease_out(w->at) : 1 - ease_out(1 - w->at);
}

bool wake_going(const struct wake_way *w)
{
	return w->at > 0 && w->at < 1;
}
