// Standalone C++ oracle for core/math/math_defs (constants, enums, macros).
// Run: python3 port/oracle/run.py --cpp-standalone core/math/math_defs

#include "port_oracle_sa.h"

using namespace PortOracleSA;

static Val named_f(const char *p_name, double p_v) { return enc_list({ enc_string(p_name), enc_float(p_v) }); }
static Val named_i(const char *p_name, int64_t p_v) { return enc_list({ enc_string(p_name), enc_int(p_v) }); }

#define F(m_c) named_f(#m_c, m_c)
#define I(m_c) named_i(#m_c, (int64_t)(m_c))

int main() {
	write("core/math/math_defs", "constants", enc_list({ F(Math::SQRT2), F(Math::SQRT3), F(Math::SQRT12), F(Math::SQRT13), F(Math::LN2), F(Math::TAU), F(Math::PI), F(Math::E), F(Math::INF), F(Math::NaN), F(CMP_EPSILON), F(CMP_EPSILON2), F(CMP_NORMALIZE_TOLERANCE), F(CMP_POINT_IN_PLANE_EPSILON), F(UNIT_EPSILON) }));
	write("core/math/math_defs", "enums", enc_list({ I(CLOCKWISE), I(COUNTERCLOCKWISE), I(HORIZONTAL), I(VERTICAL), I(HORIZONTAL_ALIGNMENT_LEFT), I(HORIZONTAL_ALIGNMENT_CENTER), I(HORIZONTAL_ALIGNMENT_RIGHT), I(HORIZONTAL_ALIGNMENT_FILL), I(VERTICAL_ALIGNMENT_TOP), I(VERTICAL_ALIGNMENT_CENTER), I(VERTICAL_ALIGNMENT_BOTTOM), I(VERTICAL_ALIGNMENT_FILL), I(INLINE_ALIGNMENT_TOP_TO), I(INLINE_ALIGNMENT_CENTER_TO), I(INLINE_ALIGNMENT_BASELINE_TO), I(INLINE_ALIGNMENT_BOTTOM_TO), I(INLINE_ALIGNMENT_IMAGE_MASK), I(INLINE_ALIGNMENT_TO_TOP), I(INLINE_ALIGNMENT_TO_CENTER), I(INLINE_ALIGNMENT_TO_BASELINE), I(INLINE_ALIGNMENT_TO_BOTTOM), I(INLINE_ALIGNMENT_TEXT_MASK), I(INLINE_ALIGNMENT_TOP), I(INLINE_ALIGNMENT_CENTER), I(INLINE_ALIGNMENT_BOTTOM), I(SIDE_LEFT), I(SIDE_TOP), I(SIDE_RIGHT), I(SIDE_BOTTOM), I(CORNER_TOP_LEFT), I(CORNER_TOP_RIGHT), I(CORNER_BOTTOM_RIGHT), I(CORNER_BOTTOM_LEFT), I(EulerOrder::XYZ), I(EulerOrder::XZY), I(EulerOrder::YXZ), I(EulerOrder::YZX), I(EulerOrder::ZXY), I(EulerOrder::ZYX), I(sizeof(real_t)), I(sizeof(ClockDirection)), I(sizeof(InlineAlignment)), I(sizeof(EulerOrder)) }));
	std::vector<Val> usec;
	const int64_t vals[] = { 0, 1, 999999, 1000000, 1234567, -1500000, 86400000000ll, 9007199254740993ll };
	for (int64_t v : vals) {
		usec.push_back(enc_list({ enc_int(v), enc_float(USEC_TO_SEC(v)) }));
	}
	write("core/math/math_defs", "usec_to_sec", enc_list(usec));
#ifdef MATH_CHECKS
	write("core/math/math_defs", "math_checks", enc_bool(true));
#else
	write("core/math/math_defs", "math_checks", enc_bool(false));
#endif
	return 0;
}
