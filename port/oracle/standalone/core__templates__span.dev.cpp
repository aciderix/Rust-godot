// Standalone C++ oracle for core/templates/span, DEV_ENABLED build variant: the DEV_ASSERTs
// of rfind, rfind_sequence and max (traps recorded in forked children).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/span
// oracle: defines -DDEV_ENABLED

#include "core__templates__span_oracle.h"

static void f_rfind() {
	Span<int> s(DATA);
	volatile uint64_t from = s.size();
	(void)s.rfind(1, from);
}
static void f_rfind_sequence() {
	Span<int> s(DATA);
	static const int pat[] = { 5, 3 };
	volatile uint64_t from = s.size() - 1;
	(void)s.rfind_sequence(Span<int>(pat), from);
}
static void f_max() {
	Span<int> e;
	(void)e.max();
}

int main() {
	// Valid calls pass the checks silently.
	Span<int> s(DATA);
	static const int pat[] = { 5, 3 };
	write(U, "dev_ok", enc_list({ enc_int(s.rfind(1, 10)), enc_int(s.rfind_sequence(Span<int>(pat), 9)), enc_int(s.max()), take_calls() }));
	write(U, "dev_rfind", in_child(f_rfind));
	write(U, "dev_rfind_sequence", in_child(f_rfind_sequence));
	write(U, "dev_max", in_child(f_max));
	return 0;
}
