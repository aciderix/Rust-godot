// Standalone C++ oracle for core/os/condition_variable without THREADS_ENABLED: wait()
// returns at once and the notifications do nothing.
// Run: python3 port/oracle/run.py --cpp-standalone core/os/condition_variable
// oracle: defines -UTHREADS_ENABLED -ffunction-sections -Wl,--gc-sections

#include "port_oracle_sa.h"

#include "core/os/condition_variable.h"
#include "core/os/mutex.cpp"

#ifdef THREADS_ENABLED
#error "this variant must be built without THREADS_ENABLED"
#endif

using namespace PortOracleSA;

static BinaryMutex m;
static ConditionVariable cv;

static SafeBinaryMutex<1> sm;
template <>
thread_local SafeBinaryMutex<1>::TLSData SafeBinaryMutex<1>::tls_data(sm);

int main() {
	std::vector<Val> rows;
	{
		MutexLock lock(m);
		cv.wait(lock);
		cv.wait(lock);
		rows.push_back(enc_string("wait(MutexLock<BinaryMutex>) returned"));
	}
	cv.notify_one();
	cv.notify_all();
	{
		MutexLock<SafeBinaryMutex<1>> lock(sm);
		cv.wait(lock);
		rows.push_back(enc_string("wait(MutexLock<SafeBinaryMutex<1>>) returned"));
	}
	write("core/os/condition_variable", "nothreads", enc_list(rows));
	return 0;
}
