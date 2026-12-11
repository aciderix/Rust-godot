// Standalone C++ oracle for core/os/semaphore (THREADS_ENABLED, DEBUG_ENABLED).
// Run: python3 port/oracle/run.py --cpp-standalone core/os/semaphore
//
// The count (post / try_wait, uint32_t wrap-around), wait() returning once posted, and the
// DEBUG_ENABLED destructor with a thread still waiting (in a forked child: the destructor
// warns and leaks the condition variable; the child then exits, the waiter still blocked).

#include "port_oracle_sa.h"

#include "core/os/semaphore.h"

#include <sys/wait.h>
#include <unistd.h>

#include <atomic>
#include <chrono>
#include <thread>

using namespace PortOracleSA;

static const char *U = "core/os/semaphore";

static std::vector<Val> calls;

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_flush_stdout() {
	calls.push_back(enc_string("flush"));
}

static Val take_calls() {
	Val v = enc_list(calls);
	calls.clear();
	return v;
}

// Rows [step, result].
static Val counting() {
	Semaphore s;
	std::vector<Val> rows;
	auto row = [&](const char *p_step, bool p_r) {
		rows.push_back(enc_list({ enc_string(p_step), enc_bool(p_r) }));
	};
	row("try_wait (initially locked)", s.try_wait());
	s.post();
	row("post(); try_wait", s.try_wait());
	row("try_wait", s.try_wait());
	s.post(3);
	row("post(3); try_wait", s.try_wait());
	row("try_wait", s.try_wait());
	row("try_wait", s.try_wait());
	row("try_wait", s.try_wait());
	s.post(0);
	row("post(0); try_wait", s.try_wait());
	s.post(UINT32_MAX);
	s.post(2);
	row("post(UINT32_MAX); post(2); try_wait (the count wraps to 1)", s.try_wait());
	row("try_wait", s.try_wait());
	s.post(2);
	s.wait();
	row("post(2); wait(); try_wait", s.try_wait());
	row("try_wait", s.try_wait());
	return enc_list({ enc_list(rows), take_calls() });
}

// Two threads wait; post(2) releases both: [both returned, count left, errors].
static Val threads() {
	Semaphore s;
	std::atomic<int> done = 0;
	std::thread a([&] { s.wait(); done++; });
	std::thread b([&] { s.wait(); done++; });
	std::this_thread::sleep_for(std::chrono::milliseconds(50));
	s.post(2);
	a.join();
	b.join();
	return enc_list({ enc_int(done.load()), enc_bool(s.try_wait()), take_calls() });
}

static int child_fd = -1;
static Semaphore *sem = nullptr;

static void f_destroy_with_awaiter() {
	sem = new Semaphore;
	std::atomic<bool> started = false;
	std::thread t([&started] {
		started = true;
		sem->wait();
	});
	t.detach();
	while (!started) {
		std::this_thread::sleep_for(std::chrono::milliseconds(1));
	}
	std::this_thread::sleep_for(std::chrono::milliseconds(200)); // inside wait() by now
	sem->~Semaphore();
	std::string json = take_calls().json;
	(void)!::write(child_fd, json.data(), json.size());
	close(child_fd);
}

// [records, terminating signal or -1].
static Val in_child(void (*p_f)()) {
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
	write(U, "counting", counting());
	write(U, "threads", threads());
	{
		Semaphore s;
		s.post();
		s.wait();
	}
	write(U, "destroy_without_awaiter", take_calls());
	write(U, "destroy_with_awaiter", in_child(f_destroy_with_awaiter));
	return 0;
}
