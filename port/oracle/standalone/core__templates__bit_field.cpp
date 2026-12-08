// Standalone C++ oracle for core/templates/bit_field.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/bit_field

#include "port_oracle_sa.h"

#include "core/templates/bit_field.h"

using namespace PortOracleSA;

enum TestFlags {
	FLAG_NONE = 0,
	FLAG_A = 1,
	FLAG_B = 2,
	FLAG_C = 4,
	FLAG_HIGH = 1 << 30,
	FLAG_NEG = -1,
};

static const int64_t VALS[] = { 0, 1, 2, 3, 4, 7, 1 << 30, -1, -2, (int64_t)0x123456789abcdefll, INT64_MIN };

int main() {
	std::vector<Val> ops;
	for (int64_t a : VALS) {
		for (int64_t b : VALS) {
			BitField<TestFlags> x(a);
			const BitField<TestFlags> y(b);
			Val r = enc_list({ enc_int(a), enc_int(b), enc_bool(x.has_flag(y)), enc_bool(x.is_empty()),
					enc_uint(uint64_t(x.get_combined(y))), enc_uint(uint64_t(x.get_shared(y))), enc_uint(uint64_t(x.get_different(y))) });
			BitField<TestFlags> s = x;
			s.set_flag(y);
			BitField<TestFlags> c = x;
			c.clear_flag(y);
			ops.push_back(enc_list({ r, enc_uint(uint64_t(s)), enc_uint(uint64_t(c)) }));
		}
	}
	write("core/templates/bit_field", "ops", enc_list(ops));

	std::vector<Val> conv;
	for (int64_t a : VALS) {
		BitField<TestFlags> x(a);
		conv.push_back(enc_list({ enc_int(a), enc_uint(uint64_t(x)), enc_int(int64_t(x)), enc_int(int32_t(x)), enc_uint(uint32_t(x)), enc_int(int8_t(x)), enc_bool(bool(x)), enc_float(double(x)), enc_int(int64_t(TestFlags(x))) }));
	}
	write("core/templates/bit_field", "conversions", enc_list(conv));

	std::vector<Val> from;
	const int32_t i32s[] = { 0, 5, -1, INT32_MIN };
	for (int32_t v : i32s) {
		from.push_back(enc_list({ enc_string("i32"), enc_int(v), enc_uint(uint64_t(BitField<TestFlags>(v))) }));
	}
	const uint32_t u32s[] = { 0u, 5u, 0xffffffffu };
	for (uint32_t v : u32s) {
		from.push_back(enc_list({ enc_string("u32"), enc_uint(v), enc_uint(uint64_t(BitField<TestFlags>(v))) }));
	}
	const double ds[] = { 0.0, 1.9, 5.5, 4294967296.5, 9.0e18 };
	for (double v : ds) {
		from.push_back(enc_list({ enc_string("f64"), enc_float(v), enc_uint(uint64_t(BitField<TestFlags>(v))) }));
	}
	from.push_back(enc_list({ enc_string("enum"), enc_int(FLAG_NEG), enc_uint(uint64_t(BitField<TestFlags>(FLAG_NEG))) }));
	from.push_back(enc_list({ enc_string("enum"), enc_int(FLAG_HIGH), enc_uint(uint64_t(BitField<TestFlags>(FLAG_HIGH))) }));
	write("core/templates/bit_field", "constructors", enc_list(from));
	BitField<TestFlags> z{};
	write("core/templates/bit_field", "default", enc_list({ enc_uint(uint64_t(z)), enc_bool(is_zero_constructible_v<BitField<TestFlags>>) }));
	return 0;
}
