// Standalone C++ oracle for core/os/safe_binary_mutex (THREADS_ENABLED, DEBUG_ENABLED, no
// DEV_ENABLED: the DEV_ASSERTs are compiled out).
// Run: python3 port/oracle/run.py --cpp-standalone core/os/safe_binary_mutex
//
// State rows are [step, this thread's unique_lock owns the mutex, another thread can take
// the mutex]: the recursive count, MutexLock<SafeBinaryMutex<Tag>> (temp_unlock /
// temp_relock / nesting), two threads, a second object of the same Tag (it shares the
// thread-local data, so it locks the first object's mutex), an unlock without lock (the
// uint32_t count wraps around), a thread ending while it holds the mutex (the unique_lock
// destructor releases it), and destructors.

#include "core__os__safe_binary_mutex_oracle.h"

#include <atomic>
#include <chrono>
#include <string>
#include <thread>

static std::vector<Val> rows;

static void row(const char *p_step) {
	bool owns = m._get_lock().owns_lock();
	bool free = false;
	std::thread t([&free] {
		std::mutex *mx = m._get_lock().mutex();
		free = mx->try_lock();
		if (free) {
			mx->unlock();
		}
	});
	t.join();
	rows.push_back(enc_list({ enc_string(p_step), enc_bool(owns), enc_bool(free) }));
}

static Val take_rows() {
	Val v = enc_list({ enc_list(rows), take_calls() });
	rows.clear();
	return v;
}

static Val recursion() {
	row("initial");
	m.lock();
	row("lock");
	m.lock();
	row("lock (count 2)");
	m.unlock();
	row("unlock (count 1)");
	m.unlock();
	row("unlock (count 0)");
	m.lock();
	m.lock();
	m.lock();
	row("lock x3");
	m.unlock();
	m.unlock();
	m.unlock();
	row("unlock x3");
	return take_rows();
}

static Val mutex_lock() {
	{
		MutexLock<SafeBinaryMutex<1>> l(m);
		row("MutexLock");
		l.temp_unlock();
		row("temp_unlock");
		l.temp_relock();
		row("temp_relock");
		{
			MutexLock<SafeBinaryMutex<1>> l2(m);
			row("nested MutexLock");
		}
		row("nested MutexLock destroyed");
	}
	row("MutexLock destroyed");
	return take_rows();
}

// Thread A (main) holds the mutex twice; thread B waits in lock() until A's count is 0.
static Val threads() {
	std::vector<Val> log;
	std::mutex log_mutex;
	auto push = [&](const char *p_s) {
		std::lock_guard<std::mutex> g(log_mutex);
		log.push_back(enc_string(p_s));
	};
	std::atomic<bool> started = false;
	m.lock();
	m.lock();
	std::thread b([&] {
		push(m._get_lock().owns_lock() ? "B: owns before lock()" : "B: does not own before lock()");
		started = true;
		m.lock();
		push("B: locked");
		m.unlock();
	});
	while (!started) {
		std::this_thread::sleep_for(std::chrono::milliseconds(1));
	}
	std::this_thread::sleep_for(std::chrono::milliseconds(50));
	push("A: unlock (count 1)");
	m.unlock();
	std::this_thread::sleep_for(std::chrono::milliseconds(50));
	push("A: unlock (count 0)");
	m.unlock();
	b.join();
	row("after join");
	Val v = enc_list({ enc_list(log), enc_list(rows), take_calls() });
	rows.clear();
	return v;
}

static Val tag_shares_tls() {
	std::vector<Val> same;
	{
		SafeBinaryMutex<1> other;
		same.push_back(enc_bool(&other._get_lock() == &m._get_lock()));
		other.lock();
		row("other.lock()");
		m.lock();
		row("m.lock() (count 2)");
		other.unlock();
		row("other.unlock() (count 1)");
		m.unlock();
		row("m.unlock() (count 0)");
	}
	row("other destroyed");
	rows.insert(rows.begin(), enc_list(same));
	return take_rows();
}

static Val underflow() {
	m.unlock();
	row("unlock without lock (count wraps to UINT32_MAX)");
	m.lock();
	row("lock (count wraps to 0: not locked)");
	m.lock();
	row("lock (count 1)");
	m.unlock();
	row("unlock (count 0)");
	return take_rows();
}

static Val thread_exit_while_locked() {
	std::thread t([] {
		m.lock();
		m.lock();
	});
	t.join();
	row("thread ended holding the mutex");
	return take_rows();
}

static Val destroy() {
	{
		SafeBinaryMutex<1> other;
	}
	row("destroyed with count 0");
	SafeBinaryMutex<1> *o = new SafeBinaryMutex<1>;
	m.lock();
	delete o;
	row("destroyed with count 1 (no DEV_ASSERT)");
	m.unlock();
	row("unlock");
	return take_rows();
}

int main() {
	write(U, "recursion", recursion());
	write(U, "mutex_lock", mutex_lock());
	write(U, "threads", threads());
	write(U, "tag_shares_tls", tag_shares_tls());
	write(U, "underflow", underflow());
	write(U, "thread_exit_while_locked", thread_exit_while_locked());
	write(U, "destroy", destroy());
	return 0;
}
