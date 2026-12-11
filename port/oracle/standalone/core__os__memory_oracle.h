// Shared helpers of the standalone oracles core__os__memory{,.release,.dev}.cpp (not an
// oracle program itself: run.py compiles <slug>.cpp and <slug>.<variant>.cpp only).
// memory.cpp is compiled into each program unchanged, with its error reports recorded by
// the _err_print_error definitions below.
#pragma once

#include "port_oracle_sa.h"

#include "core/os/memory.cpp"

#include <sys/wait.h>
#include <unistd.h>

#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <type_traits>

using namespace PortOracleSA;

static const char *U = "core/os/memory";
static const size_t HUGE_SIZE = size_t(1) << 62; // malloc/calloc/realloc fail (more than the address space)

// In a forked child (in_child below): where to send the result.
static int child_fd = -1;
static inline void child_send(const Val &p_v) {
	(void)!::write(child_fd, p_v.json.data(), p_v.json.size());
	close(child_fd);
	child_fd = -1;
}

// --- recorded errors ----------------------------------------------------------------

static std::vector<Val> calls;

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}
// A DEV_ASSERT flushes just before its trap: a child sends its records then.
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

// --- counters -----------------------------------------------------------------------

struct Step {
	uint64_t usage;
	uint64_t peak;
};
static inline Step begin() {
	return { Memory::get_mem_usage(), Memory::get_mem_max_usage() };
}
static inline Val deltas(const Step &p_s) {
	return enc_list({ enc_int(int64_t(Memory::get_mem_usage() - p_s.usage)), enc_int(int64_t(Memory::get_mem_max_usage() - p_s.peak)) });
}
// Brings the usage up to the peak (headroom 0); returns the filler block.
static inline void *level() {
	return Memory::alloc_static(Memory::get_mem_max_usage() - Memory::get_mem_usage());
}

static inline uint64_t header_size(const void *p_ptr) {
	return *(const uint64_t *)((const uint8_t *)p_ptr - Memory::DATA_OFFSET + Memory::SIZE_OFFSET);
}
static inline bool all_zero(const void *p_ptr, size_t p_n) {
	const uint8_t *b = (const uint8_t *)p_ptr;
	for (size_t i = 0; i < p_n; i++) {
		if (b[i] != 0) {
			return false;
		}
	}
	return true;
}
static inline void fill_pattern(void *p_ptr, size_t p_n) {
	for (size_t i = 0; i < p_n; i++) {
		((uint8_t *)p_ptr)[i] = uint8_t(i * 7 + 1);
	}
}
static inline bool has_pattern(const void *p_ptr, size_t p_n) {
	for (size_t i = 0; i < p_n; i++) {
		if (((const uint8_t *)p_ptr)[i] != uint8_t(i * 7 + 1)) {
			return false;
		}
	}
	return true;
}

// --- forked child (steps that would disturb the counters of later cases, traps) ------

// Runs p_f in a child; returns [what the child sent, terminating signal or -1].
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

// --- tracked objects ---------------------------------------------------------------

static std::vector<Val> events;
static uint64_t base_usage = 0;
static int64_t next_id = 0;
static inline int64_t d_now() {
	return int64_t(Memory::get_mem_usage() - base_usage);
}
static inline Val take_events() {
	Val v = enc_list(events);
	events.clear();
	return v;
}

// Each event records the usage delta since the start of the case: the allocation is
// counted before the constructor runs, and the block until after the destructor.
struct Tracked {
	int64_t v;
	Tracked() :
			v(next_id++) {
		events.push_back(enc_list({ enc_string("ctor"), enc_int(v), enc_int(d_now()) }));
	}
	explicit Tracked(int64_t p_v) :
			v(p_v) {
		events.push_back(enc_list({ enc_string("ctor_v"), enc_int(v), enc_int(d_now()) }));
	}
	Tracked(const Tracked &p_other) :
			v(p_other.v + 100) {
		events.push_back(enc_list({ enc_string("copy"), enc_int(p_other.v), enc_int(d_now()) }));
	}
	~Tracked() {
		events.push_back(enc_list({ enc_string("dtor"), enc_int(v), enc_int(d_now()) }));
	}
};
static_assert(sizeof(Tracked) == 8);
static_assert(!std::is_trivially_constructible_v<Tracked>);
static_assert(!is_zero_constructible_v<Tracked>);

struct Pod {
	int32_t a;
	int32_t b;
};
static_assert(sizeof(Pod) == 8);
static_assert(std::is_trivially_constructible_v<Pod> && std::is_trivially_destructible_v<Pod>);

struct LogAllocator {
	static void *alloc(size_t p_size) {
		events.push_back(enc_list({ enc_string("A::alloc"), enc_uint(p_size), enc_int(d_now()) }));
		return Memory::alloc_static(p_size, false);
	}
	static void free(void *p_ptr) {
		events.push_back(enc_list({ enc_string("A::free"), enc_int(d_now()) }));
		Memory::free_static(p_ptr, false);
	}
};

static inline void *log_alloc_func(size_t p_size) {
	events.push_back(enc_list({ enc_string("allocfunc"), enc_uint(p_size), enc_int(d_now()) }));
	return Memory::alloc_static(p_size);
}

static inline uint64_t elem_count_header(const void *p_ptr) {
	return *_get_element_count_ptr((uint8_t *)p_ptr);
}

