// Standalone C++ oracle for core/templates/hashfuncs (single precision; the double variant
// is core__templates__hashfuncs.double.cpp).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/hashfuncs
//
// Every hash function over integer, bit-pattern (±0, NaNs with payloads, ±inf, denormals)
// and buffer inputs; HashMapHasherDefault for each key type (integers, character types,
// float/double, pointers, C strings, enums, Pair, a self hashing type); HashHasher;
// HashMapComparatorDefault (==, Math::is_same, C string pointers, Pair, a self comparing
// type); the prime tables and fastmod against `%`.

#include "core__templates__hashfuncs_oracle.h"

#include <cstdio>
#include <string>

enum class SmallEnum : int8_t {
	A = -1,
	B = 7,
};
enum class BigEnum : uint64_t {
	X = 0xffffffffffffffff,
	Y = 3,
};
struct SelfHash {
	uint32_t v;
	uint32_t hash() const { return v * 3u + 1u; }
};
struct SelfSame {
	int v;
	bool is_same(const SelfSame &p_o) const { return v % 10 == p_o.v % 10; }
};

static std::vector<std::vector<uint8_t>> buffers() {
	std::vector<std::vector<uint8_t>> r;
	for (int len = 0; len <= 12; len++) {
		std::vector<uint8_t> b;
		for (int i = 0; i < len; i++) {
			b.push_back(uint8_t(i * 37 + 11));
		}
		r.push_back(b);
	}
	std::vector<uint8_t> all;
	for (int i = 0; i < 256; i++) {
		all.push_back(uint8_t(255 - i));
	}
	r.push_back(all);
	return r;
}
static const std::vector<uint32_t> SEEDS = { 5381, 0, 0xffffffff, HASH_MURMUR3_SEED, 0xdeadbeef };

static Val djb2() {
	static const char *strs[] = { "", "a", "ab", "Godot", "hello world", "\xc3\xa9t\xc3\xa9", "\x7f\x80\xff" };
	std::vector<Val> rows;
	for (const char *s : strs) {
		std::vector<uint8_t> b(s, s + strlen(s));
		rows.push_back(enc_list({ enc_bytes(b), enc_uint(hash_djb2(s)) }));
	}
	return enc_list(rows);
}

static Val djb2_buffer() {
	std::vector<Val> rows;
	for (const std::vector<uint8_t> &b : buffers()) {
		for (uint32_t p : SEEDS) {
			rows.push_back(enc_list({ enc_bytes(b), enc_uint(p), enc_uint(hash_djb2_buffer(b.data(), (int)b.size(), p)) }));
		}
	}
	return enc_list(rows);
}

static Val murmur3_buffer() {
	std::vector<Val> rows;
	for (const std::vector<uint8_t> &b : buffers()) {
		for (uint32_t s : SEEDS) {
			rows.push_back(enc_list({ enc_bytes(b), enc_uint(s), enc_uint(hash_murmur3_buffer(b.data(), (int)b.size(), s)) }));
		}
	}
	return enc_list(rows);
}

static Val djb2_one_32() {
	std::vector<Val> rows;
	for (uint32_t a : U32S) {
		for (uint32_t p : U32S) {
			rows.push_back(enc_list({ enc_uint(a), enc_uint(p), enc_uint(hash_djb2_one_32(a, p)) }));
		}
	}
	return enc_list(rows);
}

static Val one_uint64() {
	std::vector<Val> rows;
	for (uint64_t v : U64S) {
		rows.push_back(enc_list({ enc_uint(v), enc_uint(hash_one_uint64(v)) }));
	}
	return enc_list(rows);
}

static Val murmur3_64() {
	std::vector<Val> rows;
	for (uint64_t k : U64S) {
		for (uint64_t s : U64S) {
			rows.push_back(enc_list({ enc_uint(k), enc_uint(s), enc_uint(hash64_murmur3_64(k, s)) }));
		}
	}
	return enc_list(rows);
}

static Val murmur3_one_32() {
	std::vector<Val> rows;
	for (uint32_t v : U32S) {
		for (uint32_t s : U32S) {
			rows.push_back(enc_list({ enc_uint(v), enc_uint(s), enc_uint(hash_murmur3_one_32(v, s)) }));
		}
	}
	return enc_list(rows);
}

static Val murmur3_one_64() {
	std::vector<Val> rows;
	for (uint64_t v : U64S) {
		for (uint32_t s : U32S) {
			rows.push_back(enc_list({ enc_uint(v), enc_uint(s), enc_uint(hash_murmur3_one_64(v, s)) }));
		}
	}
	return enc_list(rows);
}

static Val murmur3_one_float() {
	std::vector<Val> rows;
	for (uint32_t bits : F32_BITS) {
		for (uint32_t s : SEEDS) {
			rows.push_back(enc_list({ enc_uint(bits), enc_uint(s), enc_uint(hash_murmur3_one_float(f32_from_bits(bits), s)) }));
		}
	}
	return enc_list(rows);
}

static Val murmur3_one_double() {
	std::vector<Val> rows;
	for (uint64_t bits : F64_BITS) {
		for (uint32_t s : SEEDS) {
			rows.push_back(enc_list({ enc_uint(bits), enc_uint(s), enc_uint(hash_murmur3_one_double(f64_from_bits(bits), s)) }));
		}
	}
	return enc_list(rows);
}

// real_t is float here: the float inputs.
static Val murmur3_one_real() {
	std::vector<Val> rows;
	for (uint32_t bits : F32_BITS) {
		for (uint32_t s : SEEDS) {
			rows.push_back(enc_list({ enc_uint(bits), enc_uint(s), enc_uint(hash_murmur3_one_real(f32_from_bits(bits), s)) }));
		}
	}
	return enc_list(rows);
}

static Val rotl32() {
	std::vector<Val> rows;
	for (uint32_t x : U32S) {
		for (int r = 1; r <= 31; r++) {
			rows.push_back(enc_list({ enc_uint(x), enc_int(r), enc_uint(hash_rotl32(x, int8_t(r))) }));
		}
	}
	return enc_list(rows);
}

static Val fmix32() {
	std::vector<Val> rows;
	for (uint32_t x : U32S) {
		rows.push_back(enc_list({ enc_uint(x), enc_uint(hash_fmix32(x)) }));
	}
	return enc_list(rows);
}

static Val djb2_one_float() {
	std::vector<Val> rows;
	for (uint64_t bits : F64_BITS) {
		for (uint32_t p : SEEDS) {
			rows.push_back(enc_list({ enc_uint(bits), enc_uint(p), enc_uint(hash_djb2_one_float(f64_from_bits(bits), p)) }));
		}
	}
	return enc_list(rows);
}

static Val djb2_one_float_64() {
	std::vector<Val> rows;
	for (uint64_t bits : F64_BITS) {
		for (uint64_t p : U64S) {
			rows.push_back(enc_list({ enc_uint(bits), enc_uint(p), enc_uint(hash_djb2_one_float_64(f64_from_bits(bits), p)) }));
		}
	}
	return enc_list(rows);
}

static Val djb2_one_64() {
	std::vector<Val> rows;
	for (uint64_t v : U64S) {
		for (uint64_t p : U64S) {
			rows.push_back(enc_list({ enc_uint(v), enc_uint(p), enc_uint(hash_djb2_one_64(v, p)) }));
		}
	}
	return enc_list(rows);
}

static std::vector<Val> rows;
static void row(const std::string &p_label, uint64_t p_v) {
	rows.push_back(enc_list({ enc_string(p_label), enc_uint(p_v) }));
}
static Val take_rows() {
	Val v = enc_list(rows);
	rows.clear();
	return v;
}
static std::string hex32(uint32_t p_v) {
	char buf[16];
	snprintf(buf, sizeof(buf), "%08x", p_v);
	return buf;
}
static std::string hex64(uint64_t p_v) {
	char buf[24];
	snprintf(buf, sizeof(buf), "%016llx", (unsigned long long)p_v);
	return buf;
}

// Rows [label, HashMapHasherDefault::hash(value)].
static Val hasher_default() {
	row("uint8_t 0", HashMapHasherDefault::hash(uint8_t(0)));
	row("uint8_t 255", HashMapHasherDefault::hash(uint8_t(255)));
	row("int8_t -1", HashMapHasherDefault::hash(int8_t(-1)));
	row("int8_t 127", HashMapHasherDefault::hash(int8_t(127)));
	row("uint16_t 65535", HashMapHasherDefault::hash(uint16_t(65535)));
	row("int16_t -2", HashMapHasherDefault::hash(int16_t(-2)));
	row("uint32_t deadbeef", HashMapHasherDefault::hash(uint32_t(0xdeadbeef)));
	row("int32_t -5", HashMapHasherDefault::hash(int32_t(-5)));
	row("uint64_t deadbeefcafebabe", HashMapHasherDefault::hash(uint64_t(0xdeadbeefcafebabe)));
	row("int64_t -1", HashMapHasherDefault::hash(int64_t(-1)));
	row("char16_t e9", HashMapHasherDefault::hash(char16_t(0xe9)));
	row("char16_t ffff", HashMapHasherDefault::hash(char16_t(0xffff)));
	row("char32_t 1f600", HashMapHasherDefault::hash(char32_t(0x1f600)));
	row("char32_t ffffffff", HashMapHasherDefault::hash(char32_t(0xffffffff)));
	row("wchar_t 97", HashMapHasherDefault::hash(wchar_t(97)));
	row("wchar_t -1", HashMapHasherDefault::hash(wchar_t(-1)));
	for (uint32_t bits : F32_BITS) {
		row("float " + hex32(bits), HashMapHasherDefault::hash(f32_from_bits(bits)));
	}
	for (uint64_t bits : F64_BITS) {
		row("double " + hex64(bits), HashMapHasherDefault::hash(f64_from_bits(bits)));
	}
	row("pointer 1234", HashMapHasherDefault::hash((const int *)0x1234));
	row("pointer deadbeef00", HashMapHasherDefault::hash((void *)0xdeadbeef00));
	row("C string Godot", HashMapHasherDefault::hash((const char *)"Godot"));
	row("C string empty", HashMapHasherDefault::hash((const char *)""));
	row("SmallEnum A", HashMapHasherDefault::hash(SmallEnum::A));
	row("SmallEnum B", HashMapHasherDefault::hash(SmallEnum::B));
	row("BigEnum X", HashMapHasherDefault::hash(BigEnum::X));
	row("BigEnum Y", HashMapHasherDefault::hash(BigEnum::Y));
	row("Pair<int32_t, float> -3 1.5", HashMapHasherDefault::hash(Pair<int32_t, float>(-3, 1.5f)));
	row("Pair<uint64_t, SmallEnum> 7 B", HashMapHasherDefault::hash(Pair<uint64_t, SmallEnum>(7, SmallEnum::B)));
	row("SelfHash 5", HashMapHasherDefault::hash(SelfHash{ 5 }));
	return take_rows();
}

static Val hash_hasher() {
	row("int32_t -1", HashHasher::hash(int32_t(-1)));
	row("uint32_t deadbeef", HashHasher::hash(uint32_t(0xdeadbeef)));
	row("int64_t -2", HashHasher::hash(int64_t(-2)));
	row("uint64_t deadbeefcafebabe", HashHasher::hash(uint64_t(0xdeadbeefcafebabe)));
	return take_rows();
}

// Rows [label, HashMapComparatorDefault<T>::compare(a, b)].
static Val comparator_default() {
	const float fnan = f32_from_bits(0x7fc00000);
	const float fnan2 = f32_from_bits(0xffc00001);
	const double dnan = f64_from_bits(0x7ff8000000000000);
	const double dnan2 = f64_from_bits(0xfff0000000000001);
	row("int 1 1", HashMapComparatorDefault<int>::compare(1, 1));
	row("int 1 2", HashMapComparatorDefault<int>::compare(1, 2));
	row("bool true true", HashMapComparatorDefault<bool>::compare(true, true));
	row("bool true false", HashMapComparatorDefault<bool>::compare(true, false));
	row("float NaN NaN", HashMapComparatorDefault<float>::compare(fnan, fnan));
	row("float NaN other NaN", HashMapComparatorDefault<float>::compare(fnan, fnan2));
	row("float 0 -0", HashMapComparatorDefault<float>::compare(0.0f, -0.0f));
	row("float 1 2", HashMapComparatorDefault<float>::compare(1.0f, 2.0f));
	row("float 1 NaN", HashMapComparatorDefault<float>::compare(1.0f, fnan));
	row("double NaN other NaN", HashMapComparatorDefault<double>::compare(dnan, dnan2));
	row("double 0 -0", HashMapComparatorDefault<double>::compare(0.0, -0.0));
	row("double 1.5 1.5", HashMapComparatorDefault<double>::compare(1.5, 1.5));
	row("double 1 NaN", HashMapComparatorDefault<double>::compare(1.0, dnan));
	const char *a = "Godot";
	static char b[] = "Godot";
	row("C string same pointer", HashMapComparatorDefault<const char *>::compare(a, a));
	row("C string same content", HashMapComparatorDefault<const char *>::compare(a, b));
	int x = 0;
	int y = 0;
	row("pointer same", HashMapComparatorDefault<int *>::compare(&x, &x));
	row("pointer different", HashMapComparatorDefault<int *>::compare(&x, &y));
	row("Pair<float, float> NaN 1", HashMapComparatorDefault<Pair<float, float>>::compare(Pair<float, float>(fnan, 1.0f), Pair<float, float>(fnan, 1.0f)));
	row("Pair<int, int> 1 2", HashMapComparatorDefault<Pair<int, int>>::compare(Pair<int, int>(1, 2), Pair<int, int>(1, 2)));
	row("SmallEnum A A", HashMapComparatorDefault<SmallEnum>::compare(SmallEnum::A, SmallEnum::A));
	row("SmallEnum A B", HashMapComparatorDefault<SmallEnum>::compare(SmallEnum::A, SmallEnum::B));
	row("SelfSame 13 23", HashMapComparatorDefault<SelfSame>::compare(SelfSame{ 13 }, SelfSame{ 23 }));
	row("SelfSame 13 14", HashMapComparatorDefault<SelfSame>::compare(SelfSame{ 13 }, SelfSame{ 14 }));
	return take_rows();
}

static Val primes() {
	std::vector<Val> p;
	std::vector<Val> inv;
	for (uint32_t i = 0; i < HASH_TABLE_SIZE_MAX; i++) {
		p.push_back(enc_uint(hash_table_size_primes[i]));
		inv.push_back(enc_uint(hash_table_size_primes_inv[i]));
	}
	return enc_list({ enc_uint(HASH_TABLE_SIZE_MAX), enc_list(p), enc_list(inv) });
}

// Rows [i, n, fastmod(n, inv[i], primes[i]), n % primes[i]].
static Val fastmod_rows() {
	std::vector<Val> r;
	for (uint32_t i = 0; i < HASH_TABLE_SIZE_MAX; i++) {
		const uint32_t d = hash_table_size_primes[i];
		const uint32_t ns[] = { 0, 1, d - 1, d, d + 1, 2 * d + 3, 0x7fffffff, 0xffffffff, 123456789 };
		for (uint32_t n : ns) {
			r.push_back(enc_list({ enc_uint(i), enc_uint(n), enc_uint(fastmod(n, hash_table_size_primes_inv[i], d)), enc_uint(n % d) }));
		}
	}
	return enc_list(r);
}

int main() {
	write(U, "djb2", djb2());
	write(U, "djb2_buffer", djb2_buffer());
	write(U, "murmur3_buffer", murmur3_buffer());
	write(U, "djb2_one_32", djb2_one_32());
	write(U, "one_uint64", one_uint64());
	write(U, "murmur3_64", murmur3_64());
	write(U, "murmur3_one_32", murmur3_one_32());
	write(U, "murmur3_one_64", murmur3_one_64());
	write(U, "murmur3_one_float", murmur3_one_float());
	write(U, "murmur3_one_double", murmur3_one_double());
	write(U, "murmur3_one_real", murmur3_one_real());
	write(U, "rotl32", rotl32());
	write(U, "fmix32", fmix32());
	write(U, "djb2_one_float", djb2_one_float());
	write(U, "djb2_one_float_64", djb2_one_float_64());
	write(U, "djb2_one_64", djb2_one_64());
	write(U, "hasher_default", hasher_default());
	write(U, "hash_hasher", hash_hasher());
	write(U, "comparator_default", comparator_default());
	write(U, "primes", primes());
	write(U, "fastmod", fastmod_rows());
	return 0;
}
