// Standalone C++ oracle for core/math/vector2i, REAL_T_IS_DOUBLE variant: the cases whose
// result is a real_t (aspect, operator Vector2), `*_f64`.
// Run: python3 port/oracle/run.py --cpp-standalone core/math/vector2i
// oracle: defines -DREAL_T_IS_DOUBLE -ffunction-sections -Wl,--gc-sections

#include "core__math__vector2i_cases.h"

static_assert(sizeof(real_t) == 8, "this variant must be built with REAL_T_IS_DOUBLE");

int main() {
	vector2i_real_cases();
	return 0;
}
