#pragma once

// Oracle cases for unit core/typedefs (SIGN/MIN/MAX/CLAMP/BSWAP*): templates and
// inline helpers that scripts cannot call directly.

#include "port_oracle.h"

#include "core/typedefs.h"
#include "tests/test_macros.h"

#include <cmath>
#include <limits>

namespace TestPortOracleCoreTypedefs {

TEST_CASE("[Oracle][core/typedefs] SIGN MIN MAX CLAMP" * doctest::skip()) {
	using PortOracle::enc_float;
	using PortOracle::enc_int;
	using PortOracle::enc_list;
	const double nan = std::numeric_limits<double>::quiet_NaN();
	const double inf = std::numeric_limits<double>::infinity();
	const double fvals[] = { 0.0, -0.0, 1.5, -1.5, inf, -inf, nan, 1e-310, -1e-310 };
	const int64_t ivals[] = { 0, 1, -1, INT64_MAX, INT64_MIN };

	Array sign_f, sign_i, min_f, max_f, clamp_f, min_i, max_i, clamp_i;
	for (double a : fvals) {
		sign_f.push_back(enc_list(Array::make(enc_float(a), enc_float(SIGN(a)))));
		for (double b : fvals) {
			min_f.push_back(enc_list(Array::make(enc_float(a), enc_float(b), enc_float(MIN(a, b)))));
			max_f.push_back(enc_list(Array::make(enc_float(a), enc_float(b), enc_float(MAX(a, b)))));
			for (double c : fvals) {
				clamp_f.push_back(enc_list(Array::make(enc_float(a), enc_float(b), enc_float(c), enc_float(CLAMP(a, b, c)))));
			}
		}
	}
	for (int64_t a : ivals) {
		sign_i.push_back(enc_list(Array::make(enc_int(a), enc_int(SIGN(a)))));
		for (int64_t b : ivals) {
			min_i.push_back(enc_list(Array::make(enc_int(a), enc_int(b), enc_int(MIN(a, b)))));
			max_i.push_back(enc_list(Array::make(enc_int(a), enc_int(b), enc_int(MAX(a, b)))));
			for (int64_t c : ivals) {
				clamp_i.push_back(enc_list(Array::make(enc_int(a), enc_int(b), enc_int(c), enc_int(CLAMP(a, b, c)))));
			}
		}
	}
	PortOracle::write("core/typedefs", "sign_f64", enc_list(sign_f));
	PortOracle::write("core/typedefs", "sign_i64", enc_list(sign_i));
	PortOracle::write("core/typedefs", "min_f64", enc_list(min_f));
	PortOracle::write("core/typedefs", "max_f64", enc_list(max_f));
	PortOracle::write("core/typedefs", "clamp_f64", enc_list(clamp_f));
	PortOracle::write("core/typedefs", "min_i64", enc_list(min_i));
	PortOracle::write("core/typedefs", "max_i64", enc_list(max_i));
	PortOracle::write("core/typedefs", "clamp_i64", enc_list(clamp_i));
}

TEST_CASE("[Oracle][core/typedefs] BSWAP" * doctest::skip()) {
	using PortOracle::enc_list;
	using PortOracle::enc_uint;
	const uint64_t vals[] = { 0ull, 1ull, 0x0123456789abcdefull, 0xffffffffffffffffull, 0x8000000000000000ull, 0x00ff00ff00ff00ffull };
	Array b16, b32, b64;
	for (uint64_t v : vals) {
		b16.push_back(enc_list(Array::make(enc_uint(uint16_t(v)), enc_uint(BSWAP16(uint16_t(v))))));
		b32.push_back(enc_list(Array::make(enc_uint(uint32_t(v)), enc_uint(BSWAP32(uint32_t(v))))));
		b64.push_back(enc_list(Array::make(enc_uint(v), enc_uint(BSWAP64(v)))));
	}
	PortOracle::write("core/typedefs", "bswap16", enc_list(b16));
	PortOracle::write("core/typedefs", "bswap32", enc_list(b32));
	PortOracle::write("core/typedefs", "bswap64", enc_list(b64));
}

} // namespace TestPortOracleCoreTypedefs
