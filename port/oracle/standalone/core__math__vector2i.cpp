// Standalone C++ oracle for core/math/vector2i: the cases of core__math__vector2i_cases.h
// (integer cases, and the real_t ones in single precision, `*_f32`). Variants:
// core__math__vector2i.double.cpp (REAL_T_IS_DOUBLE: the real_t cases, `*_f64`) and
// core__math__vector2i.dev.cpp (DEV_ENABLED: the DEV_ASSERT of operator[]).
// Run: python3 port/oracle/run.py --cpp-standalone core/math/vector2i
// oracle: defines -ffunction-sections -Wl,--gc-sections

#include "core__math__vector2i_cases.h"

static_assert(sizeof(real_t) == 4, "the main oracle is the single-precision build");

int main() {
	vector2i_cases();
	vector2i_real_cases();
	return 0;
}
