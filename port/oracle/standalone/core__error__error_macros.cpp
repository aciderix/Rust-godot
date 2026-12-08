// Standalone C++ oracle for core/error/error_macros: what each macro passes to the
// error functions. This program DEFINES the functions declared by the header and
// records their arguments (the formatting inside error_macros.cpp is covered by the
// GDScript oracle port/oracle/project/units/core__error__error_macros.gd).
// Run: python3 port/oracle/run.py --cpp-standalone core/error/error_macros

#include "port_oracle_sa.h"

#include "core/error/error_list.h"
#include "core/error/error_macros.h"

using namespace PortOracleSA;

// Mixed signed/unsigned index cases are deliberate (C++ usual arithmetic conversions).
#pragma GCC diagnostic ignored "-Wsign-compare"

static std::vector<Val> calls;

static void record(const char *p_kind, const char *p_function, const char *p_error, const char *p_message, bool p_editor_notify, int p_type) {
	calls.push_back(enc_list({ enc_string(p_kind), enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	record("error", p_function, p_error, "", p_editor_notify, p_type);
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	record("error", p_function, p_error, p_message, p_editor_notify, p_type);
}
void _err_print_index_error(const char *p_function, const char *, int, int64_t p_index, int64_t p_size, const char *p_index_str, const char *p_size_str, const char *p_message, bool p_editor_notify, bool p_fatal) {
	calls.push_back(enc_list({ enc_string("index"), enc_string(p_function), enc_int(p_index), enc_int(p_size), enc_string(p_index_str), enc_string(p_size_str), enc_string(p_message), enc_bool(p_editor_notify), enc_bool(p_fatal) }));
}
void _err_flush_stdout() {}

// One function per macro form; each returns a value telling whether it returned early.
static int f_fail_index(int p_index, int p_size) { ERR_FAIL_INDEX_V(p_index, p_size, -1); return 0; }
static int f_fail_index_msg(int64_t p_index, uint32_t p_size) { ERR_FAIL_INDEX_V_MSG(p_index, p_size, -1, "index msg"); return 0; }
static int f_fail_index_edmsg(int p_index, int p_size) { ERR_FAIL_INDEX_V_EDMSG(p_index, p_size, -1, "index edmsg"); return 0; }
static void f_fail_index_void(int p_index, int p_size) { ERR_FAIL_INDEX(p_index, p_size); calls.push_back(enc_string("not returned")); }
static void f_fail_index_msg_void(int p_index, int p_size) { ERR_FAIL_INDEX_MSG(p_index, p_size, "m"); calls.push_back(enc_string("not returned")); }
static void f_fail_index_edmsg_void(int p_index, int p_size) { ERR_FAIL_INDEX_EDMSG(p_index, p_size, "m"); calls.push_back(enc_string("not returned")); }
static int f_fail_unsigned_index(uint32_t p_index, int p_size) { ERR_FAIL_UNSIGNED_INDEX_V(p_index, p_size, -1); return 0; }
static int f_fail_unsigned_index_msg(uint64_t p_index, uint64_t p_size) { ERR_FAIL_UNSIGNED_INDEX_V_MSG(p_index, p_size, -1, "u msg"); return 0; }
static int f_fail_unsigned_index_edmsg(uint32_t p_index, uint32_t p_size) { ERR_FAIL_UNSIGNED_INDEX_V_EDMSG(p_index, p_size, -1, "u edmsg"); return 0; }
static void f_fail_unsigned_index_void(uint32_t p_index, uint32_t p_size) { ERR_FAIL_UNSIGNED_INDEX(p_index, p_size); calls.push_back(enc_string("not returned")); }
static void f_fail_unsigned_index_msg_void(uint32_t p_index, uint32_t p_size) { ERR_FAIL_UNSIGNED_INDEX_MSG(p_index, p_size, "m"); calls.push_back(enc_string("not returned")); }
static void f_fail_unsigned_index_edmsg_void(uint32_t p_index, uint32_t p_size) { ERR_FAIL_UNSIGNED_INDEX_EDMSG(p_index, p_size, "m"); calls.push_back(enc_string("not returned")); }
static int f_fail_null(const int *p_ptr) { ERR_FAIL_NULL_V(p_ptr, -1); return 0; }
static int f_fail_null_msg(const int *p_ptr) { ERR_FAIL_NULL_V_MSG(p_ptr, -1, "null msg"); return 0; }
static int f_fail_null_edmsg(const int *p_ptr) { ERR_FAIL_NULL_V_EDMSG(p_ptr, -1, "null edmsg"); return 0; }
static void f_fail_null_void(const int *p_ptr) { ERR_FAIL_NULL(p_ptr); calls.push_back(enc_string("not returned")); }
static void f_fail_null_msg_void(const int *p_ptr) { ERR_FAIL_NULL_MSG(p_ptr, "m"); calls.push_back(enc_string("not returned")); }
static void f_fail_null_edmsg_void(const int *p_ptr) { ERR_FAIL_NULL_EDMSG(p_ptr, "m"); calls.push_back(enc_string("not returned")); }
static void f_fail_cond(int p_x) { ERR_FAIL_COND(p_x < 0); calls.push_back(enc_string("not returned")); }
static void f_fail_cond_msg(int p_x) { ERR_FAIL_COND_MSG(p_x < 0, "cond msg"); calls.push_back(enc_string("not returned")); }
static void f_fail_cond_edmsg(int p_x) { ERR_FAIL_COND_EDMSG(p_x < 0, "cond edmsg"); calls.push_back(enc_string("not returned")); }
static Error f_fail_cond_v(int p_x) { ERR_FAIL_COND_V(p_x < 0, ERR_INVALID_PARAMETER); return OK; }
static Error f_fail_cond_v_msg(int p_x) { ERR_FAIL_COND_V_MSG(p_x < 0, ERR_INVALID_PARAMETER, "cond v msg"); return OK; }
static Error f_fail_cond_v_edmsg(int p_x) { ERR_FAIL_COND_V_EDMSG(p_x < 0, ERR_INVALID_PARAMETER, "cond v edmsg"); return OK; }
static int f_continue(int p_n) {
	int s = 0;
	for (int i = 0; i < p_n; i++) {
		ERR_CONTINUE(i % 2 == 1);
		ERR_CONTINUE_MSG(i == 2, "continue msg");
		ERR_CONTINUE_EDMSG(i == 4, "continue edmsg");
		s += i;
	}
	return s;
}
static int f_break(int p_n, int p_stop) {
	int s = 0;
	for (int i = 0; i < p_n; i++) {
		ERR_BREAK(i == p_stop);
		ERR_BREAK_MSG(i == p_stop + 1, "break msg");
		ERR_BREAK_EDMSG(i == p_stop + 2, "break edmsg");
		s += i;
	}
	return s;
}
static void f_fail() { ERR_FAIL(); }
static void f_fail_msg() { ERR_FAIL_MSG("fail msg"); }
static void f_fail_edmsg() { ERR_FAIL_EDMSG("fail edmsg"); }
static Error f_fail_v() { ERR_FAIL_V(FAILED); }
static Error f_fail_v_msg() { ERR_FAIL_V_MSG(FAILED, "fail v msg"); }
static Error f_fail_v_edmsg() { ERR_FAIL_V_EDMSG(FAILED, "fail v edmsg"); }
static void f_print() {
	ERR_PRINT("print");
	ERR_PRINT_ED("print ed");
	WARN_PRINT("warn");
	WARN_PRINT_ED("warn ed");
}
static void f_once() {
	for (int i = 0; i < 3; i++) {
		ERR_PRINT_ONCE("print once");
		ERR_PRINT_ONCE_ED("print once ed");
		WARN_PRINT_ONCE("warn once");
		WARN_PRINT_ONCE_ED("warn once ed");
		WARN_DEPRECATED;
		WARN_DEPRECATED_MSG("deprecated msg");
	}
}
static Error f_return_if_error(Error p_err) {
	RETURN_IF_ERROR(p_err);
	return ERR_BUG;
}
static void f_dev(int p_x) {
	DEV_ASSERT(p_x > 0);
	DEV_CHECK_ONCE(p_x > 0);
}

static Val ret(int64_t p_v) {
	Val v = enc_list(calls);
	calls.clear();
	return enc_list({ v, enc_int(p_v) });
}

int main() {
	std::vector<Val> out;
	const int idx[][2] = { { 0, 3 }, { 2, 3 }, { 3, 3 }, { -1, 3 }, { 5, 0 }, { -2147483647 - 1, 5 } };
	for (auto &p : idx) {
		out.push_back(ret(f_fail_index(p[0], p[1])));
		out.push_back(ret(f_fail_index_edmsg(p[0], p[1])));
		f_fail_index_void(p[0], p[1]);
		out.push_back(ret(0));
		f_fail_index_msg_void(p[0], p[1]);
		out.push_back(ret(0));
		f_fail_index_edmsg_void(p[0], p[1]);
		out.push_back(ret(0));
	}
	const int64_t idx64[] = { 0, 4, 5, -1, (int64_t)1 << 40 };
	for (int64_t i : idx64) {
		out.push_back(ret(f_fail_index_msg(i, 5u)));
	}
	const int64_t uidx[][2] = { { 0, 3 }, { 3, 3 }, { 4294967295ll, 3 }, { 1, -1 } };
	for (auto &p : uidx) {
		out.push_back(ret(f_fail_unsigned_index(uint32_t(p[0]), int(p[1]))));
		out.push_back(ret(f_fail_unsigned_index_msg(uint64_t(p[0]), uint64_t(p[1]))));
		if (p[1] >= 0) {
			out.push_back(ret(f_fail_unsigned_index_edmsg(uint32_t(p[0]), uint32_t(p[1]))));
			f_fail_unsigned_index_void(uint32_t(p[0]), uint32_t(p[1]));
			out.push_back(ret(0));
			f_fail_unsigned_index_msg_void(uint32_t(p[0]), uint32_t(p[1]));
			out.push_back(ret(0));
			f_fail_unsigned_index_edmsg_void(uint32_t(p[0]), uint32_t(p[1]));
			out.push_back(ret(0));
		}
	}
	int x = 1;
	for (const int *p : { (const int *)nullptr, (const int *)&x }) {
		out.push_back(ret(f_fail_null(p)));
		out.push_back(ret(f_fail_null_msg(p)));
		out.push_back(ret(f_fail_null_edmsg(p)));
		f_fail_null_void(p);
		out.push_back(ret(0));
		f_fail_null_msg_void(p);
		out.push_back(ret(0));
		f_fail_null_edmsg_void(p);
		out.push_back(ret(0));
	}
	for (int v : { -1, 1 }) {
		f_fail_cond(v);
		out.push_back(ret(0));
		f_fail_cond_msg(v);
		out.push_back(ret(0));
		f_fail_cond_edmsg(v);
		out.push_back(ret(0));
		out.push_back(ret(f_fail_cond_v(v)));
		out.push_back(ret(f_fail_cond_v_msg(v)));
		out.push_back(ret(f_fail_cond_v_edmsg(v)));
	}
	out.push_back(ret(f_continue(6)));
	out.push_back(ret(f_break(6, 1)));
	out.push_back(ret(f_break(6, 10)));
	f_fail();
	out.push_back(ret(0));
	f_fail_msg();
	out.push_back(ret(0));
	f_fail_edmsg();
	out.push_back(ret(0));
	out.push_back(ret(f_fail_v()));
	out.push_back(ret(f_fail_v_msg()));
	out.push_back(ret(f_fail_v_edmsg()));
	f_print();
	out.push_back(ret(0));
	f_once();
	out.push_back(ret(0));
	out.push_back(ret(f_return_if_error(OK)));
	out.push_back(ret(f_return_if_error(ERR_TIMEOUT)));
	f_dev(-1);
	out.push_back(ret(0));
	write("core/error/error_macros", "macro_calls", enc_list(out));
	std::vector<Val> types;
	for (ErrorHandlerType t : { ERR_HANDLER_ERROR, ERR_HANDLER_WARNING, ERR_HANDLER_SCRIPT, ERR_HANDLER_SHADER, (ErrorHandlerType)42 }) {
		types.push_back(enc_list({ enc_int(t), enc_string(_error_handler_type_string(t)) }));
	}
	write("core/error/error_macros", "handler_types", enc_list(types));
	return 0;
}
