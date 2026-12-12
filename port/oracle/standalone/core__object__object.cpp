// Standalone C++ oracle for core/object/object (pilot of ADR-0008, step 2): the ObjectDB
// cases of core__object__object_cases.h, debug build (DEBUG_ENABLED: remove_instance checks
// the object and the validator). Variant: core__object__object.release.cpp.
// Run: python3 port/oracle/run.py --cpp-standalone core/object/object
// oracle: defines -fno-access-control -ffunction-sections -Wl,--gc-sections

#include "core__object__object_cases.h"

#ifndef DEBUG_ENABLED
#error "the main oracle is the debug build"
#endif

int main() {
	objectdb_cases("");
	return 0;
}
