// Shared body of the standalone oracles core__os__thread_safe{,.nothreads}.cpp (not an
// oracle program itself). thread_safe.cpp and mutex.cpp (the explicit instantiations that
// mutex.h declares `extern template`) are compiled into the program unchanged.
#pragma once

#include "port_oracle_sa.h"

#include "core/os/mutex.cpp"
#include "core/os/thread_safe.cpp"

#include <thread>

using namespace PortOracleSA;

static const char *U = "core/os/thread_safe";

// A class made thread-safe with the macros, as Input, SceneTree, RenderingDevice… are.
class Probe {
	_THREAD_SAFE_CLASS_

public:
	std::vector<Val> rows;

	// Whether another thread can take the mutex now.
	bool other_thread_can_lock() const {
		bool r = false;
		std::thread t([this, &r] {
			r = _thread_safe_.try_lock();
			if (r) {
				_thread_safe_.unlock();
			}
		});
		t.join();
		return r;
	}

	void row(const char *p_step) {
		rows.push_back(enc_list({ enc_string(p_step), enc_bool(other_thread_can_lock()) }));
	}

	void nested() {
		_THREAD_SAFE_METHOD_ // the mutex is recursive: no deadlock
		row("in a nested _THREAD_SAFE_METHOD_");
	}

	void method() {
		_THREAD_SAFE_METHOD_
		row("in _THREAD_SAFE_METHOD_");
		nested();
		row("back from the nested method");
		_THREAD_SAFE_UNLOCK_
		row("after _THREAD_SAFE_UNLOCK_");
		_THREAD_SAFE_LOCK_
		row("after _THREAD_SAFE_LOCK_");
	}
};

static Val macros() {
	Probe p;
	p.row("before");
	p.method();
	p.row("after the method");
	return enc_list(p.rows);
}

// [initial, after set(true), other thread initial, other thread after its set(true),
//  this thread after the other's set, after set(false)].
static Val flag() {
	std::vector<Val> rows;
	rows.push_back(enc_bool(is_current_thread_safe_for_nodes()));
	set_current_thread_safe_for_nodes(true);
	rows.push_back(enc_bool(is_current_thread_safe_for_nodes()));
	bool other_initial = true;
	bool other_after = false;
	std::thread t([&] {
		other_initial = is_current_thread_safe_for_nodes();
		set_current_thread_safe_for_nodes(true);
		other_after = is_current_thread_safe_for_nodes();
	});
	t.join();
	rows.push_back(enc_bool(other_initial));
	rows.push_back(enc_bool(other_after));
	rows.push_back(enc_bool(is_current_thread_safe_for_nodes()));
	set_current_thread_safe_for_nodes(false);
	rows.push_back(enc_bool(is_current_thread_safe_for_nodes()));
	return enc_list(rows);
}
