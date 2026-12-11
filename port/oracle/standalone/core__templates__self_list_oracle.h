// Shared helpers of the standalone oracles core__templates__self_list{,.dev}.cpp (not an
// oracle program itself): recorded errors and a forked child for traps.
#pragma once

#include "port_oracle_sa.h"

#include "core/templates/self_list.h"

#include <sys/wait.h>
#include <unistd.h>

using namespace PortOracleSA;

static const char *U = "core/templates/self_list";

static int child_fd = -1;
static inline void child_send(const Val &p_v) {
	(void)!::write(child_fd, p_v.json.data(), p_v.json.size());
	close(child_fd);
	child_fd = -1;
}

static std::vector<Val> calls;

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_flush_stdout() {
	calls.push_back(enc_string("flush"));
	if (child_fd >= 0) {
		child_send(enc_list(calls));
	}
}

static inline Val take_calls() {
	Val v = enc_list(calls);
	calls.clear();
	return v;
}

static inline Val in_child(void (*p_f)()) {
	int fds[2];
	if (pipe(fds) != 0) {
		abort();
	}
	fflush(stdout);
	pid_t pid = fork();
	if (pid == 0) {
		close(fds[0]);
		calls.clear();
		child_fd = fds[1];
		p_f();
		child_send(enc_list({ enc_string("returned") }));
		_exit(0);
	}
	close(fds[1]);
	std::string got;
	char buf[4096];
	ssize_t r;
	while ((r = read(fds[0], buf, sizeof(buf))) > 0) {
		got.append(buf, r);
	}
	close(fds[0]);
	int st = 0;
	waitpid(pid, &st, 0);
	return enc_list({ Val{ got.empty() ? "{\"t\":\"Array\",\"v\":[]}" : got }, enc_int(WIFSIGNALED(st) ? WTERMSIG(st) : -1) });
}
