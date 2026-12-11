// Standalone C++ oracle for core/os/condition_variable (THREADS_ENABLED).
// Run: python3 port/oracle/run.py --cpp-standalone core/os/condition_variable
//
// Logs of thread interleavings that the condition variable makes deterministic: wait()
// releases the mutex and takes it back (the lock still holds it), notify_one() wakes one
// waiter, notify_all() wakes them all, a notification sent with no waiter is lost, and a
// SafeBinaryMutex is released by wait() whatever the waiter's lock count. Waiters loop on
// a predicate, as the engine does; the counts of returns from wait() are also recorded
// (glibc, like the Rust port, does not wake spuriously in practice).
// mutex.cpp provides the explicit instantiations that mutex.h declares `extern template`.
// oracle: defines -ffunction-sections -Wl,--gc-sections

#include "port_oracle_sa.h"

#include "core/os/condition_variable.h"
#include "core/os/mutex.cpp"

#include <chrono>
#include <string>
#include <thread>

using namespace PortOracleSA;

static const char *U = "core/os/condition_variable";

static BinaryMutex m;
static ConditionVariable cv;

static SafeBinaryMutex<1> sm;
template <>
thread_local SafeBinaryMutex<1>::TLSData SafeBinaryMutex<1>::tls_data(sm);

static std::vector<Val> log_rows;
static std::mutex log_mutex;
static void push(const std::string &p_s) {
	std::lock_guard<std::mutex> g(log_mutex);
	log_rows.push_back(enc_string(p_s));
}
static Val take_log() {
	std::lock_guard<std::mutex> g(log_mutex);
	Val v = enc_list(log_rows);
	log_rows.clear();
	return v;
}

static void sleep_ms(int p_ms) {
	std::this_thread::sleep_for(std::chrono::milliseconds(p_ms));
}

// Locks `m` until `p_ready` holds (checked under the mutex): the waiters set it under the
// mutex and only release the mutex inside wait(), so they are all waiting by then.
template <typename F>
static void lock_when(F p_ready) {
	while (true) {
		{
			MutexLock lock(m);
			if (p_ready()) {
				return;
			}
		}
		sleep_ms(1);
	}
}

static Val wait_releases_mutex() {
	bool ready = false; // guarded by m
	bool done = false; // guarded by m
	int wakeups = 0; // guarded by m
	std::thread w([&] {
		MutexLock lock(m);
		ready = true;
		while (!done) {
			cv.wait(lock);
			wakeups++;
		}
		push(std::string("W: returned from wait(), the lock holds the mutex: ") + (lock._get_lock().owns_lock() ? "true" : "false"));
	});
	lock_when([&] { return ready; });
	{
		MutexLock lock(m);
		push("main: took the mutex while W waits");
		done = true;
		cv.notify_one();
		push("main: notified, still holding the mutex");
	}
	w.join();
	return enc_list({ take_log(), enc_int(wakeups) });
}

// [wakeups 100 ms after a first notify_one(), wakeups once both returned].
static Val notify_one_wakes_one() {
	int waiting = 0; // guarded by m
	int permits = 0; // guarded by m
	int wakeups = 0; // guarded by m
	auto waiter = [&] {
		MutexLock lock(m);
		waiting++;
		while (permits == 0) {
			cv.wait(lock);
			wakeups++;
		}
		permits--;
	};
	std::thread a(waiter);
	std::thread b(waiter);
	lock_when([&] { return waiting == 2; });
	{
		MutexLock lock(m);
		permits++;
		cv.notify_one();
	}
	sleep_ms(100);
	int first;
	{
		MutexLock lock(m);
		first = wakeups;
		permits++;
		cv.notify_one();
	}
	a.join();
	b.join();
	return enc_list({ enc_int(first), enc_int(wakeups) });
}

// [wakeups 100 ms after notify_all() with three waiters].
static Val notify_all_wakes_all() {
	int waiting = 0; // guarded by m
	bool go = false; // guarded by m
	int wakeups = 0; // guarded by m
	auto waiter = [&] {
		MutexLock lock(m);
		waiting++;
		while (!go) {
			cv.wait(lock);
			wakeups++;
		}
	};
	std::thread a(waiter);
	std::thread b(waiter);
	std::thread c(waiter);
	lock_when([&] { return waiting == 3; });
	{
		MutexLock lock(m);
		go = true;
		cv.notify_all();
	}
	sleep_ms(100);
	int after;
	{
		MutexLock lock(m);
		after = wakeups;
	}
	a.join();
	b.join();
	c.join();
	return enc_list({ enc_int(after), enc_int(wakeups) });
}

// Notifications with no waiter are lost: [wakeups 100 ms after W started waiting, wakeups
// after a notify_one() once W waits].
static Val notify_without_waiter() {
	cv.notify_one();
	cv.notify_all();
	bool ready = false; // guarded by m
	bool go = false; // guarded by m
	int wakeups = 0; // guarded by m
	std::thread w([&] {
		MutexLock lock(m);
		ready = true;
		while (!go) {
			cv.wait(lock);
			wakeups++;
		}
	});
	lock_when([&] { return ready; });
	sleep_ms(100);
	int before;
	{
		MutexLock lock(m);
		before = wakeups;
		go = true;
		cv.notify_one();
	}
	w.join();
	return enc_list({ enc_int(before), enc_int(wakeups) });
}

// W holds the SafeBinaryMutex twice and waits: the mutex is released all the same.
static Val safe_binary_mutex() {
	bool ready = false; // guarded by sm
	bool done = false; // guarded by sm
	int wakeups = 0; // guarded by sm
	std::thread w([&] {
		MutexLock<SafeBinaryMutex<1>> lock(sm);
		sm.lock(); // count 2
		ready = true;
		while (!done) {
			cv.wait(lock);
			wakeups++;
		}
		push(std::string("W: returned from wait(), its unique_lock holds the mutex: ") + (sm._get_lock().owns_lock() ? "true" : "false"));
		sm.unlock();
	});
	while (true) {
		{
			MutexLock<SafeBinaryMutex<1>> lock(sm);
			if (ready) {
				push("main: took the mutex while W (count 2) waits");
				done = true;
				cv.notify_all();
				push("main: notified, still holding the mutex");
				break;
			}
		}
		sleep_ms(1);
	}
	w.join();
	std::mutex *mx = sm._get_lock().mutex();
	bool free = mx->try_lock();
	if (free) {
		mx->unlock();
	}
	push(std::string("main: W ended, the mutex is free: ") + (free ? "true" : "false"));
	return enc_list({ take_log(), enc_int(wakeups) });
}

int main() {
	write(U, "wait_releases_mutex", wait_releases_mutex());
	write(U, "notify_one_wakes_one", notify_one_wakes_one());
	write(U, "notify_all_wakes_all", notify_all_wakes_all());
	write(U, "notify_without_waiter", notify_without_waiter());
	write(U, "safe_binary_mutex", safe_binary_mutex());
	return 0;
}
