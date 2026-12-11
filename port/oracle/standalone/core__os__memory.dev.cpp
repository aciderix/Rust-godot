// Standalone C++ oracle for core/os/memory, DEV_ENABLED build variant:
// alloc_aligned_static DEV_ASSERTs that the alignment is a power of 2 (memory.cpp l. 48).
// The trap is recorded in a forked child (records before the trap + terminating signal),
// as in core__templates__safe_refcount.dev.cpp.
// Run: python3 port/oracle/run.py --cpp-standalone core/os/memory
// oracle: defines -DDEV_ENABLED

#include "core__os__memory_oracle.h"

static void f_not_power_of_2() {
	void *p = Memory::alloc_aligned_static(16, 24);
	(void)p;
	child_send(enc_list({ enc_string("returned") }));
}
static void f_zero() {
	void *p = Memory::alloc_aligned_static(16, 0);
	(void)p;
	child_send(enc_list({ enc_string("returned") }));
}

int main() {
	// Powers of 2 pass the check silently.
	std::vector<Val> ok;
	const size_t aligns[] = { 1, 2, 4, 8, 16, 32, 4096 };
	for (size_t a : aligns) {
		void *p = Memory::alloc_aligned_static(16, a);
		ok.push_back(enc_list({ enc_uint(a), enc_bool(p != nullptr && (uintptr_t)p % a == 0), take_calls() }));
		Memory::free_aligned_static(p);
	}
	write(U, "dev_aligned_ok", enc_list(ok));
	write(U, "dev_aligned_not_power_of_2", in_child(f_not_power_of_2));
	write(U, "dev_aligned_zero", in_child(f_zero));
	return 0;
}
