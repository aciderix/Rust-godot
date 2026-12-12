// Shared helpers of the standalone oracles core__math__vector2{,.double,.dev}.cpp and
// core__math__vector2i{,.double,.dev}.cpp (not an oracle program itself).
//
// vector2.cpp, vector2i.cpp, math_funcs.cpp (Math::snapped), hashfuncs.cpp
// (hash_murmur3_one_float/double), random_pcg.cpp and thirdparty/misc/pcg.cpp
// (math_funcs.cpp's `static RandomPCG default_rand`) are compiled into the program
// unchanged. The functions that need String (operator String(), and
// slide / reflect / bounce, whose MATH_CHECKS message prints the normal with it) and
// RandomPCG's OS / Vector users are never called: with -ffunction-sections
// -Wl,--gc-sections the linker drops them, so the engine objects they need are not
// required.
#pragma once

#include "port_oracle_stream.h"

#include "core/math/math_funcs.cpp"
#include "core/math/random_pcg.cpp"
#include "core/math/vector2.cpp"
#include "core/math/vector2i.cpp"
#include "core/templates/hashfuncs.cpp"
#include "thirdparty/misc/pcg.cpp"

#include <sys/wait.h>
#include <unistd.h>

#include <cstddef>
#include <type_traits>

using namespace PortOracleStream;

// --- engine errors ----------------------------------------------------------------------

// Records [function, error, message, editor_notify, type] of every engine error.
static std::vector<Val> calls;

static int child_fd = -1;
static inline void child_send(const Val &p_v) {
	(void)!::write(child_fd, p_v.json.data(), p_v.json.size());
	close(child_fd);
	child_fd = -1;
}

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	error_count++;
	calls.push_back(enc_list({ enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	error_count++;
	calls.push_back(enc_list({ enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}
// A DEV_ASSERT flushes just before its trap: a child sends its records then.
void _err_flush_stdout() {
	if (child_fd >= 0) {
		child_send(enc_list(calls));
	}
}

static inline Val take_calls() {
	Val v = enc_list(calls);
	calls.clear();
	error_count = 0;
	return v;
}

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

// --- output helpers ---------------------------------------------------------------------

static inline std::string real_suffix() {
	return sizeof(real_t) == 8 ? "_f64" : "_f32";
}

// The edge pool in real_t.
static inline std::vector<real_t> edge_real() {
	std::vector<real_t> r;
	for (double d : edge_d()) {
		r.push_back((real_t)d);
	}
	return r;
}

static inline void put_v(Out &o, const Vector2 &p_v) {
	o.put(p_v.x);
	o.put(p_v.y);
}

static inline void put_vi(Out &o, const Vector2i &p_v) {
	o.put(p_v.x);
	o.put(p_v.y);
}

static inline Val real_bits(real_t p_v) {
	if constexpr (sizeof(real_t) == 8) {
		uint64_t b;
		memcpy(&b, &p_v, 8);
		return enc_uint(b);
	} else {
		uint32_t b;
		memcpy(&b, &p_v, 4);
		return enc_uint(b);
	}
}
