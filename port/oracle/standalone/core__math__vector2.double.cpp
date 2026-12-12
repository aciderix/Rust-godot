// Standalone C++ oracle for core/math/vector2, REAL_T_IS_DOUBLE variant: the cases of
// core__math__vector2_cases.h in double precision (`*_f64`).
// Run: python3 port/oracle/run.py --cpp-standalone core/math/vector2
// oracle: defines -DREAL_T_IS_DOUBLE -ffunction-sections -Wl,--gc-sections

#include "core__math__vector2_cases.h"

static_assert(sizeof(real_t) == 8, "this variant must be built with REAL_T_IS_DOUBLE");

int main() {
	vector2_cases();
	return 0;
}
