// Standalone C++ oracle for core/variant/variant_deep_duplicate: enumerator values,
// underlying type and default hash of ResourceDeepDuplicateMode.
// Run: python3 port/oracle/run.py --cpp-standalone core/variant/variant_deep_duplicate

#include "port_oracle_sa.h"

#include "core/templates/hashfuncs.h"
#include "core/variant/variant_deep_duplicate.h"

#include <type_traits>

using namespace PortOracleSA;

int main() {
	std::vector<Val> v;
	for (ResourceDeepDuplicateMode e : { RESOURCE_DEEP_DUPLICATE_NONE, RESOURCE_DEEP_DUPLICATE_INTERNAL, RESOURCE_DEEP_DUPLICATE_ALL, RESOURCE_DEEP_DUPLICATE_MAX }) {
		v.push_back(enc_list({ enc_int((int64_t)e), enc_uint(HashMapHasherDefault::hash(e)) }));
	}
	using U = std::underlying_type_t<ResourceDeepDuplicateMode>;
	write("core/variant/variant_deep_duplicate", "values", enc_list({ enc_list(v), enc_int(sizeof(U)), enc_bool(std::is_signed_v<U>) }));
	return 0;
}
