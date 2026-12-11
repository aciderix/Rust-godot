// Standalone C++ oracle for core/templates/rb_map.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/rb_map
//
// rb_map.h is used unchanged; `-fno-access-control` lets the oracle read the private tree
// (shape in pre-order: [key, color] per element, "nil" for the sentinel) and call
// `_set_color` on the sentinel. memory.cpp is compiled in unchanged; error reports are
// recorded, and the CRASH_CONDs of `operator[] const` run in forked children.
// oracle: defines -fno-access-control -ffunction-sections -Wl,--gc-sections

#include "port_oracle_sa.h"

#include "core/os/memory.cpp"
#include "core/templates/rb_map.h"

#include <sys/wait.h>
#include <unistd.h>

using namespace PortOracleSA;

static const char *U = "core/templates/rb_map";

static int child_fd = -1;
static void child_send(const Val &p_v) {
	(void)!::write(child_fd, p_v.json.data(), p_v.json.size());
	close(child_fd);
	child_fd = -1;
}

static std::vector<Val> calls;

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	calls.push_back(enc_list({ enc_string("error"), enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_flush_stdout() {
	calls.push_back(enc_string("flush"));
	if (child_fd >= 0) {
		child_send(enc_list(calls));
	}
}

static Val take_calls() {
	Val v = enc_list(calls);
	calls.clear();
	return v;
}

// [records, terminating signal or -1]; a child that returns records ["returned"].
static Val in_child(void (*p_f)()) {
	int fds[2];
	if (pipe(fds) != 0) {
		abort();
	}
	fflush(stdout);
	pid_t pid = fork();
	if (pid == 0) {
		close(fds[0]);
		calls.clear();
		child_fd = fds[1];
		p_f();
		child_send(enc_list({ enc_string("returned") }));
		_exit(0);
	}
	close(fds[1]);
	std::string got;
	char buf[4096];
	ssize_t r;
	while ((r = read(fds[0], buf, sizeof(buf))) > 0) {
		got.append(buf, r);
	}
	close(fds[0]);
	int st = 0;
	waitpid(pid, &st, 0);
	return enc_list({ Val{ got.empty() ? "{\"t\":\"Array\",\"v\":[]}" : got }, enc_int(WIFSIGNALED(st) ? WTERMSIG(st) : -1) });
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

typedef RBMap<int, int> M;

template <typename S, typename E>
static void shape_rec(const S &p_s, E *p_e, std::vector<Val> &r_out) {
	if (p_e == p_s._data._nil) {
		r_out.push_back(enc_string("nil"));
		return;
	}
	r_out.push_back(enc_list({ enc_int(p_e->_data.key), enc_int(p_e->color) }));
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

// [size, is_empty, depth, [[key, value]...] in order, keys backward, shape].
template <typename S>
static Val state(const S &p_s) {
	std::vector<Val> kvs;
	for (const KeyValue<int, int> &kv : p_s) {
		kvs.push_back(enc_list({ enc_int(kv.key), enc_int(kv.value) }));
	}
	std::vector<Val> back;
	for (auto *e = p_s.back(); e; e = e->prev()) {
		back.push_back(enc_int(e->key()));
	}
	return enc_list({ enc_int(p_s.size()), enc_bool(p_s.is_empty()), enc_int(p_s.calculate_depth()), enc_list(kvs), enc_list(back), shape(p_s) });
}

static Val sequence() {
	M m;
	std::vector<Val> rows;
	std::vector<Val> states;
	for (int i = 0; i < 300; i++) {
		const int k = (i * 7919 + 13) % 101;
		if (i % 3 == 2) {
			const bool r = m.erase(k);
			rows.push_back(enc_list({ enc_string("erase"), enc_int(k), enc_bool(r), enc_int(m.size()), enc_int(m.calculate_depth()) }));
		} else {
			M::Element *e = m.insert(k, i);
			rows.push_back(enc_list({ enc_string("insert"), enc_int(k), enc_int(e->value()), enc_int(m.size()), enc_int(m.calculate_depth()) }));
		}
		if (i % 50 == 49) {
			states.push_back(state(m));
		}
	}
	return enc_list({ enc_list(rows), enc_list(states), take_calls() });
}

static Val ascending_descending() {
	M a;
	M d;
	for (int i = 0; i < 64; i++) {
		a.insert(i, i * 10);
		d.insert(63 - i, i);
	}
	return enc_list({ state(a), state(d), take_calls() });
}

static Val erase_all() {
	M m;
	for (int i = 0; i < 32; i++) {
		m.insert(i, -i);
	}
	std::vector<Val> states;
	for (int i = 0; i < 32; i++) {
		const int k = (i * 13 + 5) % 32;
		const bool r = m.erase(k);
		const bool again = m.erase(k);
		states.push_back(enc_list({ enc_int(k), enc_bool(r), enc_bool(again), state(m) }));
	}
	return enc_list({ enc_list(states), enc_bool(m._data._root == nullptr), take_calls() });
}

static Val key_or_null(const M::Element *p_e) {
	return p_e ? enc_int(p_e->key()) : enc_string("null");
}

// Rows [x, find, find_closest, lower_bound (const), lower_bound, has] on {10, 20, ..., 100}.
static Val lookups() {
	M empty;
	const M &cempty = empty;
	std::vector<Val> rows;
	rows.push_back(enc_list({ key_or_null(cempty.find(1)), key_or_null(cempty.find_closest(1)), key_or_null(cempty.lower_bound(1)), key_or_null(empty.lower_bound(1)), enc_bool(empty.has(1)), enc_bool(empty.erase(1)) }));
	M m;
	for (int i = 10; i <= 100; i += 10) {
		m.insert(i, i / 10);
	}
	const M &cm = m;
	for (int x = 0; x <= 110; x += 5) {
		rows.push_back(enc_list({ enc_int(x), key_or_null(cm.find(x)), key_or_null(cm.find_closest(x)), key_or_null(cm.lower_bound(x)), key_or_null(m.lower_bound(x)), enc_bool(m.has(x)) }));
	}
	return enc_list({ enc_list(rows), take_calls() });
}

static Val subscript() {
	M m;
	std::vector<Val> rows;
	rows.push_back(enc_int(m[5])); // inserts 5 -> 0
	m[5] = 50;
	m[7] += 3; // inserts 7 -> 0, then 3
	const M &cm = m;
	rows.push_back(enc_int(cm[5]));
	rows.push_back(enc_int(cm[7]));
	rows.push_back(enc_int(m.size()));
	M::Element *e = m.insert(5, 55); // existing: new value
	rows.push_back(enc_int(e->get()));
	rows.push_back(enc_bool(e == m.find(5)));
	e->get() = 56;
	e->value() += 1;
	rows.push_back(enc_int(cm[5]));
	return enc_list({ enc_list(rows), state(m), take_calls() });
}

static void f_const_subscript_empty() {
	const M m;
	(void)m[1];
}
static void f_const_subscript_missing() {
	M m;
	m.insert(1, 1);
	const M &cm = m;
	(void)cm[2];
}

static Val iterators() {
	M m = { { 5, 50 }, { 1, 10 }, { 4, 40 }, { 2, 20 }, { 3, 30 }, { 1, 11 } };
	std::vector<Val> rows;
	M::Iterator it = m.begin();
	rows.push_back(enc_int(it->key));
	rows.push_back(enc_int((*it).value));
	++it;
	++it;
	rows.push_back(enc_int(it->key));
	--it;
	rows.push_back(enc_int(it->value));
	M::Iterator it2;
	rows.push_back(enc_bool(bool(it2)));
	it2 = it;
	rows.push_back(enc_bool(it2 == it));
	rows.push_back(enc_bool(it2 != m.end()));
	it->value = 21;
	const M &cm = m;
	M::ConstIterator cit = cm.begin();
	M::ConstIterator cit2;
	cit2 = cit;
	++cit2;
	rows.push_back(enc_int(cit2->key));
	--cit2;
	rows.push_back(enc_bool(cit2 == cit));
	rows.push_back(enc_bool(bool(cm.end())));
	m.remove(it); // removes key 2
	M::Element *e = m.find(4);
	m.erase(e);
	m.erase((M::Element *)nullptr);
	rows.push_back(enc_int(m.front()->key_value().key));
	rows.push_back(enc_int(m.back()->key_value().value));
	return enc_list({ enc_list(rows), state(m), take_calls() });
}

static Val custom_comparator() {
	RBMap<int, int, Greater> m;
	for (int i = 0; i < 20; i++) {
		m.insert((i * 7) % 20, i);
	}
	std::vector<Val> order;
	for (const KeyValue<int, int> &kv : m) {
		order.push_back(enc_list({ enc_int(kv.key), enc_int(kv.value) }));
	}
	const RBMap<int, int, Greater> &cm = m;
	return enc_list({ enc_list(order), shape(m), enc_int(m.calculate_depth()), enc_int(cm.find_closest(7)->key()), enc_int(cm.lower_bound(7)->key()), take_calls() });
}

static Val copy_move() {
	M a = { { 3, 30 }, { 1, 10 }, { 2, 20 } };
	M b(a);
	M c = { { 9, 90 } };
	c = a;
	a.insert(10, 100);
	a.insert(1, 11);
	M mv(std::move(b));
	M t = { { 7, 70 }, { 8, 80 } };
	t = std::move(c);
	return enc_list({ state(a), state(b), state(c), state(mv), state(t), take_calls() });
}

static Val allocator() {
	std::vector<Val> rows;
	{
		RBMap<int, int, Comparator<int>, CountingAllocator> m;
		rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
		m.insert(1, 1);
		rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
		m.insert(2, 2);
		m.insert(1, 3);
		m[3] = 3;
		m[2] = 4;
		rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
		m.erase(2);
		rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
		m.clear();
		rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
		m[4] = 4;
	}
	rows.push_back(enc_list({ enc_int(allocs), enc_int(frees) }));
	return enc_list({ enc_list(rows), take_calls() });
}

static Val set_color_nil() {
	M m;
	m._set_color(m._data._nil, 0); // RED
	const int after_red = _GlobalNilClass::_nil.color;
	m._set_color(m._data._nil, 1); // BLACK
	return enc_list({ enc_int(after_red), enc_int(_GlobalNilClass::_nil.color), take_calls() });
}

int main() {
	write(U, "sequence", sequence());
	write(U, "ascending_descending", ascending_descending());
	write(U, "erase_all", erase_all());
	write(U, "lookups", lookups());
	write(U, "subscript", subscript());
	write(U, "const_subscript_empty", in_child(f_const_subscript_empty));
	write(U, "const_subscript_missing", in_child(f_const_subscript_missing));
	write(U, "iterators", iterators());
	write(U, "custom_comparator", custom_comparator());
	write(U, "copy_move", copy_move());
	write(U, "allocator", allocator());
	write(U, "set_color_nil", set_color_nil());
	return 0;
}
