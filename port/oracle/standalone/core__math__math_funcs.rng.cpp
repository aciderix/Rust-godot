// Standalone C++ oracle for core/math/math_funcs, random numbers (math_funcs.cpp:36-58 and
// 172-182, math_funcs.h:705-719): `static RandomPCG default_rand` and its wrappers.
// Run: python3 port/oracle/run.py --cpp-standalone core/math/math_funcs
//
// math_funcs.cpp, random_pcg.cpp and thirdparty/misc/pcg.cpp are compiled into this
// program unchanged (ADR-0022). RandomPCG::randomize() (OS) and rand_weighted() (Vector)
// are never called: -ffunction-sections -Wl,--gc-sections drops them, and Math::randomize()
// with them. The first case runs before anything seeds `default_rand`.
// oracle: defines -ffunction-sections -Wl,--gc-sections

#include "port_oracle_sa.h"

#include "core/math/math_funcs.cpp"
#include "core/math/random_pcg.cpp"
#include "thirdparty/misc/pcg.cpp"

#include <cstdint>
#include <cstring>

using namespace PortOracleSA;

static const char *U = "core/math/math_funcs";

static Val f32(float p_v) {
	uint32_t b;
	memcpy(&b, &p_v, sizeof(b));
	return enc_uint(b); // exact bits
}

// 8 Math::rand() from the initial `default_rand` (DEFAULT_SEED, DEFAULT_INC).
static Val rng_initial() {
	std::vector<Val> out;
	for (int i = 0; i < 8; i++) {
		out.push_back(enc_uint(Math::rand()));
	}
	return enc_list(out);
}

// Per seed: [seed, rand x8, randd x8, randf x8, randfn(0, 1) x8 + randfn(5, 2) x4,
// random(-1.0, 1.0) x8, random(-1.0f, 1.0f) x8, random(-5, 5) x8 +
// random(INT32_MIN, INT32_MAX) x4], each list after a fresh Math::seed(seed).
static Val rng_seeded() {
	const uint64_t seeds[] = { 0, 42, UINT64_MAX };
	std::vector<Val> rows;
	for (uint64_t s : seeds) {
		std::vector<Val> r = { enc_uint(s) };
		std::vector<Val> out;
		Math::seed(s);
		for (int i = 0; i < 8; i++) {
			out.push_back(enc_uint(Math::rand()));
		}
		r.push_back(enc_list(out));
		out.clear();
		Math::seed(s);
		for (int i = 0; i < 8; i++) {
			out.push_back(enc_float(Math::randd()));
		}
		r.push_back(enc_list(out));
		out.clear();
		Math::seed(s);
		for (int i = 0; i < 8; i++) {
			out.push_back(f32(Math::randf()));
		}
		r.push_back(enc_list(out));
		out.clear();
		Math::seed(s);
		for (int i = 0; i < 8; i++) {
			out.push_back(enc_float(Math::randfn(0.0, 1.0)));
		}
		for (int i = 0; i < 4; i++) {
			out.push_back(enc_float(Math::randfn(5.0, 2.0)));
		}
		r.push_back(enc_list(out));
		out.clear();
		Math::seed(s);
		for (int i = 0; i < 8; i++) {
			out.push_back(enc_float(Math::random(-1.0, 1.0)));
		}
		r.push_back(enc_list(out));
		out.clear();
		Math::seed(s);
		for (int i = 0; i < 8; i++) {
			out.push_back(f32(Math::random(-1.0f, 1.0f)));
		}
		r.push_back(enc_list(out));
		out.clear();
		Math::seed(s);
		for (int i = 0; i < 8; i++) {
			out.push_back(enc_int(Math::random(-5, 5)));
		}
		for (int i = 0; i < 4; i++) {
			out.push_back(enc_int(Math::random(INT32_MIN, INT32_MAX)));
		}
		r.push_back(enc_list(out));
		rows.push_back(enc_list(r));
	}
	return enc_list(rows);
}

// Math::rand_from_seed: per seed, 3 calls chained on the same variable: [value, seed after].
static Val rand_from_seed() {
	const uint64_t seeds[] = { 0, 1, 42, RandomPCG::DEFAULT_SEED, UINT64_MAX };
	std::vector<Val> rows;
	for (uint64_t s : seeds) {
		uint64_t v = s;
		std::vector<Val> out;
		for (int i = 0; i < 3; i++) {
			const uint32_t r = Math::rand_from_seed(&v);
			out.push_back(enc_list({ enc_uint(r), enc_uint(v) }));
		}
		rows.push_back(enc_list({ enc_uint(s), enc_list(out) }));
	}
	return enc_list(rows);
}

int main() {
	write(U, "rng_initial", rng_initial());
	write(U, "rng_seeded", rng_seeded());
	write(U, "rand_from_seed", rand_from_seed());
	return 0;
}
