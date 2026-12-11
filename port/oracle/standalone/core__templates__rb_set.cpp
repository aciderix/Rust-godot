// Standalone C++ oracle for core/templates/rb_set.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/rb_set
//
// rb_set.h is used unchanged; `-fno-access-control` lets the oracle read the private tree
// (shape in pre-order: [value, color] per element, "nil" for the sentinel) and call
// `_set_color` on the sentinel. memory.cpp (allocation, `_GlobalNilClass::_nil`) is compiled
// in unchanged; its error reports and those of rb_set.h are recorded.
// oracle: defines -fno-access-control -ffunction-sections -Wl,--gc-sections

#include "port_oracle_sa.h"

#include "core/os/memory.cpp"
#include "core/templates/rb_set.h"

using namespace PortOracleSA;

static const char *U = "core/templates/rb_set";

static std::vector<Val> calls;

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_flush_stdout() {
	calls.push_back(enc_string("flush"));
}

static Val take_calls() {
	Val v = enc_list(calls);
	calls.clear();
	return v;
}

struct Greater {
	bool operator()(int p_a, int p_b) const { return p_a > p_b; }
};

static int allocs = 0;
static int frees = 0;
struct CountingAllocator {
	static void *alloc(size_t p_memory) {
		allocs++;
		return DefaultAllocator::alloc(p_memory);
	}
	static void free(void *p_ptr) {
		frees++;
		DefaultAllocator::free(p_ptr);
	}
};

template <typename S, typename E>
static void shape_rec(const S &p_s, E *p_e, std::vector<Val> &r_out) {
	if (p_e == p_s._data._nil) {
		r_out.push_back(enc_string("nil"));
		return;
	}
	r_out.push_back(enc_list({ enc_int(p_e->value), enc_int(p_e->color) }));
	shape_rec(p_s, p_e->left, r_out);
	shape_rec(p_s, p_e->right, r_out);
}

template <typename S>
static Val shape(const S &p_s) {
	std::vector<Val> out;
	if (p_s._data._root) {
		shape_rec(p_s, p_s._data._root->left, out);
	}
	return enc_list(out);
}

template <typename S>
static Val values(const S &p_s) {
	std::vector<Val> out;
	for (const int &v : p_s) {
		out.push_back(enc_int(v));
	}
	return enc_list(out);
}

template <typename S>
static Val values_backward(const S &p_s) {
	std::vector<Val> out;
	for (auto *e = p_s.back(); e; e = e->prev()) {
		out.push_back(enc_int(e->get()));
	}
	return enc_list(out);
}

template <typename S>
static Val state(const S &p_s) {
	return enc_list({ enc_int(p_s.size()), enc_bool(p_s.is_empty()), enc_int(p_s.calculate_depth()), values(p_s), values_backward(p_s), shape(p_s) });
}

// Pseudo-random inserts and erases: rows [op, value, result, size, depth], and the state
// every 50 operations.
static Val sequence() {
	RBSet<int> s;
	std::vector<Val> rows;
	std::vector<Val> states;
	for (int i = 0; i < 300; i++) {
		const int v = (i * 7919 + 13) % 101;
		if (i % 3 == 2) {
			const bool r = s.erase(v);
			rows.push_back(enc_list({ enc_string("erase"), enc_int(v), enc_bool(r), enc_int(s.size()), enc_int(s.calculate_depth()) }));
		} else {
			RBSet<int>::Element *e = s.insert(v);
			rows.push_back(enc_list({ enc_string("insert"), enc_int(v), enc_int(e->get()), enc_int(s.size()), enc_int(s.calculate_depth()) }));
		}
		if (i % 50 == 49) {
			states.push_back(state(s));
		}
	}
	return enc_list({ enc_list(rows), enc_list(states), take_calls() });
}

static Val ascending_descending() {
	RBSet<int> a;
	RBSet<int> d;
	for (int i = 0; i < 64; i++) {
		a.insert(i);
		d.insert(63 - i);
	}
	return enc_list({ state(a), state(d), take_calls() });
}

// Erase every value of a 32-element set in a scrambled order: the state after each erase.
static Val erase_all() {
	RBSet<int> s;
	for (int i = 0; i < 32; i++) {
		s.insert(i);
	}
	std::vector<Val> states;
	for (int i = 0; i < 32; i++) {
		const int v = (i * 13 + 5) % 32;
		const bool r = s.erase(v);
		const bool again = s.erase(v);
		states.push_back(enc_list({ enc_int(v), enc_bool(r), enc_bool(again), state(s) }));
	}
	const bool root_freed = s._data._root == nullptr;
	const bool front_null = s.front() == nullptr;
	return enc_list({ enc_list(states), enc_bool(root_freed), enc_bool(front_null), take_calls() });
}

static Val find_lower_bound() {
	RBSet<int> empty;
	std::vector<Val> rows;
	rows.push_back(enc_list({ enc_bool(empty.find(1) == nullptr), enc_bool(empty.lower_bound(1) == nullptr), enc_bool(empty.has(1)), enc_bool(empty.erase(1)) }));
	RBSet<int> s;
	for (int i = 10; i <= 100; i += 10) {
		s.insert(i);
	}
	for (int x = 0; x <= 110; x += 5) {
		const RBSet<int>::Element *f = s.find(x);
		RBSet<int>::Element *lb = s.lower_bound(x);
		rows.push_back(enc_list({ enc_int(x), f ? enc_int(f->get()) : enc_string("null"), lb ? enc_int(lb->get()) : enc_string("null"), enc_bool(s.has(x)) }));
	}
	return enc_list({ enc_list(rows), take_calls() });
}

// Iterators, erase(Element *) (including null), insert of an existing value.
static Val iterators() {
	RBSet<int> s = { 5, 1, 4, 2, 3 };
	std::vector<Val> rows;
	RBSet<int>::Iterator it = s.begin();
	rows.push_back(enc_int(*it));
	++it;
	rows.push_back(enc_int(*it));
	++it;
	++it;
	rows.push_back(enc_int(*it));
	--it;
	rows.push_back(enc_int(*it));
	rows.push_back(enc_bool(it == s.begin()));
	rows.push_back(enc_bool(it != s.end()));
	rows.push_back(enc_bool(bool(it)));
	rows.push_back(enc_bool(bool(s.end())));
	*it = 3; // same value: the set stays ordered
	const RBSet<int> &cs = s;
	RBSet<int>::ConstIterator cit = cs.begin();
	++cit;
	rows.push_back(enc_int(*cit));
	--cit;
	rows.push_back(enc_int(*cit));
	rows.push_back(enc_bool(cit == cs.begin()));
	rows.push_back(enc_bool(cit != cs.end()));
	rows.push_back(enc_bool(bool(RBSet<int>::ConstIterator())));
	RBSet<int>::Element *e = s.find(3);
	s.erase(e);
	s.erase((RBSet<int>::Element *)nullptr);
	RBSet<int>::Element *existing = s.insert(4);
	rows.push_back(enc_int(existing->get()));
	rows.push_back(enc_bool(existing == s.find(4)));
	rows.push_back(enc_bool(existing->next() == s.find(5)));
	rows.push_back(enc_bool(existing->prev() == s.find(2)));
	return enc_list({ enc_list(rows), state(s), take_calls() });
}

static Val custom_comparator() {
	RBSet<int, Greater> s;
	for (int i = 0; i < 20; i++) {
		s.insert((i * 7) % 20);
	}
	std::vector<Val> order;
	for (const int &v : s) {
		order.push_back(enc_int(v));
	}
	return enc_list({ enc_list(order), shape(s), enc_int(s.calculate_depth()), take_calls() });
}

static Val copy_move() {
	RBSet<int> a = { 3, 1, 2, 3 };
	RBSet<int> b(a);
	RBSet<int> c = { 9 };
	c = a;
	a.insert(10);
	RBSet<int> m(std::move(b));
	RBSet<int> t = { 7, 8 };
	t = std::move(c); // swaps: c gets t's old elements
	RBSet<int> self = { 4 };
	self = self;
	return enc_list({ state(a), state(b), state(c), state(m), state(t), state(self), take_calls() });
}

static Val allocator() {
	std::vector<Val> rows;
	{
		RBSet<int, Comparator<int>, CountingAllocator> s;
		rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
		s.insert(1);
		rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
		s.insert(2);
		s.insert(3);
		s.insert(2);
		rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
		s.erase(2);
		rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
		s.erase(1);
		s.erase(3);
		rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
		s.insert(4);
		s.insert(5);
		s.clear();
		rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
		s.insert(6);
	}
	rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
	return enc_list({ enc_list(rows), take_calls() });
}

static Val set_color_nil() {
	RBSet<int> s;
	s._set_color(s._data._nil, 0); // RED
	const int after_red = _GlobalNilClass::_nil.color;
	s._set_color(s._data._nil, 1); // BLACK
	const int after_black = _GlobalNilClass::_nil.color;
	return enc_list({ enc_int(after_red), enc_int(after_black), take_calls() });
}

int main() {
	write(U, "sequence", sequence());
	write(U, "ascending_descending", ascending_descending());
	write(U, "erase_all", erase_all());
	write(U, "find_lower_bound", find_lower_bound());
	write(U, "iterators", iterators());
	write(U, "custom_comparator", custom_comparator());
	write(U, "copy_move", copy_move());
	write(U, "allocator", allocator());
	write(U, "set_color_nil", set_color_nil());
	return 0;
}
