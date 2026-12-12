// Standalone C++ oracle for core/templates/sort_array (default build: DEBUG_ENABLED, so
// Validate is true by default).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/sort_array
//
// SortArray is unstable: sorting (key, id) pairs by key records the exact arrangement the
// algorithm produces for equal keys. Inputs are written in the goldens. Comparators that
// are not strict weak orderings are only used with Validate (ERR_BAD_COMPARE keeps the
// scans in bounds; without it the C++ reads out of the array).

#include "port_oracle_sa.h"

#include "core/templates/sort_array.h"

#include <cstdint>
#include <new>
#include <string>

using namespace PortOracleSA;

static const char *U = "core/templates/sort_array";

static std::vector<Val> calls;

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}

static Val take_calls() {
	Val v = enc_list(calls);
	calls.clear();
	return v;
}

struct KV {
	int key;
	int id;
};

struct KeyLess {
	bool operator()(const KV &p_a, const KV &p_b) const { return p_a.key < p_b.key; }
};

// Deterministic inputs (splitmix64).
static uint64_t rng_state = 0x0123456789abcdefULL;
static uint64_t next_rand() {
	rng_state += 0x9E3779B97F4A7C15ULL;
	uint64_t z = rng_state;
	z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ULL;
	z = (z ^ (z >> 27)) * 0x94D049BB133111EBULL;
	return z ^ (z >> 31);
}

static std::vector<int> keys(const char *p_pattern, int p_n) {
	std::vector<int> k(p_n);
	const std::string pat = p_pattern;
	for (int i = 0; i < p_n; i++) {
		if (pat == "sorted") {
			k[i] = i;
		} else if (pat == "reverse") {
			k[i] = p_n - 1 - i;
		} else if (pat == "few") {
			k[i] = int(next_rand() % 10);
		} else if (pat == "random") {
			k[i] = int(int32_t(uint32_t(next_rand())));
		} else if (pat == "equal") {
			k[i] = 7;
		} else if (pat == "pyramid") {
			k[i] = (p_n / 2) - (i < p_n / 2 ? (p_n / 2 - i) : (i - p_n / 2));
		} else { // sawtooth
			k[i] = i % 9 < 5 ? i % 9 : 8 - i % 9;
		}
	}
	return k;
}

static const char *PATTERNS[] = { "sorted", "reverse", "few", "random", "equal", "pyramid", "sawtooth" };

static Val ints(const std::vector<int> &p_v) {
	std::vector<Val> out;
	for (int x : p_v) {
		out.push_back(enc_int(x));
	}
	return enc_list(out);
}

static std::vector<KV> make(const std::vector<int> &p_keys) {
	std::vector<KV> a(p_keys.size());
	for (size_t i = 0; i < p_keys.size(); i++) {
		a[i] = { p_keys[i], int(i) };
	}
	return a;
}

static Val ids(const std::vector<KV> &p_a) {
	std::vector<Val> out;
	for (const KV &x : p_a) {
		out.push_back(enc_int(x.id));
	}
	return enc_list(out);
}

// Rows [pattern, keys, ids after sort, errors].
static Val sort_kv() {
	const int sizes[] = { 0, 1, 2, 3, 16, 17, 33, 100, 257, 1000 };
	std::vector<Val> rows;
	for (const char *pat : PATTERNS) {
		for (int n : sizes) {
			std::vector<int> k = keys(pat, n);
			std::vector<KV> a = make(k);
			SortArray<KV, KeyLess> s;
			s.sort(a.data(), n);
			rows.push_back(enc_list({ enc_string(pat), ints(k), ids(a), take_calls() }));
		}
	}
	return enc_list(rows);
}

// Rows [pattern, keys, nth, ids after nth_element].
static Val nth_kv() {
	const int sizes[] = { 1, 5, 17, 100, 257 };
	std::vector<Val> rows;
	for (const char *pat : PATTERNS) {
		for (int n : sizes) {
			const int nths[] = { 0, n / 3, n / 2, n - 1, n };
			std::vector<int> k = keys(pat, n);
			for (int nth : nths) {
				std::vector<KV> a = make(k);
				SortArray<KV, KeyLess> s;
				s.nth_element(0, n, nth, a.data());
				rows.push_back(enc_list({ enc_string(pat), ints(k), enc_int(nth), ids(a), take_calls() }));
			}
		}
	}
	return enc_list(rows);
}

// The heap functions on one input each: rows [op, keys, args, ids].
static Val heap_ops() {
	std::vector<Val> rows;
	std::vector<int> k = keys("few", 40);
	{
		std::vector<KV> a = make(k);
		SortArray<KV, KeyLess> s;
		s.make_heap(0, 40, a.data());
		rows.push_back(enc_list({ enc_string("make_heap(0, 40)"), ints(k), ids(a) }));
		s.sort_heap(0, 40, a.data());
		rows.push_back(enc_list({ enc_string("sort_heap(0, 40)"), ints(k), ids(a) }));
	}
	{
		std::vector<KV> a = make(k);
		SortArray<KV, KeyLess> s;
		s.partial_sort(0, 40, 10, a.data());
		rows.push_back(enc_list({ enc_string("partial_sort(0, 40, 10)"), ints(k), ids(a) }));
	}
	{
		std::vector<KV> a = make(k);
		SortArray<KV, KeyLess> s;
		s.partial_select(5, 40, 20, a.data());
		rows.push_back(enc_list({ enc_string("partial_select(5, 40, 20)"), ints(k), ids(a) }));
	}
	{
		std::vector<KV> a = make(k);
		SortArray<KV, KeyLess> s;
		s.insertion_sort(3, 30, a.data());
		rows.push_back(enc_list({ enc_string("insertion_sort(3, 30)"), ints(k), ids(a) }));
	}
	{
		std::vector<KV> a = make(k);
		SortArray<KV, KeyLess> s;
		s.sort_range(4, 37, a.data());
		rows.push_back(enc_list({ enc_string("sort_range(4, 37)"), ints(k), ids(a) }));
	}
	{
		std::vector<KV> a = make(k);
		SortArray<KV, KeyLess> s;
		const int64_t cut = s.partitioner(0, 40, 17, a.data());
		rows.push_back(enc_list({ enc_string("partitioner(0, 40, 17)"), ints(k), ids(a), enc_int(cut) }));
	}
	return enc_list(rows);
}

// median_of_3_index for every ordering of three values: rows [a, b, c, index].
static Val median_of_3() {
	std::vector<Val> rows;
	SortArray<int> s;
	for (int a = 0; a < 3; a++) {
		for (int b = 0; b < 3; b++) {
			for (int c = 0; c < 3; c++) {
				const int v[] = { a, b, c };
				rows.push_back(enc_list({ enc_int(a), enc_int(b), enc_int(c), enc_int(s.median_of_3_index(v, 0, 1, 2)) }));
			}
		}
	}
	return enc_list(rows);
}

static Val bitlog() {
	SortArray<int> s;
	const int64_t ns[] = { 1, 2, 3, 4, 7, 8, 9, 1023, 1024, int64_t(1) << 62, INT64_MAX };
	std::vector<Val> rows;
	for (int64_t n : ns) {
		rows.push_back(enc_list({ enc_int(n), enc_int(s.bitlog(n)) }));
	}
	return enc_list(rows);
}

struct AlwaysTrue {
	bool operator()(const KV &, const KV &) const { return true; }
};
struct AlwaysFalse {
	bool operator()(const KV &, const KV &) const { return false; }
};
struct LessEqual {
	bool operator()(const KV &p_a, const KV &p_b) const { return p_a.key <= p_b.key; }
};

// Comparators that are not strict weak orderings, with Validate: rows [comparator, keys,
// ids, errors] for sort and nth_element.
static Val bad_compare() {
	std::vector<Val> rows;
	const int sizes[] = { 5, 17, 40 };
	for (int n : sizes) {
		std::vector<int> k = keys("few", n);
		{
			std::vector<KV> a = make(k);
			SortArray<KV, AlwaysTrue, true> s;
			s.sort(a.data(), n);
			rows.push_back(enc_list({ enc_string("AlwaysTrue sort"), ints(k), ids(a), take_calls() }));
		}
		{
			std::vector<KV> a = make(k);
			SortArray<KV, AlwaysFalse, true> s;
			s.sort(a.data(), n);
			rows.push_back(enc_list({ enc_string("AlwaysFalse sort"), ints(k), ids(a), take_calls() }));
		}
		{
			std::vector<KV> a = make(k);
			SortArray<KV, LessEqual, true> s;
			s.sort(a.data(), n);
			rows.push_back(enc_list({ enc_string("LessEqual sort"), ints(k), ids(a), take_calls() }));
		}
		{
			std::vector<KV> a = make(k);
			SortArray<KV, AlwaysTrue, true> s;
			s.nth_element(0, n, n / 2, a.data());
			rows.push_back(enc_list({ enc_string("AlwaysTrue nth_element"), ints(k), ids(a), take_calls() }));
		}
	}
	return enc_list(rows);
}

// --- element lifecycle ----------------------------------------------------------------------

// Logs copies, copy assignments and destructions with an identity (constructions from a key
// are not recorded). Moves (std::swap in SWAP) steal the identity silently: C++ moves have no
// Rust counterpart (bytes are moved, a moved-from value is never dropped).
static std::vector<std::string> life;
static int next_id = 1;

struct Tracked {
	int id = 0;
	int value = 0;

	explicit Tracked(int p_value) :
			id(next_id++), value(p_value) {}
	Tracked(const Tracked &p_other) :
			id(next_id++), value(p_other.value) { life.push_back("copy_" + std::to_string(p_other.id) + "_" + std::to_string(id)); }
	Tracked(Tracked &&p_other) :
			id(p_other.id), value(p_other.value) { p_other.id = 0; }
	Tracked &operator=(const Tracked &p_other) {
		value = p_other.value;
		life.push_back("assign_" + std::to_string(p_other.id) + "_" + std::to_string(id));
		return *this;
	}
	Tracked &operator=(Tracked &&p_other) {
		id = p_other.id;
		value = p_other.value;
		p_other.id = 0;
		return *this;
	}
	bool operator<(const Tracked &p_other) const { return value < p_other.value; }
	~Tracked() {
		if (id) {
			life.push_back("dtor_" + std::to_string(id));
		}
	}
};

// The keys of a lifecycle row: a permutation (pattern 0) or a reversed run (pattern 1).
static int lifecycle_key(int p_pattern, int p_i, int p_n) {
	return p_pattern == 0 ? (p_i * 7 + 3) % p_n : p_n - p_i;
}

// Rows [operation, pattern, n, lifecycle events…, values after]: the copies, copy assignments
// and destructions of each algorithm, in order (sizes 5: insertion sort; 17 and 33: introsort,
// then the unguarded insertion sort; the heap functions directly).
static Val lifecycle() {
	std::vector<Val> rows;
	const char *ops[] = { "sort", "partial_sort", "nth_element", "make_heap+sort_heap" };
	for (const char *op : ops) {
		for (int pattern = 0; pattern < 2; pattern++) {
			for (int n : { 5, 17, 33 }) {
				next_id = 1;
				Tracked *arr = static_cast<Tracked *>(operator new(sizeof(Tracked) * n));
				for (int i = 0; i < n; i++) {
					new (&arr[i]) Tracked(lifecycle_key(pattern, i, n));
				}
				life.clear();
				SortArray<Tracked> sorter;
				const std::string o = op;
				if (o == "sort") {
					sorter.sort(arr, n);
				} else if (o == "partial_sort") {
					sorter.partial_sort(0, n, n / 2, arr);
				} else if (o == "nth_element") {
					sorter.nth_element(0, n, n / 3, arr);
				} else {
					sorter.make_heap(0, n, arr);
					sorter.sort_heap(0, n, arr);
				}
				std::vector<Val> events;
				for (const std::string &e : life) {
					events.push_back(enc_string(e));
				}
				std::vector<Val> values;
				for (int i = 0; i < n; i++) {
					values.push_back(enc_int(arr[i].value));
				}
				rows.push_back(enc_list({ enc_string(op), enc_int(pattern), enc_int(n), enc_list(events), enc_list(values) }));
				for (int i = 0; i < n; i++) {
					arr[i].~Tracked();
				}
				operator delete(arr);
				life.clear();
			}
		}
	}
	return enc_list(rows);
}

int main() {
	write(U, "sort_kv", sort_kv());
	write(U, "nth_kv", nth_kv());
	write(U, "heap_ops", heap_ops());
	write(U, "median_of_3", median_of_3());
	write(U, "bitlog", bitlog());
	write(U, "bad_compare", bad_compare());
	write(U, "constants", enc_list({ enc_bool(SORT_ARRAY_VALIDATE_ENABLED) }));
	write(U, "lifecycle", lifecycle());
	return 0;
}
