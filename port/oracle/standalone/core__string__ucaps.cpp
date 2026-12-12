// Standalone C++ oracle for core/string/ucaps: the lengths, both tables, and _find_upper /
// _find_lower for every code point below 0x20000 that they change ([c, upper, lower]),
// plus out-of-table inputs.
// Run: python3 port/oracle/run.py --cpp-standalone core/string/ucaps

#include "port_oracle_sa.h"

#include "core/string/ucaps.h"

using namespace PortOracleSA;

static Val table(const int (*p_t)[2], int p_len) {
	std::vector<Val> v;
	for (int i = 0; i < p_len; i++) {
		v.push_back(enc_list({ enc_int(p_t[i][0]), enc_int(p_t[i][1]) }));
	}
	return enc_list(v);
}

int main() {
	const char *U = "core/string/ucaps";
	write(U, "lengths", enc_list({ enc_int(LTU_LEN), enc_int(UTL_LEN) }));
	write(U, "caps_table", table(caps_table, LTU_LEN));
	write(U, "reverse_caps_table", table(reverse_caps_table, UTL_LEN));
	std::vector<Val> changed;
	for (int c = 0; c < 0x20000; c++) {
		const int up = _find_upper(c);
		const int lo = _find_lower(c);
		if (up != c || lo != c) {
			changed.push_back(enc_list({ enc_int(c), enc_int(up), enc_int(lo) }));
		}
	}
	write(U, "find_changed", enc_list(changed));
	std::vector<Val> other;
	for (int c : { -1, -97, 0x10FFFF, 0x7FFFFFFF, (int)0x80000000 }) {
		other.push_back(enc_list({ enc_int(c), enc_int(_find_upper(c)), enc_int(_find_lower(c)) }));
	}
	write(U, "find_other", enc_list(other));
	return 0;
}
