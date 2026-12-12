// Shared helpers of the standalone oracles that compare long output streams (not an
// oracle program itself). Mirrored bit for bit by rust/crates/gd-parity/src/stream.rs.
//
// Inputs are NOT stored in the goldens: they come from a splitmix64 generator and fixed
// edge pools, which the Rust side regenerates. A case writes one token per output value
// ("hex bits" for floats, decimal for integers, 0/1 for booleans, "Z" for an input skipped
// because the C++ divides by zero, "nan*" for a NaN result of arithmetic, ADR-0017) and
// ends with "errors=<count of engine errors printed during the case>". The golden stores
// [token count, FNV-1a 64 of the whole stream (hex), the first HEAD tokens].
// Diagnostics: PORT_ORACLE_FULL=<dir> dumps each full stream to <dir>/<case>.txt.
#pragma once

#include "port_oracle_sa.h"

#include <array>
#include <cinttypes>
#include <cstdlib>
#include <cstring>
#include <string>
#include <type_traits>
#include <vector>

namespace PortOracleStream {

using namespace PortOracleSA;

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

inline double dbits(uint64_t p_b) {
	double d;
	memcpy(&d, &p_b, 8);
	return d;
}
inline float fbits(uint32_t p_b) {
	float f;
	memcpy(&f, &p_b, 4);
	return f;
}

inline const double P10[25] = { 1e-12, 1e-11, 1e-10, 1e-9, 1e-8, 1e-7, 1e-6, 1e-5, 1e-4, 1e-3, 1e-2, 1e-1, 1e0,
	1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12 };

// Full pools (the same values as the math_funcs oracle).
inline std::vector<double> pool_d() {
	return { 0.0, -0.0, 0.5, -0.5, 1.0, -1.0, 1.5, -2.5, 3.0, 3.1415926535897932384626433833,
		-3.1415926535897932384626433833, 6.2831853071795864769252867666, 1e-7, -1e-7, 1e-310, -1e-310, 1e300,
		-1e300, 123456.789, -98765.4321, dbits(0x7ff0000000000000ull), dbits(0xfff0000000000000ull),
		dbits(0x7ff8000000000000ull), dbits(0xfff8000000000000ull), 2.0, 0.9999, -0.0001, 1e-5, 4.0,
		2147483648.0, -2147483649.0, 3e9, 1e20, 1.7976931348623157e308, 2.2250738585072014e-308, 5e-324, 0.1,
		0.25, 0.125, 1e-13, 1e-9, 1.0000001, 0.99999 };
}
inline std::vector<float> pool_f() {
	std::vector<float> r;
	for (double d : pool_d()) {
		r.push_back((float)d);
	}
	for (float f : { 3.4028234663852886e38f, 1.1754943508222875e-38f, fbits(1), 16777217.0f, 2147483520.0f, -2147483904.0f }) {
		r.push_back(f);
	}
	return r;
}
// Edge pools, crossed exhaustively for tuples of 3 and 4 values.
inline std::vector<double> edge_d() {
	return { 0.0, -0.0, 1.0, -1.0, 0.5, -2.5, 1e30, 1e-40, dbits(0x7ff0000000000000ull), dbits(0xfff0000000000000ull),
		dbits(0x7ff8000000000000ull) };
}
inline std::vector<float> edge_f() {
	std::vector<float> r;
	for (double d : edge_d()) {
		r.push_back((float)d);
	}
	return r;
}

inline const std::vector<int32_t> I32 = { 0, 1, -1, 2, -2, 3, -3, 7, -7, 64, 1023, 1024, INT32_MAX, INT32_MIN,
	INT32_MAX - 1, INT32_MIN + 1, 100000, -100000 };
inline const std::vector<int32_t> I32_EDGE = { 0, 1, -1, 2, -7, INT32_MAX, INT32_MIN, INT32_MIN + 1 };
inline const std::vector<int64_t> I64 = { 0, 1, -1, 2, -2, 3, -3, 7, -7, 64, 1023, 1024, INT64_MAX, INT64_MIN,
	INT64_MAX - 1, INT64_MIN + 1, INT32_MAX, INT32_MIN, 4294967296ll, -4294967296ll };

template <typename T>
T rnd_real(Rng &p_r, const std::vector<T> &p_pool) {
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
T rnd_int(Rng &p_r, const std::vector<T> &p_pool) {
	uint64_t u = p_r.next();
	if (u & 1) {
		return p_pool[(u >> 1) % p_pool.size()];
	}
	return (T)p_r.next();
}

// Every tuple of p_cross^N (first index slowest), then p_random tuples drawn from p_full
// with p_rnd and Rng(p_seed).
template <typename T, size_t N, typename R>
std::vector<std::array<T, N>> tuples(const std::vector<T> &p_full, const std::vector<T> &p_cross, size_t p_random, uint64_t p_seed, R p_rnd) {
	std::vector<std::array<T, N>> v;
	if (!p_cross.empty()) {
		size_t total = 1;
		for (size_t k = 0; k < N; k++) {
			total *= p_cross.size();
		}
		for (size_t i = 0; i < total; i++) {
			std::array<T, N> t;
			size_t rest = i;
			for (size_t k = N; k-- > 0;) {
				t[k] = p_cross[rest % p_cross.size()];
				rest /= p_cross.size();
			}
			v.push_back(t);
		}
	}
	Rng r(p_seed);
	for (size_t i = 0; i < p_random; i++) {
		std::array<T, N> t;
		for (size_t k = 0; k < N; k++) {
			t[k] = p_rnd(r, p_full);
		}
		v.push_back(t);
	}
	return v;
}

// Real tuples: N == 1: pool + 200 random; N == 2: pool^2 + 1000 random; N == 3 or 4:
// edge^N + 4000 random; N >= 5: 4000 random. Seed: N.
template <typename T, size_t N>
std::vector<std::array<T, N>> real_tuples() {
	static_assert(std::is_floating_point_v<T>);
	std::vector<T> full;
	if constexpr (std::is_same_v<T, double>) {
		full = pool_d();
	} else {
		full = pool_f();
	}
	std::vector<T> edge;
	for (double d : edge_d()) {
		edge.push_back((T)d);
	}
	if constexpr (N == 1) {
		return tuples<T, N>(full, full, 200, N, rnd_real<T>);
	} else if constexpr (N == 2) {
		return tuples<T, N>(full, full, 1000, N, rnd_real<T>);
	} else if constexpr (N <= 4) {
		return tuples<T, N>(full, edge, 4000, N, rnd_real<T>);
	} else {
		return tuples<T, N>(full, {}, 4000, N, rnd_real<T>);
	}
}

// int32 tuples: N <= 3: I32^N + 2000 random; N == 4: I32_EDGE^4 + 4000 random; N >= 5:
// 8000 random. Seed: 100 + N.
template <size_t N>
std::vector<std::array<int32_t, N>> i32_tuples() {
	if constexpr (N <= 3) {
		return tuples<int32_t, N>(I32, I32, 2000, 100 + N, rnd_int<int32_t>);
	} else if constexpr (N == 4) {
		std::vector<std::array<int32_t, N>> v = tuples<int32_t, N>(I32, I32_EDGE, 0, 0, rnd_int<int32_t>);
		std::vector<std::array<int32_t, N>> r = tuples<int32_t, N>(I32, {}, 4000, 100 + N, rnd_int<int32_t>);
		v.insert(v.end(), r.begin(), r.end());
		return v;
	} else {
		return tuples<int32_t, N>(I32, {}, 8000, 100 + N, rnd_int<int32_t>);
	}
}

// Count of engine errors printed during the current case (the oracle's _err_print_error
// increments it).
inline int error_count = 0;

struct Out {
	const char *unit;
	size_t head;
	std::vector<std::string> toks;
	// Arithmetic results: a NaN is compared by class only, token "nan*" (ADR-0017).
	bool nan_class = true;

	explicit Out(const char *p_unit, size_t p_head = 400) :
			unit(p_unit), head(p_head) {}

	void tok(const std::string &p_t) { toks.push_back(p_t); }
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
	template <typename T>
	void put(T p_v) {
		if constexpr (std::is_same_v<T, double>) {
			d(p_v);
		} else if constexpr (std::is_same_v<T, float>) {
			f(p_v);
		} else if constexpr (std::is_same_v<T, bool>) {
			b(p_v);
		} else if constexpr (std::is_signed_v<T>) {
			i(p_v);
		} else {
			u(p_v);
		}
	}
	void emit(const std::string &p_case) {
		tok("errors=" + std::to_string(error_count));
		error_count = 0;
		std::string all, first;
		for (size_t k = 0; k < toks.size(); k++) {
			all += (k ? " " : "") + toks[k];
			if (k < head) {
				first += (k ? " " : "") + toks[k];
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
		write(unit, p_case.c_str(), enc_list({ enc_uint(toks.size()), enc_string(hs), enc_string(first) }));
		toks.clear();
	}
};

} // namespace PortOracleStream
