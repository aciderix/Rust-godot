// Standalone C++ oracle for core/os/thread_safe without THREADS_ENABLED: the mutex of the
// macros does nothing (another thread can always take it); the "safe for nodes" flag stays
// thread-local.
// Run: python3 port/oracle/run.py --cpp-standalone core/os/thread_safe
// oracle: defines -UTHREADS_ENABLED -ffunction-sections -Wl,--gc-sections

#include "core__os__thread_safe_oracle.h"

#ifdef THREADS_ENABLED
#error "this variant must be built without THREADS_ENABLED"
#endif

int main() {
	write(U, "nothreads_macros", macros());
	write(U, "nothreads_flag", flag());
	return 0;
}
