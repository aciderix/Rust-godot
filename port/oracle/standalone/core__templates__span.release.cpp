// Standalone C++ oracle for core/templates/span, build without DEBUG_ENABLED: the
// constructor from a pointer keeps a null pointer with a non-zero length (no check).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/span
// oracle: defines -UDEBUG_ENABLED

#include "core__templates__span_oracle.h"

#ifdef DEBUG_ENABLED
#error "this variant must be built without DEBUG_ENABLED"
#endif

int main() {
	std::vector<Val> rows;
	Span<int> d;
	rows.push_back(enc_list({ enc_string("Span()"), enc_bool(d.ptr() == nullptr), enc_uint(d.size()), enc_bool(d.is_empty()), take_calls() }));
	Span<int> n(nullptr, 5);
	rows.push_back(enc_list({ enc_string("Span(nullptr, 5)"), enc_bool(n.ptr() == nullptr), enc_uint(n.size()), enc_bool(n.is_empty()), take_calls() }));
	Span<int> z(nullptr, 0);
	rows.push_back(enc_list({ enc_string("Span(nullptr, 0)"), enc_bool(z.ptr() == nullptr), enc_uint(z.size()), enc_bool(z.is_empty()), take_calls() }));
	static const int one = 7;
	Span<int> o(&one, 1);
	rows.push_back(enc_list({ enc_string("Span(&one, 1)"), enc_bool(o.ptr() == &one), enc_uint(o.size()), enc_bool(o.is_empty()), take_calls() }));
	write(U, "release_ctor", enc_list(rows));
	return 0;
}
