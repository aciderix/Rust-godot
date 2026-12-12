// Standalone C++ oracle for core/object/object_id.
// Run: python3 port/oracle/run.py --cpp-standalone core/object/object_id
//
// Rows per id: [id, is_ref_counted, is_valid, is_null, (uint64_t), (int64_t), hash(),
// HashMapHasherDefault::hash]; constructions and assignments from signed and unsigned
// values; the comparisons of every pair; is_zero_constructible.

#include "port_oracle_sa.h"

#include "core/object/object_id.h"

using namespace PortOracleSA;

static const char *U = "core/object/object_id";

static const uint64_t IDS[] = { 0, 1, 2, 12345, 0x7fffffffffffffff, 0x8000000000000000, 0x8000000000000005, 0xffffffffffffffff };

int main() {
	std::vector<Val> rows;
	for (uint64_t v : IDS) {
		ObjectID id(v);
		rows.push_back(enc_list({ enc_uint(v), enc_bool(id.is_ref_counted()), enc_bool(id.is_valid()), enc_bool(id.is_null()), enc_uint((uint64_t)id), enc_int((int64_t)id), enc_uint(id.hash()), enc_uint(HashMapHasherDefault::hash(id)) }));
	}
	write(U, "ids", enc_list(rows));

	std::vector<Val> ctor;
	ObjectID def;
	ctor.push_back(enc_uint((uint64_t)def));
	ctor.push_back(enc_uint((uint64_t)ObjectID(int64_t(-1))));
	ctor.push_back(enc_uint((uint64_t)ObjectID(int64_t(-9223372036854775807LL - 1))));
	ctor.push_back(enc_uint((uint64_t)ObjectID(int64_t(42))));
	ObjectID a;
	a = int64_t(-2);
	ctor.push_back(enc_uint((uint64_t)a));
	a = uint64_t(7);
	ctor.push_back(enc_uint((uint64_t)a));
	ctor.push_back(enc_bool(is_zero_constructible_v<ObjectID>));
	write(U, "constructions", enc_list(ctor));

	std::vector<Val> cmp;
	for (uint64_t x : IDS) {
		for (uint64_t y : IDS) {
			ObjectID l(x), r(y);
			cmp.push_back(enc_list({ enc_bool(l == r), enc_bool(l != r), enc_bool(l < r), enc_bool(HashMapComparatorDefault<ObjectID>::compare(l, r)) }));
		}
	}
	write(U, "comparisons", enc_list(cmp));
	return 0;
}
