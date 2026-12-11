// Standalone C++ oracle for core/os/safe_binary_mutex without THREADS_ENABLED (and with
// DEV_ENABLED): every operation does nothing, even unbalanced ones (no count, no
// DEV_ASSERT, no destructor).
// Run: python3 port/oracle/run.py --cpp-standalone core/os/safe_binary_mutex
// oracle: defines -UTHREADS_ENABLED -DDEV_ENABLED

#include "core__os__safe_binary_mutex_oracle.h"

#ifdef THREADS_ENABLED
#error "this variant must be built without THREADS_ENABLED"
#endif

static void f_sequence() {
	m.unlock();
	m.lock();
	m.lock();
	m.unlock();
	{
		MutexLock<SafeBinaryMutex<1>> l(m);
		l.temp_unlock();
		l.temp_unlock();
		l.temp_relock();
	}
	{
		SafeBinaryMutex<1> other;
		other.lock();
	}
}

int main() {
	write(U, "nothreads", in_child(f_sequence));
	return 0;
}
