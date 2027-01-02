#pragma once

#include <stdatomic.h>
#include <stddef.h>
#include <stdint.h>
#include <sys/types.h>

#include "buf.h"

//
// Files from the internet, over HTTPS only. The other side has to show a certificate that the system trusts. Through a
// proxy when https_proxy or HTTPS_PROXY names one. Needs OpenSSL. SIGPIPE has to be ignored.
//

struct download;

// Asks for a file. NULL on an error: `why` gets the reason, for people. When `stop` is not NULL, and becomes true, this and
// reading end early.
struct download *download_open(const char *url, const atomic_bool *stop, struct buf *why);

// How long the file is; 0 when that is not known
uint64_t download_size(const struct download *d);

// The next part of the file: how many bytes; 0 at its end, and -1 on an error, also when it stops before its end.
ssize_t download_read(struct download *d, void *out, size_t room, struct buf *why);

void download_close(struct download *d);
