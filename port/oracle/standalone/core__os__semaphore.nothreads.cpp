// Standalone C++ oracle for core/os/semaphore without THREADS_ENABLED: the class has no
// state, post() and wait() do nothing, try_wait() returns true.
// Run: python3 port/oracle/run.py --cpp-standalone core/os/semaphore
// oracle: defines -UTHREADS_ENABLED

#include "port_oracle_sa.h"

#include "core/os/semaphore.h"

#ifdef THREADS_ENABLED
#error "this variant must be built without THREADS_ENABLED"
#endif

using namespace PortOracleSA;

int main() {
	Semaphore s;
	std::vector<Val> rows;
	rows.push_back(enc_bool(s.try_wait()));
	s.post();
	rows.push_back(enc_bool(s.try_wait()));
	s.post(3);
	s.wait();
	s.wait();
	rows.push_back(enc_bool(s.try_wait()));
	write("core/os/semaphore", "nothreads", enc_list(rows));
	return 0;
}
