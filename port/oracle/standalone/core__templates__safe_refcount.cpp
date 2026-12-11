// Standalone C++ oracle for core/templates/safe_refcount.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/safe_refcount
//
// The engine is compiled with -std=gnu++17: std::atomic<float/double> has no
// fetch_add/fetch_sub there (C++20), so SafeNumeric<float> only offers the
// constructor, set, get, exchange_if_greater and conditional_increment; an enum
// offers the constructor, set, get and exchange_if_greater. Every integer type
// offers everything. Each operation starts from a fresh SafeNumeric(init).
// Signed overflow in `fetch_add(..) + x` is UB in C++: the values below are what the
// reference build computes (ADR-0016), measured here at MIN/MAX.

#include "port_oracle_sa.h"

#include "core/templates/safe_refcount.h"

#include <cfloat>
#include <cmath>
#include <cstdint>
#include <limits>
#include <type_traits>

using namespace PortOracleSA;

enum OracleEnum {
	ORACLE_ENUM_NEG = -2,
	ORACLE_ENUM_ZERO = 0,
	ORACLE_ENUM_ONE = 1,
	ORACLE_ENUM_BIG = 1000,
};

template <typename T>
static Val enc(T p_v) {
	if constexpr (std::is_same_v<T, float>) {
		uint32_t b;
		memcpy(&b, &p_v, sizeof(b));
		return enc_uint(b); // exact bits
	} else if constexpr (std::is_same_v<T, double>) {
		return enc_float(p_v); // exact bits
	} else if constexpr (std::is_enum_v<T> || std::is_signed_v<T>) {
		return enc_int(int64_t(p_v));
	} else {
		return enc_uint(uint64_t(p_v));
	}
}

template <typename T>
static std::vector<T> int_values() {
	using L = std::numeric_limits<T>;
	if constexpr (std::is_signed_v<T>) {
		return { L::min(), T(L::min() + 1), T(-5), T(-1), T(0), T(1), T(5), T(L::max() - 1), L::max() };
	} else {
		return { T(0), T(1), T(2), T(5), T(L::max() / 2), T(L::max() / 2 + 1), T(L::max() - 1), L::max() };
	}
}

// Row per init value: [init, get, [ret, get] x (increment, postincrement, decrement,
// postdecrement, conditional_increment), then per argument a:
// [a, [ret, get] x (add, postadd, sub, postsub, bit_or, bit_and, bit_xor,
// exchange_if_greater), get after set(a)]].
template <typename T>
static Val int_ops() {
	const std::vector<T> vals = int_values<T>();
	std::vector<Val> rows;
	for (T v : vals) {
		std::vector<Val> r;
		r.push_back(enc(v));
		{
			SafeNumeric<T> n(v);
			r.push_back(enc(n.get()));
		}
#define OP0(m_op)                                              \
	{                                                          \
		SafeNumeric<T> n(v);                                   \
		T ret = n.m_op();                                      \
		r.push_back(enc_list({ enc(ret), enc(n.get()) }));     \
	}
		OP0(increment)
		OP0(postincrement)
		OP0(decrement)
		OP0(postdecrement)
		OP0(conditional_increment)
#undef OP0
		for (T a : vals) {
			std::vector<Val> ra;
			ra.push_back(enc(a));
#define OP1(m_op)                                              \
	{                                                          \
		SafeNumeric<T> n(v);                                   \
		T ret = n.m_op(a);                                     \
		ra.push_back(enc_list({ enc(ret), enc(n.get()) }));    \
	}
			OP1(add)
			OP1(postadd)
			OP1(sub)
			OP1(postsub)
			OP1(bit_or)
			OP1(bit_and)
			OP1(bit_xor)
			OP1(exchange_if_greater)
#undef OP1
			{
				SafeNumeric<T> n(v);
				n.set(a);
				ra.push_back(enc(n.get()));
			}
			r.push_back(enc_list(ra));
		}
		rows.push_back(enc_list(r));
	}
	SafeNumeric<T> d;
	return enc_list({ enc(d.get()), enc_list(rows) });
}

template <typename T>
static std::vector<T> float_values() {
	using L = std::numeric_limits<T>;
	return { T(0.0), T(-0.0), T(1.0), T(-1.5), T(16777216.0), T(9007199254740992.0), L::max(), T(-L::max()),
		L::infinity(), -L::infinity(), L::quiet_NaN(), L::denorm_min() };
}

// Row per init value: [init, get, [ret, get] of conditional_increment, then per
// argument a: [a, [ret, get] of exchange_if_greater, get after set(a)]].
template <typename T>
static Val float_ops() {
	const std::vector<T> vals = float_values<T>();
	std::vector<Val> rows;
	for (T v : vals) {
		std::vector<Val> r;
		r.push_back(enc(v));
		{
			SafeNumeric<T> n(v);
			r.push_back(enc(n.get()));
		}
		{
			SafeNumeric<T> n(v);
			T ret = n.conditional_increment();
			r.push_back(enc_list({ enc(ret), enc(n.get()) }));
		}
		for (T a : vals) {
			std::vector<Val> ra;
			ra.push_back(enc(a));
			{
				SafeNumeric<T> n(v);
				T ret = n.exchange_if_greater(a);
				ra.push_back(enc_list({ enc(ret), enc(n.get()) }));
			}
			{
				SafeNumeric<T> n(v);
				n.set(a);
				ra.push_back(enc(n.get()));
			}
			r.push_back(enc_list(ra));
		}
		rows.push_back(enc_list(r));
	}
	SafeNumeric<T> d;
	return enc_list({ enc(d.get()), enc_list(rows) });
}

static Val enum_ops() {
	const OracleEnum vals[] = { ORACLE_ENUM_NEG, ORACLE_ENUM_ZERO, ORACLE_ENUM_ONE, ORACLE_ENUM_BIG };
	std::vector<Val> rows;
	for (OracleEnum v : vals) {
		for (OracleEnum a : vals) {
			SafeNumeric<OracleEnum> n(v);
			const OracleEnum got = n.get();
			OracleEnum ret = n.exchange_if_greater(a);
			const OracleEnum after = n.get();
			SafeNumeric<OracleEnum> s(v);
			s.set(a);
			rows.push_back(enc_list({ enc(v), enc(a), enc(got), enc(ret), enc(after), enc(s.get()) }));
		}
	}
	SafeNumeric<OracleEnum> d;
	return enc_list({ enc(d.get()), enc_list(rows) });
}

#define FLAG_STEP(m_name, m_expr)                                                           \
	{                                                                                       \
		const Val ret = m_expr;                                                             \
		steps.push_back(enc_list({ enc_string(m_name), ret, enc_bool(f.is_set()) }));      \
	}

static Val flag_ops() {
	std::vector<Val> steps;
	SafeFlag d;
	SafeFlag t(true);
	steps.push_back(enc_list({ enc_string("default"), enc_bool(d.is_set()), enc_bool(t.is_set()) }));
	SafeFlag f;
	FLAG_STEP("set_if_clear", enc_bool(f.set_if_clear()));
	FLAG_STEP("set_if_clear", enc_bool(f.set_if_clear()));
	FLAG_STEP("clear_if_set", enc_bool(f.clear_if_set()));
	FLAG_STEP("clear_if_set", enc_bool(f.clear_if_set()));
	f.set();
	FLAG_STEP("set", enc_bool(true));
	f.set();
	FLAG_STEP("set", enc_bool(true));
	f.clear();
	FLAG_STEP("clear", enc_bool(true));
	f.clear();
	FLAG_STEP("clear", enc_bool(true));
	f.set_to(true);
	FLAG_STEP("set_to_true", enc_bool(true));
	f.set_to(true);
	FLAG_STEP("set_to_true", enc_bool(true));
	f.set_to(false);
	FLAG_STEP("set_to_false", enc_bool(true));
	f.set_to(false);
	FLAG_STEP("set_to_false", enc_bool(true));
	return enc_list(steps);
}

#define RC_STEP(m_name, m_expr)                                                            \
	{                                                                                      \
		const Val ret = m_expr;                                                            \
		steps.push_back(enc_list({ enc_string(m_name), ret, enc_uint(rc.get()) }));       \
	}

// Without DEV_ENABLED, unreferencing a zero count is not checked: the counter wraps.
static Val refcount_ops() {
	std::vector<Val> steps;
	SafeRefCount rc;
	RC_STEP("default", enc_bool(true));
	rc.init();
	RC_STEP("init()", enc_bool(true));
	RC_STEP("ref", enc_bool(rc.ref()));
	RC_STEP("refval", enc_uint(rc.refval()));
	RC_STEP("unref", enc_bool(rc.unref()));
	RC_STEP("unrefval", enc_uint(rc.unrefval()));
	RC_STEP("unref", enc_bool(rc.unref()));
	RC_STEP("ref", enc_bool(rc.ref()));
	RC_STEP("refval", enc_uint(rc.refval()));
	RC_STEP("unref", enc_bool(rc.unref()));
	RC_STEP("unrefval", enc_uint(rc.unrefval()));
	rc.init(5);
	RC_STEP("init(5)", enc_bool(true));
	RC_STEP("refval", enc_uint(rc.refval()));
	rc.init(UINT32_MAX);
	RC_STEP("init(UINT32_MAX)", enc_bool(true));
	RC_STEP("ref", enc_bool(rc.ref()));
	RC_STEP("refval", enc_uint(rc.refval()));
	rc.init(UINT32_MAX);
	RC_STEP("init(UINT32_MAX)", enc_bool(true));
	RC_STEP("refval", enc_uint(rc.refval()));
	rc.init(0);
	RC_STEP("init(0)", enc_bool(true));
	RC_STEP("unrefval", enc_uint(rc.unrefval()));
	return enc_list(steps);
}

template <typename T>
static Val layout(const char *p_name) {
	return enc_list({ enc_string(p_name), enc_uint(sizeof(T)), enc_uint(alignof(T)), enc_bool(std::is_trivially_destructible_v<T>) });
}

// The type-pun guarantee macros compile for these types.
SAFE_NUMERIC_TYPE_PUN_GUARANTEES(uint32_t)
SAFE_NUMERIC_TYPE_PUN_GUARANTEES(uint64_t)
SAFE_NUMERIC_TYPE_PUN_GUARANTEES(int)
SAFE_NUMERIC_TYPE_PUN_GUARANTEES(float)
SAFE_FLAG_TYPE_PUN_GUARANTEES

int main() {
	const char *U = "core/templates/safe_refcount";
	write(U, "numeric_u8", int_ops<uint8_t>());
	write(U, "numeric_i8", int_ops<int8_t>());
	write(U, "numeric_u16", int_ops<uint16_t>());
	write(U, "numeric_i16", int_ops<int16_t>());
	write(U, "numeric_u32", int_ops<uint32_t>());
	write(U, "numeric_i32", int_ops<int32_t>());
	write(U, "numeric_u64", int_ops<uint64_t>());
	write(U, "numeric_i64", int_ops<int64_t>());
	write(U, "numeric_usize", int_ops<size_t>());
	write(U, "numeric_f32", float_ops<float>());
	write(U, "numeric_f64", float_ops<double>());
	write(U, "numeric_enum", enum_ops());
	write(U, "flag", flag_ops());
	write(U, "refcount", refcount_ops());
	write(U, "layout", enc_list({ layout<SafeNumeric<uint8_t>>("SafeNumeric<uint8_t>"), layout<SafeNumeric<int16_t>>("SafeNumeric<int16_t>"), layout<SafeNumeric<uint32_t>>("SafeNumeric<uint32_t>"), layout<SafeNumeric<int>>("SafeNumeric<int>"), layout<SafeNumeric<uint64_t>>("SafeNumeric<uint64_t>"), layout<SafeNumeric<size_t>>("SafeNumeric<size_t>"), layout<SafeNumeric<float>>("SafeNumeric<float>"), layout<SafeNumeric<double>>("SafeNumeric<double>"), layout<SafeNumeric<OracleEnum>>("SafeNumeric<OracleEnum>"), layout<SafeFlag>("SafeFlag"), layout<SafeRefCount>("SafeRefCount") }));
	return 0;
}
