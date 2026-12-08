// Standalone C++ oracle for core/math/math_funcs: every Math:: scalar function, every
// overload (double, float, int8…int64, uint32/64), on deterministic inputs.
// Run: python3 port/oracle/run.py --cpp-standalone core/math/math_funcs
//
// Inputs are NOT stored: they come from a splitmix64 generator + fixed edge-value pools
// that the Rust test (rust/crates/gd-core/tests/core__math__math_funcs.rs) reimplements
// bit for bit. Each case stores, for its output token stream ("hex bits" for floats,
// decimal for integers, 0/1 for booleans; "X" = input skipped because it crashes the
// C++ engine, ADR-0016; "Z" = integer division by zero, not called; "nan*" = a NaN
// result of a real function, compared by class only, ADR-0017):
//   [token count, FNV-1a 64 of the whole stream (hex), the first HEAD tokens].
// Diagnostics: PORT_ORACLE_FULL=<dir> also dumps each full stream to <dir>/<case>.txt;
// the Rust test then reports the first differing token with its inputs.
// The RNG part of math_funcs (rand, seed, randomize, random, randfn) belongs with
// core/math/random_pcg and is not covered here.

#include "port_oracle_sa.h"

#include "core/math/math_funcs.cpp"
#include "thirdparty/misc/pcg.cpp"

#include <array>
#include <cinttypes>
#include <cstring>

// math_funcs.cpp's `static RandomPCG default_rand` needs these (random_pcg.cpp pulls in
// OS): constructor copied from random_pcg.cpp; the others are never called here.
RandomPCG::RandomPCG(uint64_t p_seed, uint64_t p_inc) :
		pcg(), current_inc(p_inc) {
	seed(p_seed);
}
void RandomPCG::randomize() { abort(); }
double RandomPCG::random(double, double) { abort(); }
float RandomPCG::random(float, float) { abort(); }
int RandomPCG::random(int, int) { abort(); }

using namespace PortOracleSA;

// Error capture (ERR_FAIL_* in posmod / larger_prime).
static std::vector<Val> errors;
static int error_count = 0;
void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool, ErrorHandlerType) {
	error_count++;
	errors.push_back(enc_list({ enc_string(p_function), enc_string(p_error), enc_string("") }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool, ErrorHandlerType) {
	error_count++;
	errors.push_back(enc_list({ enc_string(p_function), enc_string(p_error), enc_string(p_message) }));
}
void _err_print_index_error(const char *, const char *, int, int64_t, int64_t, const char *, const char *, const char *, bool, bool) { abort(); }
void _err_flush_stdout() {}

static const char *UNIT = "core/math/math_funcs";
static const size_t HEAD = 400;

struct Rng {
	uint64_t s;
	explicit Rng(uint64_t p_seed) :
			s(p_seed) {}
	uint64_t next() {
		uint64_t z = (s += 0x9E3779B97F4A7C15ull);
		z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ull;
		z = (z ^ (z >> 27)) * 0x94D049BB133111EBull;
		return z ^ (z >> 31);
	}
};

static double dbits(uint64_t p_b) {
	double d;
	memcpy(&d, &p_b, 8);
	return d;
}
static float fbits(uint32_t p_b) {
	float f;
	memcpy(&f, &p_b, 4);
	return f;
}

static const double P10[25] = { 1e-12, 1e-11, 1e-10, 1e-9, 1e-8, 1e-7, 1e-6, 1e-5, 1e-4, 1e-3, 1e-2, 1e-1, 1e0,
	1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12 };

static std::vector<double> pool_d() {
	return { 0.0, -0.0, 0.5, -0.5, 1.0, -1.0, 1.5, -2.5, 3.0, Math::PI, -Math::PI, Math::TAU, 1e-7, -1e-7,
		1e-310, -1e-310, 1e300, -1e300, 123456.789, -98765.4321, dbits(0x7ff0000000000000ull),
		dbits(0xfff0000000000000ull), dbits(0x7ff8000000000000ull), dbits(0xfff8000000000000ull), 2.0, 0.9999,
		-0.0001, 1e-5, 4.0, 2147483648.0, -2147483649.0, 3e9, 1e20, 1.7976931348623157e308,
		2.2250738585072014e-308, 5e-324, 0.1, 0.25, 0.125, 1e-13, 1e-9, 1.0000001, 0.99999 };
}
static std::vector<float> pool_f() {
	std::vector<float> r;
	for (double d : pool_d()) {
		r.push_back((float)d);
	}
	for (float f : { 3.4028234663852886e38f, 1.1754943508222875e-38f, fbits(1), 16777217.0f, 2147483520.0f, -2147483904.0f }) {
		r.push_back(f);
	}
	return r;
}

template <typename T>
static T rnd_real(Rng &p_r, const std::vector<T> &p_pool) {
	uint64_t u = p_r.next();
	if (u & 1) {
		return p_pool[(u >> 1) % p_pool.size()];
	}
	double m = (double)(p_r.next() >> 11) * 0x1p-53;
	double v = m * P10[(u >> 2) % 25];
	if ((u >> 1) & 1) {
		v = -v;
	}
	return (T)v;
}

template <typename T>
static T rnd_int(Rng &p_r, const std::vector<T> &p_pool) {
	uint64_t u = p_r.next();
	if (u & 1) {
		return p_pool[(u >> 1) % p_pool.size()];
	}
	return (T)p_r.next();
}

// Unary: pool + 200 random; binary: pool x pool + 1000 random; N >= 3: 4000 random.
template <typename T, size_t N, typename R>
static std::vector<std::array<T, N>> inputs(const std::vector<T> &p_pool, R p_rnd) {
	std::vector<std::array<T, N>> v;
	Rng r(N);
	if constexpr (N == 1) {
		for (T a : p_pool) {
			v.push_back({ a });
		}
		for (int i = 0; i < 200; i++) {
			v.push_back({ p_rnd(r, p_pool) });
		}
	} else if constexpr (N == 2) {
		for (T a : p_pool) {
			for (T b : p_pool) {
				v.push_back({ a, b });
			}
		}
		for (int i = 0; i < 1000; i++) {
			std::array<T, N> t;
			for (size_t k = 0; k < N; k++) {
				t[k] = p_rnd(r, p_pool);
			}
			v.push_back(t);
		}
	} else {
		for (int i = 0; i < 4000; i++) {
			std::array<T, N> t;
			for (size_t k = 0; k < N; k++) {
				t[k] = p_rnd(r, p_pool);
			}
			v.push_back(t);
		}
	}
	return v;
}

struct Out {
	std::vector<std::string> toks;
	size_t n = 0;
	void tok(const std::string &p_t) {
		toks.push_back(p_t);
		n++;
	}
	// Real-function cases: a NaN result is compared by class only, token "nan*" (ADR-0017).
	bool nan_class = false;
	void d(double p_v) {
		if (nan_class && p_v != p_v) {
			tok("nan*");
			return;
		}
		uint64_t b;
		memcpy(&b, &p_v, 8);
		char s[20];
		snprintf(s, sizeof(s), "%016" PRIx64, b);
		tok(s);
	}
	void f(float p_v) {
		if (nan_class && p_v != p_v) {
			tok("nan*");
			return;
		}
		uint32_t b;
		memcpy(&b, &p_v, 4);
		char s[12];
		snprintf(s, sizeof(s), "%08" PRIx32, b);
		tok(s);
	}
	void b(bool p_v) { tok(p_v ? "1" : "0"); }
	void i(int64_t p_v) {
		char s[24];
		snprintf(s, sizeof(s), "%" PRId64, p_v);
		tok(s);
	}
	void u(uint64_t p_v) {
		char s[24];
		snprintf(s, sizeof(s), "%" PRIu64, p_v);
		tok(s);
	}
	void emit(const std::string &p_case) {
		tok("errors=" + std::to_string(error_count));
		error_count = 0;
		errors.clear();
		std::string all, head;
		for (size_t k = 0; k < n; k++) {
			all += (k ? " " : "") + toks[k];
			if (k < HEAD) {
				head += (k ? " " : "") + toks[k];
			}
		}
		uint64_t h = 0xcbf29ce484222325ull;
		for (unsigned char c : all) {
			h = (h ^ c) * 0x100000001b3ull;
		}
		char hs[20];
		snprintf(hs, sizeof(hs), "%016" PRIx64, h);
		// Diagnostics only (never committed): PORT_ORACLE_FULL=<dir> dumps whole streams.
		if (const char *dir = getenv("PORT_ORACLE_FULL")) {
			FILE *fp = fopen((std::string(dir) + "/" + p_case + ".txt").c_str(), "w");
			if (fp) {
				fputs(all.c_str(), fp);
				fclose(fp);
			}
		}
		write(UNIT, p_case.c_str(), enc_list({ enc_uint(n), enc_string(hs), enc_string(head) }));
	}
};

template <typename T>
static void put(Out &o, T v) {
	if constexpr (std::is_same_v<T, double>) {
		o.d(v);
	} else if constexpr (std::is_same_v<T, float>) {
		o.f(v);
	} else if constexpr (std::is_same_v<T, bool>) {
		o.b(v);
	} else if constexpr (std::is_signed_v<T>) {
		o.i(v);
	} else {
		o.u(v);
	}
}

template <typename T, size_t N, typename F>
static void real_case(const std::string &p_name, F p_f) {
	std::vector<T> p;
	if constexpr (std::is_same_v<T, double>) {
		p = pool_d();
	} else {
		p = pool_f();
	}
	Out o;
	o.nan_class = true; // ADR-0017
	for (const auto &a : inputs<T, N>(p, rnd_real<T>)) {
		p_f(o, a);
	}
	o.emit(p_name + (std::is_same_v<T, double> ? "_f64" : "_f32"));
}

// Both overloads of a real function; `F` is a generic lambda over the array.
template <size_t N, typename F>
static void both(const std::string &p_name, F p_f) {
	real_case<double, N>(p_name, p_f);
	real_case<float, N>(p_name, p_f);
}

#define U1(m_name) both<1>(#m_name, [](Out &o, const auto &a) { put(o, Math::m_name(a[0])); })
#define U2(m_name) both<2>(#m_name, [](Out &o, const auto &a) { put(o, Math::m_name(a[0], a[1])); })
#define U3(m_name) both<3>(#m_name, [](Out &o, const auto &a) { put(o, Math::m_name(a[0], a[1], a[2])); })
#define U5(m_name) both<5>(#m_name, [](Out &o, const auto &a) { put(o, Math::m_name(a[0], a[1], a[2], a[3], a[4])); })
#define U8(m_name) both<8>(#m_name, [](Out &o, const auto &a) { put(o, Math::m_name(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7])); })

static const std::vector<int32_t> I32 = { 0, 1, -1, 2, -2, 3, -3, 7, -7, 64, 1023, 1024, INT32_MAX, INT32_MIN,
	INT32_MAX - 1, INT32_MIN + 1, 100000, -100000 };
static const std::vector<uint32_t> U32 = { 0, 1, 2, 3, 7, 64, 1023, 1024, UINT32_MAX, UINT32_MAX - 1, 0x80000000u, 100000 };
static const std::vector<int64_t> I64 = { 0, 1, -1, 2, -2, 3, -3, 7, -7, 64, 1023, 1024, INT64_MAX, INT64_MIN,
	INT64_MAX - 1, INT64_MIN + 1, INT32_MAX, INT32_MIN, 4294967296ll, -4294967296ll };
static const std::vector<uint64_t> U64 = { 0, 1, 2, 3, 7, 64, 1024, UINT64_MAX, UINT64_MAX - 1, 0x8000000000000000ull, 4294967296ull };

// Integer cases: pool x pool (+ pool^3 for N == 3) + 2000 random tuples.
template <typename T, size_t N>
static std::vector<std::array<T, N>> int_inputs(const std::vector<T> &p_pool) {
	std::vector<std::array<T, N>> v;
	if constexpr (N == 1) {
		for (T a : p_pool) {
			v.push_back({ a });
		}
	} else if constexpr (N == 2) {
		for (T a : p_pool) {
			for (T b : p_pool) {
				v.push_back({ a, b });
			}
		}
	} else {
		for (T a : p_pool) {
			for (T b : p_pool) {
				for (T c : p_pool) {
					v.push_back({ a, b, c });
				}
			}
		}
	}
	Rng r(100 + N);
	for (int i = 0; i < 2000; i++) {
		std::array<T, N> t;
		for (size_t k = 0; k < N; k++) {
			t[k] = rnd_int(r, p_pool);
		}
		v.push_back(t);
	}
	return v;
}

template <typename T>
static bool signed_div_overflows(T p_num, T p_den) {
	return std::is_signed_v<T> && p_den == -1 && p_num == std::numeric_limits<T>::min();
}

template <typename T>
static void division_cases(const char *p_suffix, const std::vector<T> &p_pool) {
	Out o;
	for (const auto &a : int_inputs<T, 2>(p_pool)) {
		if (a[1] == 0) {
			o.tok("Z");
			continue;
		}
		if constexpr (std::is_signed_v<T>) {
			// (p_num + p_den + offset) computed with wrapping, as the C++ build does.
			using UT = std::make_unsigned_t<T>;
			T offset = (a[0] < 0 && a[1] < 0) ? 1 : -1;
			T sum = (T)((UT)a[0] + (UT)a[1] + (UT)offset);
			if (signed_div_overflows(sum, a[1])) {
				o.tok("X");
				continue;
			}
		}
		put(o, Math::division_round_up(a[0], a[1]));
	}
	o.emit(std::string("division_round_up_") + p_suffix);
	if constexpr (std::is_signed_v<T>) {
		Out d, m;
		for (const auto &a : int_inputs<T, 2>(p_pool)) {
			if (a[1] == 0) {
				d.tok("Z");
				m.tok("Z");
				continue;
			}
			put(d, Math::division_no_overflow(a[0], a[1]));
			put(m, Math::modulo_no_overflow(a[0], a[1]));
		}
		d.emit(std::string("division_no_overflow_") + p_suffix);
		m.emit(std::string("modulo_no_overflow_") + p_suffix);
	}
}

int main() {
	U1(sin);
	U1(cos);
	U1(tan);
	U1(sinh);
	U1(sinc);
	U1(sincn);
	U1(cosh);
	U1(tanh);
	U1(asin);
	U1(acos);
	U1(atan);
	U2(atan2);
	U1(asinh);
	U1(acosh);
	U1(atanh);
	U1(sqrt);
	U2(fmod);
	both<1>("modf", [](Out &o, const auto &a) {
		auto y = a[0];
		auto f = Math::modf(a[0], &y);
		put(o, f);
		put(o, y);
	});
	U1(floor);
	U1(ceil);
	U2(pow);
	U1(log);
	U1(log1p);
	U1(log2);
	U1(exp);
	U1(abs);
	U1(is_nan);
	U1(is_inf);
	U1(is_finite);
	U2(fposmod);
	U2(fposmodp);
	U1(deg_to_rad);
	U1(rad_to_deg);
	U3(lerp);
	U5(cubic_interpolate);
	U5(cubic_interpolate_angle);
	U8(cubic_interpolate_in_time);
	U8(cubic_interpolate_angle_in_time);
	U5(bezier_interpolate);
	U5(bezier_derivative);
	U2(angle_difference);
	U3(lerp_angle);
	U3(inverse_lerp);
	U5(remap);
	both<3>("is_equal_approx_tol", [](Out &o, const auto &a) { put(o, Math::is_equal_approx(a[0], a[1], a[2])); });
	U2(is_equal_approx);
	U1(is_zero_approx);
	U2(is_same);
	U3(smoothstep);
	U3(move_toward);
	U3(rotate_toward);
	U1(linear_to_db);
	U1(db_to_linear);
	U1(round);
	U3(wrapf);
	U1(fract);
	U2(pingpong);

	// double only (math_funcs.cpp).
	real_case<double, 2>("ease", [](Out &o, const auto &a) { put(o, Math::ease(a[0], a[1])); });
	real_case<double, 1>("step_decimals", [](Out &o, const auto &a) { o.i(Math::step_decimals(a[0])); });
	real_case<double, 1>("range_step_decimals", [](Out &o, const auto &a) { o.i(Math::range_step_decimals(a[0])); });
	real_case<double, 2>("snapped", [](Out &o, const auto &a) { put(o, Math::snapped(a[0], a[1])); });

	// float only.
	real_case<float, 1>("fast_ftoi", [](Out &o, const auto &a) { o.i(Math::fast_ftoi(a[0])); });
	real_case<float, 3>("snap_scalar", [](Out &o, const auto &a) { put(o, Math::snap_scalar(a[0], a[1], a[2])); });
	real_case<float, 4>("snap_scalar_separation", [](Out &o, const auto &a) { put(o, Math::snap_scalar_separation(a[0], a[1], a[2], a[3])); });

	// Integer abs: int8/int16 exhaustive, int32/int64 pool + random.
	{
		Out o8, o16;
		for (int v = INT8_MIN; v <= INT8_MAX; v++) {
			o8.i(Math::abs((int8_t)v));
		}
		for (int v = INT16_MIN; v <= INT16_MAX; v++) {
			o16.i(Math::abs((int16_t)v));
		}
		o8.emit("abs_i8");
		o16.emit("abs_i16");
		Out o32, o64;
		for (const auto &a : int_inputs<int32_t, 1>(I32)) {
			o32.i(Math::abs(a[0]));
		}
		for (const auto &a : int_inputs<int64_t, 1>(I64)) {
			o64.i(Math::abs(a[0]));
		}
		o32.emit("abs_i32");
		o64.emit("abs_i64");
	}

	division_cases<int32_t>("i32", I32);
	division_cases<uint32_t>("u32", U32);
	division_cases<int64_t>("i64", I64);
	division_cases<uint64_t>("u64", U64);

	{
		Out o;
		for (const auto &a : int_inputs<int64_t, 2>(I64)) {
			if (signed_div_overflows(a[0], a[1])) {
				o.tok("X"); // SIGFPE in C++ (ADR-0016)
				continue;
			}
			o.i(Math::posmod(a[0], a[1]));
		}
		o.emit("posmod_i64");
	}
	{
		Out o;
		for (const auto &a : int_inputs<int64_t, 3>(I64)) {
			int64_t range = (int64_t)((uint64_t)a[2] - (uint64_t)a[1]);
			int64_t diff = (int64_t)((uint64_t)a[0] - (uint64_t)a[1]);
			if (range != 0 && signed_div_overflows(diff, range)) {
				o.tok("X"); // SIGFPE in C++ (ADR-0016)
				continue;
			}
			o.i(Math::wrapi(a[0], a[1], a[2]));
		}
		o.emit("wrapi");
	}
	{
		Out o;
		std::vector<uint32_t> pool = U32;
		for (uint32_t v : { 4u, 5u, 6u, 12u, 13u, 1610612740u, 1610612741u, 1610612742u }) {
			pool.push_back(v);
		}
		for (const auto &a : int_inputs<uint32_t, 1>(pool)) {
			o.u(Math::larger_prime(a[0]));
		}
		o.emit("larger_prime");
	}

	// Half floats: exhaustive over the 65536 half patterns; make_half_float over the
	// float pool + 100000 random bit patterns.
	{
		Out hb, hf, hp;
		for (uint32_t h = 0; h <= 0xffff; h++) {
			uint16_t hh = (uint16_t)h;
			hb.u(Math::halfbits_to_floatbits(hh));
			hf.f(Math::half_to_float(hh));
			hp.f(Math::halfptr_to_float(&hh));
		}
		hb.emit("halfbits_to_floatbits");
		hf.emit("half_to_float");
		hp.emit("halfptr_to_float");
		Out mh;
		for (float f : pool_f()) {
			mh.u(Math::make_half_float(f));
		}
		Rng r(77);
		for (int i = 0; i < 100000; i++) {
			mh.u(Math::make_half_float(fbits((uint32_t)r.next())));
		}
		mh.emit("make_half_float");
	}

	// Error paths, in order: posmod(5, 0), larger_prime(1610612741), larger_prime(UINT32_MAX).
	{
		std::vector<Val> rets;
		rets.push_back(enc_int(Math::posmod(5, 0)));
		rets.push_back(enc_uint(Math::larger_prime(1610612741u)));
		rets.push_back(enc_uint(Math::larger_prime(UINT32_MAX)));
		write(UNIT, "error_paths", enc_list({ enc_list(rets), enc_list(errors) }));
		errors.clear();
		error_count = 0;
	}
	return 0;
}
