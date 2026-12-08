// Standalone C++ oracle for core/core_globals (initial values of the flags).
// Run: python3 port/oracle/run.py --cpp-standalone core/core_globals

#include "port_oracle_sa.h"

#include "core/core_globals.h"

using namespace PortOracleSA;

int main() {
	write("core/core_globals", "defaults", enc_list({ enc_bool(CoreGlobals::leak_reporting_enabled), enc_bool(CoreGlobals::print_line_enabled), enc_bool(CoreGlobals::print_error_enabled), enc_bool(CoreGlobals::print_ready) }));
	return 0;
}
