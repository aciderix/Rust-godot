// Standalone C++ oracle for core/templates/hashfuncs, REAL_T_IS_DOUBLE variant:
// hash_murmur3_one_real() hashes doubles.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/hashfuncs
// oracle: defines -DREAL_T_IS_DOUBLE

#include "core__templates__hashfuncs_oracle.h"

static_assert(sizeof(real_t) == 8, "this variant must be built with REAL_T_IS_DOUBLE");

int main() {
	std::vector<Val> rows;
	for (uint64_t bits : F64_BITS) {
		for (uint32_t s : { uint32_t(5381), uint32_t(0), uint32_t(0xffffffff), uint32_t(HASH_MURMUR3_SEED), uint32_t(0xdeadbeef) }) {
			rows.push_back(enc_list({ enc_uint(bits), enc_uint(s), enc_uint(hash_murmur3_one_real(f64_from_bits(bits), s)) }));
		}
	}
	write(U, "double_murmur3_one_real", enc_list(rows));
	return 0;
}
