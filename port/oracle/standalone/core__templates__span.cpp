// Standalone C++ oracle for core/templates/span (default build: DEBUG_ENABLED).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/span
//
// Constructors (the DEBUG_ENABLED null check, string literals), the search algorithms on
// valid ranges (the engine's callers check them; out-of-range reads are undefined), bisect,
// max, reinterpret, equality across element types, and the CRASH_COND of operator[] (in a
// forked child).

#include "core__templates__span_oracle.h"

static Val ctor() {
	std::vector<Val> rows;
	Span<int> d;
	rows.push_back(enc_list({ enc_string("Span()"), enc_bool(d.ptr() == nullptr), enc_uint(d.size()), enc_bool(d.is_empty()), take_calls() }));
	Span<int> n(nullptr, 5);
	rows.push_back(enc_list({ enc_string("Span(nullptr, 5)"), enc_bool(n.ptr() == nullptr), enc_uint(n.size()), enc_bool(n.is_empty()), take_calls() }));
	Span<int> z(nullptr, 0);
	rows.push_back(enc_list({ enc_string("Span(nullptr, 0)"), enc_bool(z.ptr() == nullptr), enc_uint(z.size()), enc_bool(z.is_empty()), take_calls() }));
	static const int one = 7;
	Span<int> o(&one, 1);
	rows.push_back(enc_list({ enc_string("Span(&one, 1)"), enc_bool(o.ptr() == &one), enc_uint(o.size()), enc_bool(o.is_empty()), take_calls() }));
	return enc_list(rows);
}

// Rows [name, size] of spans built from C arrays and string literals.
static Val from_array() {
	static const int ints[] = { 0, 1, 2, 3, 4, 5 };
	static const uint32_t u32z[] = { 1, 2, 0 };
	static const uint8_t u8z[] = { 1, 0 };
	static const char ab[] = { 'a', 'b' };
	static const char a0[] = { 'a', 0 };
	static const char a00[] = { 'a', 0, 0 };
	static const char zero[] = { 0 };
	std::vector<Val> rows;
	auto row = [&](const char *p_name, uint64_t p_size) {
		rows.push_back(enc_list({ enc_string(p_name), enc_uint(p_size) }));
	};
	row("int[6]", Span<int>(ints).size());
	row("uint32_t{1, 2, 0}", Span<uint32_t>(u32z).size());
	row("uint8_t{1, 0}", Span<uint8_t>(u8z).size());
	row("char \"abc\"", Span<char>("abc").size());
	row("char \"\"", Span<char>("").size());
	row("char{'a', 'b'}", Span<char>(ab).size());
	row("char{'a', 0}", Span<char>(a0).size());
	row("char{'a', 0, 0}", Span<char>(a00).size());
	row("char{0}", Span<char>(zero).size());
	row("char16_t u\"ab\"", Span<char16_t>(u"ab").size());
	row("char32_t U\"122345\"", Span<char32_t>(U"122345").size());
	row("char32_t U\"\"", Span<char32_t>(U"").size());
	row("wchar_t L\"ab\"", Span<wchar_t>(L"ab").size());
	return enc_list(rows);
}

static Val find() {
	Span<int> s(DATA);
	const int vals[] = { 1, 5, 3, 7, 9 };
	const uint64_t froms[] = { 0, 1, 2, 3, 5, 10, 11, 12, 100 };
	std::vector<Val> rows;
	for (int v : vals) {
		for (uint64_t f : froms) {
			rows.push_back(enc_list({ enc_int(v), enc_uint(f), enc_int(s.find(v, f)) }));
		}
	}
	return enc_list(rows);
}

static const std::vector<std::vector<int>> PATTERNS = { { 1, 5 }, { 5, 3, 5 }, { 3 }, {}, { 9, 2, 6 }, { 4, 1, 5, 9 }, { 3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5 }, { 7 }, { 5 } };

static Val find_sequence() {
	Span<int> s(DATA);
	const uint64_t froms[] = { 0, 1, 2, 5, 9, 10, 11, 12 };
	std::vector<Val> rows;
	for (size_t p = 0; p < PATTERNS.size(); p++) {
		Span<int> pat(PATTERNS[p].data(), PATTERNS[p].size());
		for (uint64_t f : froms) {
			rows.push_back(enc_list({ enc_uint(p), enc_uint(f), enc_int(s.find_sequence(pat, f)) }));
		}
	}
	return enc_list(rows);
}

// rfind(val, from) for from < size(); rfind(val) on DATA and on an empty span.
static Val rfind() {
	Span<int> s(DATA);
	const int vals[] = { 1, 5, 3, 7, 9 };
	std::vector<Val> rows;
	for (int v : vals) {
		for (uint64_t f = 0; f < s.size(); f++) {
			rows.push_back(enc_list({ enc_int(v), enc_uint(f), enc_int(s.rfind(v, f)) }));
		}
		rows.push_back(enc_list({ enc_int(v), enc_string("rfind(val)"), enc_int(s.rfind(v)) }));
	}
	Span<int> e;
	rows.push_back(enc_list({ enc_int(1), enc_string("empty rfind(val)"), enc_int(e.rfind(1)) }));
	return enc_list(rows);
}

// rfind_sequence(span, from) for from + span.size() <= size(); rfind_sequence(span), also
// with a pattern longer than the data (the start wraps negative: -1).
static Val rfind_sequence() {
	Span<int> s(DATA);
	std::vector<Val> rows;
	for (size_t p = 0; p < PATTERNS.size(); p++) {
		Span<int> pat(PATTERNS[p].data(), PATTERNS[p].size());
		for (uint64_t f = 0; f + pat.size() <= s.size(); f++) {
			rows.push_back(enc_list({ enc_uint(p), enc_uint(f), enc_int(s.rfind_sequence(pat, f)) }));
		}
		rows.push_back(enc_list({ enc_uint(p), enc_string("rfind_sequence(span)"), enc_int(s.rfind_sequence(pat)) }));
	}
	static const int longer[] = { 3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8 };
	rows.push_back(enc_list({ enc_string("longer"), enc_string("rfind_sequence(span)"), enc_int(s.rfind_sequence(Span<int>(longer))) }));
	return enc_list(rows);
}

static Val count() {
	Span<int> s(DATA);
	std::vector<Val> rows;
	for (int v = 0; v <= 10; v++) {
		rows.push_back(enc_list({ enc_int(v), enc_uint(s.count(v)) }));
	}
	Span<int> e;
	rows.push_back(enc_list({ enc_string("empty"), enc_uint(e.count(1)) }));
	return enc_list(rows);
}

struct Greater {
	bool operator()(const int &p_a, const int &p_b) const { return p_a > p_b; }
};

// Rows [comparator, value, before, index].
static Val bisect() {
	static const int asc[] = { 1, 2, 2, 2, 3, 5, 8, 8, 13 };
	static const int desc[] = { 13, 8, 8, 5, 3, 2, 2, 2, 1 };
	const int vals[] = { 0, 1, 2, 3, 4, 8, 13, 14 };
	std::vector<Val> rows;
	for (int v : vals) {
		for (int before = 0; before < 2; before++) {
			rows.push_back(enc_list({ enc_string("default"), enc_int(v), enc_bool(before), enc_uint(Span<int>(asc).bisect(v, before)) }));
			rows.push_back(enc_list({ enc_string("greater"), enc_int(v), enc_bool(before), enc_uint(Span<int>(desc).bisect(v, before, Greater())) }));
		}
	}
	Span<int> e;
	rows.push_back(enc_list({ enc_string("empty"), enc_int(1), enc_bool(true), enc_uint(e.bisect(1, true)) }));
	return enc_list(rows);
}

static Val max() {
	static const int a[] = { 3, 9, 2, 9, -1 };
	static const int b[] = { -5 };
	static const double c[] = { 1.0, std::numeric_limits<double>::quiet_NaN(), 3.0 };
	static const double d[] = { std::numeric_limits<double>::quiet_NaN(), 1.0 };
	static const double e[] = { -0.0, 0.0 };
	return enc_list({ enc_int(Span<int>(a).max()), enc_int(Span<int>(b).max()), enc_float(Span<double>(c).max()), enc_float(Span<double>(d).max()), enc_float(Span<double>(e).max()) });
}

static Val reinterpret() {
	static const uint32_t w[] = { 0x04030201, 0x08070605, 0x0c0b0a09 };
	Span<uint32_t> s(w);
	Span<uint8_t> b = s.reinterpret<uint8_t>();
	Span<uint16_t> h = s.reinterpret<uint16_t>();
	Span<uint64_t> q = s.reinterpret<uint64_t>();
	std::vector<Val> bytes, halves;
	for (uint8_t x : b) {
		bytes.push_back(enc_uint(x));
	}
	for (uint16_t x : h) {
		halves.push_back(enc_uint(x));
	}
	return enc_list({ enc_list(bytes), enc_list(halves), enc_uint(q.size()), enc_uint(q[0]), take_calls() });
}

// Rows [name, ==, !=].
static Val equality() {
	static const int i3[] = { 1, 2, 3 };
	static const int i3b[] = { 1, 2, 3 };
	static const int i2[] = { 1, 2 };
	static const int64_t l3[] = { 1, 2, 3 };
	static const int m1[] = { -1 };
	static const uint8_t u8m[] = { 255 };
	static const int8_t i8m[] = { -1 };
	static const float f0[] = { 0.0f };
	static const double dn0[] = { -0.0 };
	static const double nan[] = { std::numeric_limits<double>::quiet_NaN() };
	static const float half[] = { 0.5f };
	static const double halfd[] = { 0.5 };
	static const float tenth[] = { 0.1f };
	static const double tenthd[] = { 0.1 };
	std::vector<Val> rows;
	auto row = [&](const char *p_name, bool p_eq, bool p_ne) {
		rows.push_back(enc_list({ enc_string(p_name), enc_bool(p_eq), enc_bool(p_ne) }));
	};
	row("int == int", Span<int>(i3) == Span<int>(i3b), Span<int>(i3) != Span<int>(i3b));
	row("int[3] == int[2]", Span<int>(i3) == Span<int>(i2), Span<int>(i3) != Span<int>(i2));
	row("int == int64", Span<int>(i3) == Span<int64_t>(l3), Span<int>(i3) != Span<int64_t>(l3));
	row("uint8 255 == int8 -1", Span<uint8_t>(u8m) == Span<int8_t>(i8m), Span<uint8_t>(u8m) != Span<int8_t>(i8m));
	row("int -1 == int8 -1", Span<int>(m1) == Span<int8_t>(i8m), Span<int>(m1) != Span<int8_t>(i8m));
	row("float 0 == double -0", Span<float>(f0) == Span<double>(dn0), Span<float>(f0) != Span<double>(dn0));
	row("double NaN == double NaN", Span<double>(nan) == Span<double>(nan), Span<double>(nan) != Span<double>(nan));
	row("float 0.5 == double 0.5", Span<float>(half) == Span<double>(halfd), Span<float>(half) != Span<double>(halfd));
	row("float 0.1 == double 0.1", Span<float>(tenth) == Span<double>(tenthd), Span<float>(tenth) != Span<double>(tenthd));
	row("empty == empty", Span<int>() == Span<int>(), Span<int>() != Span<int>());
	row("char32 U\"abc\" == uint8 \"abc\"", Span<char32_t>(U"abc") == Span<char>("abc").reinterpret<uint8_t>(), Span<char32_t>(U"abc") != Span<char>("abc").reinterpret<uint8_t>());
	return enc_list(rows);
}

static void f_index_out_of_bounds() {
	static const int a[] = { 1, 2, 3 };
	Span<int> s(a);
	volatile uint64_t i = 3;
	(void)s[i];
}

// [sizeof, alignof] of Span<int>.
static Val layout() {
	return enc_list({ enc_uint(sizeof(Span<int>)), enc_uint(alignof(Span<int>)) });
}

int main() {
	write(U, "ctor", ctor());
	write(U, "from_array", from_array());
	write(U, "find", find());
	write(U, "find_sequence", find_sequence());
	write(U, "rfind", rfind());
	write(U, "rfind_sequence", rfind_sequence());
	write(U, "count", count());
	write(U, "bisect", bisect());
	write(U, "max", max());
	write(U, "reinterpret", reinterpret());
	write(U, "equality", equality());
	write(U, "index_out_of_bounds", in_child(f_index_out_of_bounds));
	write(U, "layout", layout());
	return 0;
}
