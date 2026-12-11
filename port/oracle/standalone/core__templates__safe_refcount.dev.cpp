// Standalone C++ oracle for core/templates/safe_refcount, DEV_ENABLED build variant:
// SafeRefCount::unref()/unrefval() call _check_unref_safety(), which CRASH_COND_MSGs
// when the count is already zero. The crash is recorded in a forked child (records
// before the trap + terminating signal), as in core__error__error_macros.dev.cpp.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/safe_refcount
// oracle: defines -DDEV_ENABLED

#include "port_oracle_sa.h"

#include "core/error/error_macros.h"
#include "core/templates/safe_refcount.h"

#include <sys/wait.h>
#include <unistd.h>

using namespace PortOracleSA;

static std::vector<Val> calls;
static int child_fd = -1; // in a forked child: where to send the records before the trap

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_flush_stdout() {
	calls.push_back(enc_string("flush"));
	if (child_fd >= 0) {
		std::string s = enc_list(calls).json;
		(void)!write(child_fd, s.data(), s.size());
		close(child_fd);
	}
}

// Runs p_f in a child; returns [records before the trap, terminating signal or -1].
static Val in_child(void (*p_f)()) {
	int fds[2];
	if (pipe(fds) != 0) {
		abort();
	}
	pid_t pid = fork();
	if (pid == 0) {
		close(fds[0]);
		calls.clear();
		child_fd = fds[1];
		p_f();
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

static void f_unref_zero() {
	SafeRefCount rc;
	rc.unref();
}
static void f_unrefval_zero() {
	SafeRefCount rc;
	rc.init(0);
	rc.unrefval();
}

int main() {
	const char *U = "core/templates/safe_refcount";
	// Non-zero counts pass the check silently.
	SafeRefCount rc;
	rc.init(2);
	const bool u1 = rc.unref();
	const uint32_t u2 = rc.unrefval();
	write(U, "dev_unref_ok", enc_list({ enc_bool(u1), enc_uint(u2), enc_uint(rc.get()), enc_list(calls) }));
	write(U, "dev_unref_zero", in_child(f_unref_zero));
	write(U, "dev_unrefval_zero", in_child(f_unrefval_zero));
	return 0;
}
