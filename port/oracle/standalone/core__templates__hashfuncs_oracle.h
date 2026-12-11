// Shared inputs of the standalone oracles core__templates__hashfuncs{,.double}.cpp (not an
// oracle program itself). hashfuncs.cpp is compiled into the program unchanged.
#pragma once

#include "port_oracle_sa.h"

#include "core/templates/hashfuncs.cpp"
#include "core/templates/pair.h"

#include <cstring>

using namespace PortOracleSA;

static const char *U = "core/templates/hashfuncs";

[[maybe_unused]] static Val enc_bytes(const std::vector<uint8_t> &p_v) {
	std::vector<Val> r;
	for (uint8_t x : p_v) {
		r.push_back(enc_uint(x));
	}
	return enc_list(r);
}

[[maybe_unused]] static float f32_from_bits(uint32_t p_bits) {
	float f;
	memcpy(&f, &p_bits, 4);
	return f;
}

[[maybe_unused]] static double f64_from_bits(uint64_t p_bits) {
	double d;
	memcpy(&d, &p_bits, 8);
	return d;
}

// Bit patterns: ±0, quiet/signaling/negative NaNs, ±inf, a denormal, ordinary values.
static const std::vector<uint32_t> F32_BITS = {
	0x00000000, 0x80000000, 0x7fc00000, 0xffc00000, 0x7f800001, 0x7fffffff, 0x7f800000,
	0xff800000, 0x00000001, 0x3fc00000, 0xbfc00000, 0x3f800000, 0x4049999a, 0xc2f6e979
};
static const std::vector<uint64_t> F64_BITS = {
	0x0000000000000000, 0x8000000000000000, 0x7ff8000000000000, 0xfff8000000000000,
	0x7ff0000000000001, 0x7fffffffffffffff, 0x7ff0000000000000, 0xfff0000000000000,
	0x0000000000000001, 0x3ff8000000000000, 0xbff8000000000000, 0x3ff0000000000000,
	0x400921fb54442d18, 0xc05edd2f1a9fbe77
};
static const std::vector<uint32_t> U32S = {
	0, 1, 2, 5381, 0x7F07C65, 0x7fffffff, 0x80000000, 0xdeadbeef, 0xffffffff, 123456789
};
static const std::vector<uint64_t> U64S = {
	0, 1, 5381, 0xffffffff, 0x100000000, 0x7fffffffffffffff, 0x8000000000000000,
	0xdeadbeefcafebabe, 0xffffffffffffffff, 12345678901234567
};
