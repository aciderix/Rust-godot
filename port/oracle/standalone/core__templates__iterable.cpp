// Standalone C++ oracle for core/templates/iterable: an Iterable over a range of pointers,
// built by copy and by move; begin() / end() return copies.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/iterable

#include "port_oracle_sa.h"

#include "core/templates/iterable.h"

using namespace PortOracleSA;

static const int DATA[] = { 3, 1, 4, 1, 5, 9, 2, 6 };

int main() {
	std::vector<Val> rows;
	const int *b = DATA + 1;
	const int *e = DATA + 6;
	Iterable<const int *> by_copy(b, e);
	std::vector<Val> vals;
	for (const int *p = by_copy.begin(); p != by_copy.end(); ++p) {
		vals.push_back(enc_int(*p));
	}
	rows.push_back(enc_list(vals));
	Iterable<const int *> by_move(DATA + 0, DATA + 8);
	std::vector<Val> vals2;
	for (int v : by_move) {
		vals2.push_back(enc_int(v));
	}
	rows.push_back(enc_list(vals2));
	rows.push_back(enc_int(by_move.end() - by_move.begin()));
	rows.push_back(enc_int(by_copy.end() - by_copy.begin()));
	write("core/templates/iterable", "ranges", enc_list(rows));
	return 0;
}
