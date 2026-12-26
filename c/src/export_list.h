#pragma once

#include <stdbool.h>
#include <stddef.h>

#include "buf.h"
#include "export.h"
#include "library.h"

//
// An export written down as a text file; c/README.md describes it.
//

struct export_list {
	struct export_request request;

	//
	// What the request points to
	//
	struct library texts;
	struct buf file;
	struct buf *files;
	size_t file_count;
	struct export_track *tracks;
	struct export_node *nodes;
	struct export_category *categories;
	uint32_t *remove;
	struct text device_name;
};

// Prints what is wrong to stderr. The list must be freed in any case.
bool export_list_read(struct export_list *list, const char *path);
void export_list_free(struct export_list *list);
