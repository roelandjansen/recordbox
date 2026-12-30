#pragma once

#include "fx_parts.h"

//
// A row of the trees of the browser: playlists, devices, histories, folders, samples and so on.
//

#define TREE_ROW 1			// the number of its control

enum tree_look {
	TREE_BRANCH,			// 20 further to the right for each level
	TREE_COLLECTION,		// of the genres, artists and so on in the collection
	TREE_COLUMN,			// of the view with a column for each level
};

enum tree_sign {
	TREE_NONE,
	TREE_NOTE,
	TREE_OPEN,			// only an arrow
	TREE_CLOSED,
	TREE_FOLDER_OPEN,
	TREE_FOLDER_CLOSED,
	TREE_LIST,
	TREE_SMART,			// it finds its tracks itself
	TREE_DEVICE,
	TREE_CUE_LIST,			// a button of the program is at its right
	TREE_ALL_SAMPLES,
	TREE_CAPTURE,
};

struct tree_row {
	enum tree_look look;
	enum tree_sign sign;
	float indent;
	struct fx_text name;
	int64_t count;			// of what is in it; below 0: none
	bool selected;
	bool drags;			// it can be dragged
};

void tree_row_show(struct panel *p, struct rect r, const struct tree_row *t);
