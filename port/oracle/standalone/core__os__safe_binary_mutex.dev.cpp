// Standalone C++ oracle for core/os/safe_binary_mutex, DEV_ENABLED build variant: the
// DEV_ASSERTs of unlock() (count already 0) and of the destructor (the destroying thread
// still holds the mutex); traps recorded in forked children.
// Run: python3 port/oracle/run.py --cpp-standalone core/os/safe_binary_mutex
// oracle: defines -DDEV_ENABLED

#include "core__os__safe_binary_mutex_oracle.h"

static void f_unlock_unlocked() {
	m.unlock();
}

static void f_mutex_lock_temp_unlock() {
	MutexLock<SafeBinaryMutex<1>> l(m);
	l.temp_unlock();
} // the destructor unlocks again: count 0

static void f_destroy_locked() {
	SafeBinaryMutex<1> *o = new SafeBinaryMutex<1>;
	m.lock();
	delete o;
}

int main() {
	// Balanced use is silent.
	{
		m.lock();
		m.lock();
		m.unlock();
		m.unlock();
		{
			MutexLock<SafeBinaryMutex<1>> l(m);
			l.temp_unlock();
			l.temp_relock();
		}
		SafeBinaryMutex<1> other; // destroyed with count 0
	}
	write(U, "dev_balanced", take_calls());
	write(U, "dev_unlock_unlocked", in_child(f_unlock_unlocked));
	write(U, "dev_mutex_lock_temp_unlock", in_child(f_mutex_lock_temp_unlock));
	write(U, "dev_destroy_locked", in_child(f_destroy_locked));
	return 0;
}
