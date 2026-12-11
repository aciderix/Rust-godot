// Standalone C++ oracle for core/os/thread_safe (THREADS_ENABLED).
// Run: python3 port/oracle/run.py --cpp-standalone core/os/thread_safe
//
// The macros on a probe class (rows [step, another thread can take the mutex]): a method
// holds the recursive mutex, a nested method too, _THREAD_SAFE_UNLOCK_ / _THREAD_SAFE_LOCK_
// release and take it back inside a method. The per-thread "safe for nodes" flag.
// oracle: defines -ffunction-sections -Wl,--gc-sections

#include "core__os__thread_safe_oracle.h"

int main() {
	write(U, "macros", macros());
	write(U, "flag", flag());
	return 0;
}
