// Standalone C++ oracle for core/math/vector2, single precision: the cases of
// core__math__vector2_cases.h (`*_f32`). Variants: core__math__vector2.double.cpp
// (REAL_T_IS_DOUBLE, `*_f64`) and core__math__vector2.dev.cpp (DEV_ENABLED: the DEV_ASSERT
// of operator[]).
// Run: python3 port/oracle/run.py --cpp-standalone core/math/vector2
// oracle: defines -ffunction-sections -Wl,--gc-sections

#include "core__math__vector2_cases.h"

static_assert(sizeof(real_t) == 4, "the main oracle is the single-precision build");

int main() {
	vector2_cases();
	return 0;
}
