// Standalone C++ oracle for core/object/object (pilot of ADR-0008, step 2), build without
// DEBUG_ENABLED: remove_instance trusts the id (`release_*`).
// Run: python3 port/oracle/run.py --cpp-standalone core/object/object
// oracle: defines -UDEBUG_ENABLED -fno-access-control -ffunction-sections -Wl,--gc-sections

#include "core__object__object_cases.h"

#ifdef DEBUG_ENABLED
#error "this variant must be built without DEBUG_ENABLED"
#endif

int main() {
	objectdb_cases("release_");
	return 0;
}
