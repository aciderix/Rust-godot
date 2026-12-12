// Standalone C++ oracle for core/math/vector2, build without DEBUG_ENABLED (no MATH_CHECKS)
// in double precision: normalize does not warn about a non-finite vector (`release_*_f64`).
// Run: python3 port/oracle/run.py --cpp-standalone core/math/vector2
// oracle: defines -UDEBUG_ENABLED -DREAL_T_IS_DOUBLE -ffunction-sections -Wl,--gc-sections

#include "core__math__vector2_cases.h"

#ifdef MATH_CHECKS
#error "this variant must be built without DEBUG_ENABLED"
#endif
static_assert(sizeof(real_t) == 8, "this variant must be built with REAL_T_IS_DOUBLE");

int main() {
	vector2_warning_cases("release_");
	return 0;
}
