#define _GNU_SOURCE

#include "run.h"

#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <spawn.h>
#include <sys/wait.h>
#include <unistd.h>

// Takes what is there. False when there will be no more.
static bool take(int fd, struct buf *to)
{
	uint8_t part[4096];
	const ssize_t n = read(fd, part, sizeof(part));

	if (n > 0)
		buf_add(to, part, (size_t)n);
	return n > 0 || (n < 0 && errno == EINTR);
}

// Starts it with what it writes going to `ends`, or nowhere when that is -1. Returns an error number.
static int start(const char *const args[], const int ends[2], pid_t *pid)
{
	posix_spawn_file_actions_t files;
	posix_spawnattr_t how;
	sigset_t set;
	int e = posix_spawn_file_actions_init(&files);

	if (e)
		return e;
	e = posix_spawnattr_init(&how);
	if (e) {
		posix_spawn_file_actions_destroy(&files);
		return e;
	}
	// The app does not want to be ended by SIGPIPE; other programs rely on it.
	sigemptyset(&set);
	e = posix_spawnattr_setsigmask(&how, &set);
	sigaddset(&set, SIGPIPE);
	e = e ? e : posix_spawnattr_setsigdefault(&how, &set);
	e = e ? e : posix_spawnattr_setflags(&how, POSIX_SPAWN_SETSIGMASK | POSIX_SPAWN_SETSIGDEF);
	e = e ? e : posix_spawn_file_actions_addopen(&files, 0, "/dev/null", O_RDONLY, 0);
	for (int i = 0; i < 2 && !e; i++)
		e = ends[i] < 0 ? posix_spawn_file_actions_addopen(&files, i + 1, "/dev/null", O_WRONLY, 0) : posix_spawn_file_actions_adddup2(&files, ends[i], i + 1);
	// (It does not change the arguments.)
	e = e ? e : posix_spawnp(pid, args[0], &files, &how, (char *const *)(uintptr_t)args, environ);
	posix_spawnattr_destroy(&how);
	posix_spawn_file_actions_destroy(&files);
	return e;
}

int run_program(const char *const args[], struct buf *out, struct buf *error)
{
	struct buf *const to[2] = { out, error };
	struct pollfd from[2] = { { .fd = -1 }, { .fd = -1 } };
	int ends[2] = { -1, -1 };
	pid_t pid = -1;
	int status = 0;
	int e = 0;

	for (int i = 0; i < 2 && !e; i++) {
		int p[2];

		if (!to[i])
			continue;
		if (pipe2(p, O_CLOEXEC) != 0) {
			e = errno;
			break;
		}
		from[i] = (struct pollfd){ .fd = p[0], .events = POLLIN };
		ends[i] = p[1];
	}
	if (!e)
		e = start(args, ends, &pid);
	for (int i = 0; i < 2; i++) {
		if (ends[i] >= 0)
			close(ends[i]);
	}
	while (!e && (from[0].fd >= 0 || from[1].fd >= 0)) {
		if (poll(from, 2, -1) < 0) {
			if (errno == EINTR)
				continue;
			break;
		}
		for (int i = 0; i < 2; i++) {
			if (from[i].fd >= 0 && from[i].revents && !take(from[i].fd, to[i])) {
				close(from[i].fd);
				from[i].fd = -1;
			}
		}
	}
	for (int i = 0; i < 2; i++) {
		if (from[i].fd >= 0)
			close(from[i].fd);
	}
	while (!e && waitpid(pid, &status, 0) < 0) {
		if (errno != EINTR)
			e = errno;
	}
	if (e) {
		errno = e;
		return -1;
	}
	return WIFEXITED(status) ? WEXITSTATUS(status) : 128 + WTERMSIG(status);
}
