// Standalone C++ oracle for core/templates/rid (the 5 [RID] doctest TEST_CASEs of
// tests/core/templates/test_rid.cpp are ported as cpp_doctest_* tests).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/rid
//
// Rows per id: [id, is_valid, is_null, get_local_index, get_id, hash(),
// HashMapHasherDefault::hash]; the six comparisons of every pair; the default RID and
// is_zero_constructible.

#include "port_oracle_sa.h"

#include "core/templates/rid.h"

using namespace PortOracleSA;

static const char *U = "core/templates/rid";

static const uint64_t IDS[] = { 0, 1, 2, 0xffffffff, 0x100000000, 0x100000001, 0x8000000000000000, 0xffffffffffffffff };

int main() {
	std::vector<Val> rows;
	for (uint64_t v : IDS) {
		RID r = RID::from_uint64(v);
		rows.push_back(enc_list({ enc_uint(v), enc_bool(r.is_valid()), enc_bool(r.is_null()), enc_uint(r.get_local_index()), enc_uint(r.get_id()), enc_uint(r.hash()), enc_uint(HashMapHasherDefault::hash(r)) }));
	}
	write(U, "ids", enc_list(rows));

	std::vector<Val> cmp;
	for (uint64_t x : IDS) {
		for (uint64_t y : IDS) {
			RID a = RID::from_uint64(x), b = RID::from_uint64(y);
			cmp.push_back(enc_list({ enc_bool(a == b), enc_bool(a != b), enc_bool(a < b), enc_bool(a <= b), enc_bool(a > b), enc_bool(a >= b), enc_bool(HashMapComparatorDefault<RID>::compare(a, b)) }));
		}
	}
	write(U, "comparisons", enc_list(cmp));

	RID def;
	write(U, "default", enc_list({ enc_uint(def.get_id()), enc_bool(def.is_null()), enc_bool(is_zero_constructible_v<RID>) }));
	return 0;
}
