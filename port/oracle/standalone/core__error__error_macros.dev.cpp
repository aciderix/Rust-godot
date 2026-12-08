// Standalone C++ oracle for core/error/error_macros, DEV_ENABLED build variant:
// DEV_ASSERT / DEV_CHECK_ONCE are only defined with DEV_ENABLED (scons dev_build=yes).
// Also records how GENERATE_TRAP() terminates the process (signal number), via fork().
// Run: python3 port/oracle/run.py --cpp-standalone core/error/error_macros
// oracle: defines -DDEV_ENABLED

#include "port_oracle_sa.h"

#include "core/error/error_list.h"
#include "core/error/error_macros.h"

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
void _err_print_index_error(const char *p_function, const char *, int, int64_t p_index, int64_t p_size, const char *p_index_str, const char *p_size_str, const char *p_message, bool p_editor_notify, bool p_fatal) {
	calls.push_back(enc_list({ enc_string("index"), enc_string(p_function), enc_int(p_index), enc_int(p_size), enc_string(p_index_str), enc_string(p_size_str), enc_string(p_message), enc_bool(p_editor_notify), enc_bool(p_fatal) }));
}
void _err_flush_stdout() {
	calls.push_back(enc_string("flush"));
	if (child_fd >= 0) {
		std::string s = enc_list(calls).json;
		(void)!write(child_fd, s.data(), s.size());
		close(child_fd);
	}
}

static void f_dev_assert(int p_x) {
	DEV_ASSERT(p_x > 0);
	calls.push_back(enc_string("not returned"));
}
static void f_dev_check_once(int p_x) {
	DEV_CHECK_ONCE(p_x > 0);
	calls.push_back(enc_string("not returned"));
}
static void f_crash_now() { CRASH_NOW(); }
static void f_crash_index(int p_index, int p_size) { CRASH_BAD_INDEX(p_index, p_size); }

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

int main() {
	f_dev_assert(1);
	write("core/error/error_macros", "dev_assert_pass", enc_list(calls));
	calls.clear();
	// Fails twice, then passes: printed on the first failure only.
	f_dev_check_once(-1);
	f_dev_check_once(-2);
	f_dev_check_once(1);
	write("core/error/error_macros", "dev_check_once", enc_list(calls));
	calls.clear();
	write("core/error/error_macros", "dev_assert_fail", in_child([] { f_dev_assert(-1); }));
	write("core/error/error_macros", "crash_now", in_child(f_crash_now));
	write("core/error/error_macros", "crash_bad_index", in_child([] { f_crash_index(5, 2); }));
	return 0;
}
