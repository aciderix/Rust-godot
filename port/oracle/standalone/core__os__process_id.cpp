// Standalone C++ oracle for core/os/process_id: the ProcessID type.
// Run: python3 port/oracle/run.py --cpp-standalone core/os/process_id

#include "port_oracle_sa.h"

#include "core/os/process_id.h"

#include <limits>
#include <type_traits>

using namespace PortOracleSA;

int main() {
	write("core/os/process_id", "type", enc_list({ enc_int(sizeof(ProcessID)), enc_bool(std::is_signed_v<ProcessID>), enc_bool(std::is_same_v<ProcessID, int64_t>), enc_int(std::numeric_limits<ProcessID>::min()), enc_int(std::numeric_limits<ProcessID>::max()) }));
	return 0;
}
