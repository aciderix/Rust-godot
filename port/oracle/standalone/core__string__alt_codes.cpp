// Standalone C++ oracle for core/string/alt_codes: the two tables.
// Run: python3 port/oracle/run.py --cpp-standalone core/string/alt_codes

#include "port_oracle_sa.h"

#include "core/string/alt_codes.h"

using namespace PortOracleSA;

static Val table(const char32_t *p_t) {
	std::vector<Val> v;
	for (int i = 0; i < 256; i++) {
		v.push_back(enc_uint(p_t[i]));
	}
	return enc_list(v);
}

int main() {
	write("core/string/alt_codes", "oem437", table(alt_code_oem437));
	write("core/string/alt_codes", "cp1252", table(alt_code_cp1252));
	return 0;
}
