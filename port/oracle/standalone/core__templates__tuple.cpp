// Standalone C++ oracle for core/templates/tuple: construction (forwarding, value
// initialization), tuple_get (reads and writes), a 16-element tuple, and
// is_zero_constructible of tuples. The `const` overload of tuple_get does not compile once
// instantiated (it passes a const tuple to the non-const TupleGet::tuple_get), so it is not
// called here; the engine never instantiates it.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/tuple

#include "port_oracle_sa.h"

#include "core/templates/tuple.h"

#include <string>

using namespace PortOracleSA;

struct NotTrivial {
	int x;
	NotTrivial() :
			x(7) {}
};

int main() {
	std::vector<Val> rows;
	Tuple<int, float, uint8_t, int64_t, std::string> t(1, 2.5f, (uint8_t)255, (int64_t)-7, std::string("abc"));
	rows.push_back(enc_int(tuple_get<0>(t)));
	rows.push_back(enc_float(tuple_get<1>(t)));
	rows.push_back(enc_int(tuple_get<2>(t)));
	rows.push_back(enc_int(tuple_get<3>(t)));
	rows.push_back(enc_string(tuple_get<4>(t)));
	tuple_get<1>(t) = 3.75f;
	tuple_get<3>(t) += 10;
	tuple_get<4>(t) += "d";
	rows.push_back(enc_float(tuple_get<1>(t)));
	rows.push_back(enc_int(tuple_get<3>(t)));
	rows.push_back(enc_string(tuple_get<4>(t)));
	Tuple<int, float> z{};
	rows.push_back(enc_int(tuple_get<0>(z)));
	rows.push_back(enc_float(tuple_get<1>(z)));
	Tuple<int, int, int, int, int, int, int, int, int, int, int, int, int, int, int, int> big(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16);
	rows.push_back(enc_int(tuple_get<7>(big)));
	rows.push_back(enc_int(tuple_get<15>(big)));
	rows.push_back(enc_bool(is_zero_constructible_v<Tuple<int, float>>));
	rows.push_back(enc_bool(is_zero_constructible_v<Tuple<>>));
	rows.push_back(enc_bool(is_zero_constructible_v<Tuple<int, NotTrivial>>));
	write("core/templates/tuple", "tuples", enc_list(rows));
	return 0;
}
