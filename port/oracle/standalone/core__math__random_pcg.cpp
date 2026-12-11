// Standalone C++ oracle for core/math/random_pcg and thirdparty/misc/pcg (ADR-0022).
// Run: python3 port/oracle/run.py --cpp-standalone core/math/random_pcg
//
// random_pcg.cpp and thirdparty/misc/pcg.cpp are compiled into this program unchanged.
// RandomPCG::randomize() (OS) and RandomPCG::rand_weighted() (Vector, vformat) are never
// called here: with -ffunction-sections -Wl,--gc-sections the linker drops them, so the
// engine objects they need are not required.
// oracle: defines -ffunction-sections -Wl,--gc-sections

#include "port_oracle_sa.h"

#include "core/math/random_pcg.cpp"
#include "thirdparty/misc/pcg.cpp"

#include <cstdint>
#include <cstring>

using namespace PortOracleSA;

static const char *U = "core/math/random_pcg";

static Val f32(float p_v) {
	uint32_t b;
	memcpy(&b, &p_v, sizeof(b));
	return enc_uint(b); // exact bits
}

// --- thirdparty/misc/pcg ----------------------------------------------------------------

// Rows [initstate, initseq, state and inc after pcg32_srandom_r, 16 outputs, final state].
static Val pcg32_sequences() {
	const uint64_t pairs[][2] = {
		{ 0, 0 },
		{ 1, 1 },
		{ 42, 54 },
		{ RandomPCG::DEFAULT_SEED, PCG_DEFAULT_INC_64 },
		{ UINT64_MAX, UINT64_MAX },
		{ 0x853c49e6748fea9bULL, 0xda3e39cb94b95bdbULL },
		{ 1ULL << 63, (1ULL << 63) + 1 },
	};
	std::vector<Val> rows;
	for (const auto &p : pairs) {
		pcg32_random_t rng;
		pcg32_srandom_r(&rng, p[0], p[1]);
		const Val after = enc_list({ enc_uint(rng.state), enc_uint(rng.inc) });
		std::vector<Val> out;
		for (int i = 0; i < 16; i++) {
			out.push_back(enc_uint(pcg32_random_r(&rng)));
		}
		rows.push_back(enc_list({ enc_uint(p[0]), enc_uint(p[1]), after, enc_list(out), enc_uint(rng.state) }));
	}
	return enc_list(rows);
}

// pcg32_random_r on raw states (no srandom): rows [state, inc, 4 outputs, final state].
static Val pcg32_raw() {
	const uint64_t pairs[][2] = {
		{ 0, 0 }, // inc|1 is used
		{ 0, 1 },
		{ 1, 2 },
		{ UINT64_MAX, UINT64_MAX },
		{ 0x0123456789abcdefULL, 0xfedcba9876543210ULL },
	};
	std::vector<Val> rows;
	for (const auto &p : pairs) {
		pcg32_random_t rng = { p[0], p[1] };
		std::vector<Val> out;
		for (int i = 0; i < 4; i++) {
			out.push_back(enc_uint(pcg32_random_r(&rng)));
		}
		rows.push_back(enc_list({ enc_uint(p[0]), enc_uint(p[1]), enc_list(out), enc_uint(rng.state) }));
	}
	return enc_list(rows);
}

static const uint32_t BOUNDS[] = { 1, 2, 3, 7, 10, 100, 1000, 65537, 0x7FFFFFFF, 0x80000000, 0x80000001, 0xFFFFFFFE, 0xFFFFFFFF };

// pcg32_boundedrand_r (bound 0 divides by zero: never done by the engine, ADR-0022).
// Rows [bound, 12 outputs, final state] from srandom(42, 54).
static Val pcg32_bounded() {
	std::vector<Val> rows;
	for (uint32_t b : BOUNDS) {
		pcg32_random_t rng;
		pcg32_srandom_r(&rng, 42, 54);
		std::vector<Val> out;
		for (int i = 0; i < 12; i++) {
			out.push_back(enc_uint(pcg32_boundedrand_r(&rng, b)));
		}
		rows.push_back(enc_list({ enc_uint(b), enc_list(out), enc_uint(rng.state) }));
	}
	return enc_list(rows);
}

// --- RandomPCG ------------------------------------------------------------------------

static const uint64_t SEEDS[] = { 0, 1, 42, RandomPCG::DEFAULT_SEED, UINT64_MAX, 0x0123456789abcdefULL };

// [DEFAULT_SEED, DEFAULT_INC, PCG_DEFAULT_INC_64], then rows [name, seed, state, 8 rand()].
static Val construction() {
	std::vector<Val> rows;
	auto row = [&](const char *p_name, RandomPCG &p_r) {
		const uint64_t seed = p_r.get_seed();
		const uint64_t state = p_r.get_state();
		std::vector<Val> out;
		for (int i = 0; i < 8; i++) {
			out.push_back(enc_uint(p_r.rand()));
		}
		rows.push_back(enc_list({ enc_string(p_name), enc_uint(seed), enc_uint(state), enc_list(out) }));
	};
	RandomPCG d;
	row("RandomPCG()", d);
	for (uint64_t s : SEEDS) {
		RandomPCG r(s);
		row("RandomPCG(seed)", r);
	}
	for (uint64_t s : SEEDS) {
		RandomPCG r(s, 7);
		row("RandomPCG(seed, 7)", r);
	}
	RandomPCG z(5, 0);
	row("RandomPCG(5, 0)", z);
	// seed() keeps the stream (current_inc) of the constructor.
	RandomPCG c(1, 99);
	c.rand();
	c.seed(42);
	row("RandomPCG(1, 99).seed(42)", c);
	// set_state() only replaces the state.
	RandomPCG st(3);
	st.set_state(0x0123456789abcdefULL);
	row("RandomPCG(3).set_state", st);
	RandomPCG s0(3);
	s0.set_state(0);
	row("RandomPCG(3).set_state(0)", s0);
	return enc_list({ enc_uint(RandomPCG::DEFAULT_SEED), enc_uint(RandomPCG::DEFAULT_INC), enc_uint(PCG_DEFAULT_INC_64), enc_list(rows) });
}

// rand(bounds): rows [bound, 12 outputs, final state] from RandomPCG(42).
static Val rand_bounds() {
	std::vector<Val> rows;
	for (uint32_t b : BOUNDS) {
		RandomPCG r(42);
		std::vector<Val> out;
		for (int i = 0; i < 12; i++) {
			out.push_back(enc_uint(r.rand(b)));
		}
		rows.push_back(enc_list({ enc_uint(b), enc_list(out), enc_uint(r.get_state()) }));
	}
	return enc_list(rows);
}

// randd / randf: rows [seed, 48 values, final state]; then from set_state(0) (the first
// rand() is 0: the early return).
static Val randd_randf(bool p_double) {
	std::vector<Val> rows;
	for (uint64_t s : SEEDS) {
		RandomPCG r(s);
		std::vector<Val> out;
		for (int i = 0; i < 48; i++) {
			out.push_back(p_double ? enc_float(r.randd()) : f32(r.randf()));
		}
		rows.push_back(enc_list({ enc_uint(s), enc_list(out), enc_uint(r.get_state()) }));
	}
	RandomPCG z;
	z.set_state(0);
	std::vector<Val> out;
	for (int i = 0; i < 8; i++) {
		out.push_back(p_double ? enc_float(z.randd()) : f32(z.randf()));
	}
	rows.push_back(enc_list({ enc_string("set_state(0)"), enc_list(out), enc_uint(z.get_state()) }));
	return enc_list(rows);
}

// randfn: rows [mean, deviation, 16 values, final state] from RandomPCG(42); then the
// `temp < CMP_EPSILON` path from set_state(0).
static Val randfn_double() {
	const double params[][2] = { { 0.0, 1.0 }, { 5.0, 2.5 }, { -3.0, 0.0 }, { 1e10, 1e-3 }, { -0.5, -4.0 } };
	std::vector<Val> rows;
	for (const auto &p : params) {
		RandomPCG r(42);
		std::vector<Val> out;
		for (int i = 0; i < 16; i++) {
			out.push_back(enc_float(r.randfn(p[0], p[1])));
		}
		rows.push_back(enc_list({ enc_float(p[0]), enc_float(p[1]), enc_list(out), enc_uint(r.get_state()) }));
	}
	RandomPCG z;
	z.set_state(0);
	const double v = z.randfn(0.0, 1.0);
	rows.push_back(enc_list({ enc_string("set_state(0)"), enc_float(v), enc_uint(z.get_state()) }));
	return enc_list(rows);
}

static Val randfn_float() {
	const float params[][2] = { { 0.0f, 1.0f }, { 5.0f, 2.5f }, { -3.0f, 0.0f }, { 1e10f, 1e-3f }, { -0.5f, -4.0f } };
	std::vector<Val> rows;
	for (const auto &p : params) {
		RandomPCG r(42);
		std::vector<Val> out;
		for (int i = 0; i < 16; i++) {
			out.push_back(f32(r.randfn(p[0], p[1])));
		}
		rows.push_back(enc_list({ f32(p[0]), f32(p[1]), enc_list(out), enc_uint(r.get_state()) }));
	}
	RandomPCG z;
	z.set_state(0);
	const float v = z.randfn(0.0f, 1.0f);
	rows.push_back(enc_list({ enc_string("set_state(0)"), f32(v), enc_uint(z.get_state()) }));
	return enc_list(rows);
}

// random(double/float): rows [from, to, 16 values, final state] from RandomPCG(42).
static Val random_double() {
	const double params[][2] = { { 0.0, 1.0 }, { -1.0, 1.0 }, { 10.0, -10.0 }, { 3.5, 3.5 }, { -1e300, 1e300 }, { 1e-300, 2e-300 } };
	std::vector<Val> rows;
	for (const auto &p : params) {
		RandomPCG r(42);
		std::vector<Val> out;
		for (int i = 0; i < 16; i++) {
			out.push_back(enc_float(r.random(p[0], p[1])));
		}
		rows.push_back(enc_list({ enc_float(p[0]), enc_float(p[1]), enc_list(out), enc_uint(r.get_state()) }));
	}
	return enc_list(rows);
}

static Val random_float() {
	const float params[][2] = { { 0.0f, 1.0f }, { -1.0f, 1.0f }, { 10.0f, -10.0f }, { 3.5f, 3.5f }, { -1e30f, 1e30f }, { 1e-30f, 2e-30f } };
	std::vector<Val> rows;
	for (const auto &p : params) {
		RandomPCG r(42);
		std::vector<Val> out;
		for (int i = 0; i < 16; i++) {
			out.push_back(f32(r.random(p[0], p[1])));
		}
		rows.push_back(enc_list({ f32(p[0]), f32(p[1]), enc_list(out), enc_uint(r.get_state()) }));
	}
	return enc_list(rows);
}

// random(int, int): rows [from, to, 16 values, final state] from RandomPCG(42).
static Val random_int() {
	const int params[][2] = {
		{ 5, 5 },
		{ 0, 1 },
		{ -5, 5 },
		{ 5, -5 },
		{ INT32_MIN, INT32_MAX }, // diff == UINT32_MAX: rand() without bounds
		{ INT32_MAX, INT32_MIN },
		{ INT32_MIN, INT32_MAX - 1 },
		{ INT32_MIN, INT32_MIN + 1 },
		{ -1, 0 },
		{ 0, INT32_MAX },
		{ INT32_MIN, 0 },
		{ 100, 1000 },
	};
	std::vector<Val> rows;
	for (const auto &p : params) {
		RandomPCG r(42);
		std::vector<Val> out;
		for (int i = 0; i < 16; i++) {
			out.push_back(enc_int(r.random(p[0], p[1])));
		}
		rows.push_back(enc_list({ enc_int(p[0]), enc_int(p[1]), enc_list(out), enc_uint(r.get_state()) }));
	}
	return enc_list(rows);
}

// CLZ32 (`__builtin_clz`; 0 is undefined and never passed): rows [x, CLZ32(x)].
static Val clz32() {
	const uint32_t xs[] = { 1, 2, 3, 0xFF, 0x100, 0xFFFF, 0x10000, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, 0x00012345 };
	std::vector<Val> rows;
	for (uint32_t x : xs) {
		rows.push_back(enc_list({ enc_uint(x), enc_int(CLZ32(x)) }));
	}
	return enc_list(rows);
}

// [sizeof, alignof] of pcg32_random_t and RandomPCG, offsets of RandomPCG's fields.
static Val layout() {
	return enc_list({
			enc_list({ enc_uint(sizeof(pcg32_random_t)), enc_uint(alignof(pcg32_random_t)) }),
			enc_list({ enc_uint(sizeof(RandomPCG)), enc_uint(alignof(RandomPCG)) }),
	});
}

int main() {
	write(U, "pcg32_sequences", pcg32_sequences());
	write(U, "pcg32_raw", pcg32_raw());
	write(U, "pcg32_bounded", pcg32_bounded());
	write(U, "construction", construction());
	write(U, "rand_bounds", rand_bounds());
	write(U, "randd", randd_randf(true));
	write(U, "randf", randd_randf(false));
	write(U, "randfn_double", randfn_double());
	write(U, "randfn_float", randfn_float());
	write(U, "random_double", random_double());
	write(U, "random_float", random_float());
	write(U, "random_int", random_int());
	write(U, "clz32", clz32());
	write(U, "layout", layout());
	return 0;
}
