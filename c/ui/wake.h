#pragma once

#include <stdbool.h>
#include <stdint.h>

//
// When the next picture of a window is due, so that nothing is drawn while nothing changes. The rules are those of egui
// 0.31, see app/THIRD-PARTY-NOTICES.md. Times are in seconds.
//

struct wake {
	double wait;			// from when it was asked until the next picture; infinite: none is needed
	bool again;			// and one after that, as some things follow a picture later
	bool at_once;			// this picture was asked for without a wait
};

// Of a new window: the first picture, and one more.
struct wake wake_new(void);

// A picture begins. Returns true if the next one is due at once.
bool wake_begin(struct wake *w);

// Asks for a picture after that time; 0: at once. `picture`: how long one takes. Returns true if that is sooner than
// was known, and so has to be told to who waits.
bool wake_ask(struct wake *w, double after, double picture);

//
// How far something is on its way between not there, 0, and there, 1.
//

struct wake_way {
	double time;
	float at;
	bool known;
};

// It goes to where `there` says and takes `takes` all the way. `steady`: how long this picture takes. Gives the eased place.
float wake_go(struct wake_way *w, bool there, double time, float steady, float takes);

// Another picture is needed for it.
bool wake_going(const struct wake_way *w);
