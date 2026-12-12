// Shared helpers of the standalone oracles core__math__vector2{,.double,.dev}.cpp and
// core__math__vector2i{,.double,.dev}.cpp (not an oracle program itself).
//
// vector2.cpp, vector2i.cpp, math_funcs.cpp (Math::snapped), hashfuncs.cpp
// (hash_murmur3_one_float/double), random_pcg.cpp and thirdparty/misc/pcg.cpp
// (math_funcs.cpp's `static RandomPCG default_rand`) are compiled into the program
// unchanged, and so are ustring.cpp, memory.cpp and char_range.cpp for operator String()
// and the MATH_CHECKS messages of slide / reflect / bounce (ADR-0029). RandomPCG's OS /
// Vector users and the String functions that reach units that are not ported (Variant,
// StringName, TranslationServer…) are never called: with -ffunction-sections
// -Wl,--gc-sections the linker drops them; what it still references is defined below as
// abort().
#pragma once

#include "port_oracle_stream.h"

// First: ustring.cpp asserts that Array, Dictionary and Object are still incomplete.
#include "core/os/memory.cpp"
#include "core/string/char_range.cpp"
#include "core/string/ustring.cpp"

#include "core/math/math_funcs.cpp"
#include "core/math/random_pcg.cpp"
#include "core/math/vector2.cpp"
#include "core/math/vector2i.cpp"
#include "core/templates/hashfuncs.cpp"
#include "thirdparty/misc/pcg.cpp"

#include "core/object/ref_counted.h"
#include "core/string/translation_server.h"

#include <string>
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
// The text of core/error/error_macros.cpp.
void _err_print_index_error(const char *p_function, const char *p_file, int p_line, int64_t p_index, int64_t p_size, const char *p_index_str, const char *p_size_str, const char *p_message, bool p_editor_notify, bool p_fatal) {
	std::string err = std::string(p_fatal ? "FATAL: " : "") + "Index " + p_index_str + " = " + std::to_string(p_index) + " is out of bounds (" + p_size_str + " = " + std::to_string(p_size) + ").";
	_err_print_error(p_function, p_file, p_line, err.c_str(), p_message, p_editor_notify, ERR_HANDLER_ERROR);
}

// --- code of units that are not ported, referenced by ustring.cpp: never reached ---------

void print_error(const String &) { abort(); }
bool is_print_verbose_enabled() { abort(); }
void StringName::unref() { abort(); }
StringName::StringName(const String &, bool) { abort(); }
void Variant::_clear_internal() { abort(); }
Variant::operator int() const { abort(); }
Variant::operator String() const { abort(); }
Variant::operator int64_t() const { abort(); }
Variant::operator double() const { abort(); }
Variant::operator char32_t() const { abort(); }
Variant::operator Vector4() const { abort(); }
Variant::Variant(uint32_t) { abort(); }
Variant::Variant(const String &) { abort(); }
bool predelete_handler(Object *) { abort(); }
bool RefCounted::reference() { abort(); }
bool RefCounted::unreference() { abort(); }
StringName TranslationServer::translate(const StringName &, const StringName &) const { abort(); }
StringName TranslationDomain::translate(const StringName &, const StringName &) const { abort(); }

// The String overloads print p_message.utf8() (error_macros.cpp).
void _err_print_error(const char *p_function, const char *p_file, int p_line, const char *p_error, const String &p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	_err_print_error(p_function, p_file, p_line, p_error, p_message.utf8().get_data(), p_editor_notify, p_type);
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

// size(), then every character of the buffer (its terminating 0 included).
static inline void put_str(Out &o, const String &p_s) {
	o.i(p_s.size());
	for (int i = 0; i < p_s.size(); i++) {
		o.u(p_s.ptr()[i]);
	}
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
