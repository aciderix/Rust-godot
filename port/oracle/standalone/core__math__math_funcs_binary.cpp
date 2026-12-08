// Standalone C++ oracle for core/math/math_funcs_binary (header-only constexpr code).
// Run: python3 port/oracle/run.py --cpp-standalone core/math/math_funcs_binary
//
// Inputs exclude C++ signed-overflow UB only (INT_MIN for `--p_number`, and signed
// values whose next power of two exceeds the type's max): see the Rust port for
// the documented behaviour on those (wrapping, the de facto C++ result).

#include "port_oracle_sa.h"

#include "core/math/math_funcs_binary.h"

#include <climits>

using namespace PortOracleSA;

static const uint64_t U64[] = {
	0ull, 1ull, 2ull, 3ull, 4ull, 5ull, 7ull, 8ull, 9ull, 15ull, 16ull, 17ull, 100ull, 127ull, 128ull, 129ull,
	1000ull, 1023ull, 1024ull, 1025ull, 65535ull, 65536ull, 65537ull, 0x7fffffffull, 0x80000000ull, 0x80000001ull,
	0xffffffffull, 0x100000000ull, 0x100000001ull, 0x3fffffffffffffffull, 0x4000000000000000ull,
	0x4000000000000001ull, 0x7fffffffffffffffull, 0x8000000000000000ull, 0x8000000000000001ull,
	0xfffffffffffffffeull, 0xffffffffffffffffull, 0x0123456789abcdefull
};
static const uint32_t U32[] = {
	0u, 1u, 2u, 3u, 4u, 5u, 7u, 8u, 9u, 15u, 16u, 17u, 100u, 127u, 128u, 129u, 1000u, 1023u, 1024u, 1025u,
	65535u, 65536u, 65537u, 0x3fffffffu, 0x40000000u, 0x40000001u, 0x7fffffffu, 0x80000000u, 0x80000001u,
	0xfffffffeu, 0xffffffffu, 0x89abcdefu
};
static const int64_t I64[] = {
	0, 1, 2, 3, 4, 5, 7, 8, 9, 100, 1023, 1024, 1025, 0x3fffffffffffffffll, 0x4000000000000000ll,
	-1, -2, -3, -4, -5, -8, -100, -1024, LLONG_MIN + 1, LLONG_MAX
};
static const int32_t I32[] = {
	0, 1, 2, 3, 4, 5, 7, 8, 9, 100, 1023, 1024, 1025, 0x3fffffff, 0x40000000,
	-1, -2, -3, -4, -5, -8, -100, -1024, INT_MIN + 1, INT_MAX
};

template <typename T>
static bool next_pow2_fits(T v) {
	// Signed: --v then ++ of an all-ones pattern must not exceed max.
	if constexpr (std::is_signed_v<T>) {
		return v != std::numeric_limits<T>::min() && v <= (std::numeric_limits<T>::max() >> 1) + 1;
	}
	return true;
}

template <typename T, size_t N>
static void templated(const char *p_suffix, const T (&p_vals)[N], Val (*p_enc)(T)) {
	std::vector<Val> is_p2, nearest, flog, nbits;
	for (T v : p_vals) {
		is_p2.push_back(enc_list({ p_enc(v), enc_bool(Math::is_power_of_2(v)) }));
		if (next_pow2_fits(v)) {
			nearest.push_back(enc_list({ p_enc(v), p_enc(Math::nearest_power_of_2_templated(v)) }));
		}
		flog.push_back(enc_list({ p_enc(v), p_enc(Math::floor_log2(v)) }));
		nbits.push_back(enc_list({ p_enc(v), p_enc(Math::get_num_bits(v)) }));
	}
	write("core/math/math_funcs_binary", (std::string("is_power_of_2_") + p_suffix).c_str(), enc_list(is_p2));
	write("core/math/math_funcs_binary", (std::string("nearest_power_of_2_templated_") + p_suffix).c_str(), enc_list(nearest));
	write("core/math/math_funcs_binary", (std::string("floor_log2_") + p_suffix).c_str(), enc_list(flog));
	write("core/math/math_funcs_binary", (std::string("get_num_bits_") + p_suffix).c_str(), enc_list(nbits));
}

static Val e_u64(uint64_t v) { return enc_uint(v); }
static Val e_u32(uint32_t v) { return enc_uint(v); }
static Val e_i64(int64_t v) { return enc_int(v); }
static Val e_i32(int32_t v) { return enc_int(v); }

int main() {
	{
		std::vector<Val> next, prev, closest, shift, nshift;
		for (uint64_t v : U64) {
			next.push_back(enc_list({ enc_uint(v), enc_uint(Math::next_power_of_2(v)) }));
			prev.push_back(enc_list({ enc_uint(v), enc_uint(Math::previous_power_of_2(v)) }));
			closest.push_back(enc_list({ enc_uint(v), enc_uint(Math::closest_power_of_2(v)) }));
			shift.push_back(enc_list({ enc_uint(v), enc_int(Math::get_shift_from_power_of_2(v)) }));
			nshift.push_back(enc_list({ enc_uint(v), enc_uint(Math::nearest_shift(v)) }));
		}
		write("core/math/math_funcs_binary", "next_power_of_2_u64", enc_list(next));
		write("core/math/math_funcs_binary", "previous_power_of_2_u64", enc_list(prev));
		write("core/math/math_funcs_binary", "closest_power_of_2_u64", enc_list(closest));
		write("core/math/math_funcs_binary", "get_shift_from_power_of_2_u64", enc_list(shift));
		write("core/math/math_funcs_binary", "nearest_shift_u64", enc_list(nshift));
	}
	{
		std::vector<Val> next, prev, closest, shift, nshift;
		for (uint32_t v : U32) {
			next.push_back(enc_list({ enc_uint(v), enc_uint(Math::next_power_of_2(v)) }));
			prev.push_back(enc_list({ enc_uint(v), enc_uint(Math::previous_power_of_2(v)) }));
			closest.push_back(enc_list({ enc_uint(v), enc_uint(Math::closest_power_of_2(v)) }));
			shift.push_back(enc_list({ enc_uint(v), enc_int(Math::get_shift_from_power_of_2(v)) }));
			nshift.push_back(enc_list({ enc_uint(v), enc_uint(Math::nearest_shift(v)) }));
		}
		write("core/math/math_funcs_binary", "next_power_of_2_u32", enc_list(next));
		write("core/math/math_funcs_binary", "previous_power_of_2_u32", enc_list(prev));
		write("core/math/math_funcs_binary", "closest_power_of_2_u32", enc_list(closest));
		write("core/math/math_funcs_binary", "get_shift_from_power_of_2_u32", enc_list(shift));
		write("core/math/math_funcs_binary", "nearest_shift_u32", enc_list(nshift));
	}
	templated("u64", U64, e_u64);
	templated("u32", U32, e_u32);
	templated("i64", I64, e_i64);
	templated("i32", I32, e_i32);
	return 0;
}
