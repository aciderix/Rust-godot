// Standalone C++ oracle for core/templates/list (the 28 doctest TEST_CASEs of
// tests/core/templates/test_list.cpp are ported as cpp_doctest_* tests).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/list
//
// What the doctests do not cover: error reports (an element of another list, null
// elements), the crashes of insert_after/insert_before/get (forked children), the life of
// the `_Data` block (counting allocator: freed by List::erase with the last element, kept by
// Element::erase and transfer_to_back, leaked by a move assignment, kept by ~List when its
// size is wrong), transfer_to_back, move_before to the back, sort_custom (stable), find with
// another type, iterators, copies and moves. memory.cpp is compiled in unchanged.
// oracle: defines -ffunction-sections -Wl,--gc-sections

#include "port_oracle_sa.h"

#include "core/os/memory.cpp"
#include "core/templates/list.h"

#include <sys/wait.h>
#include <unistd.h>

#include <string>

using namespace PortOracleSA;

static const char *U = "core/templates/list";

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
void _err_print_index_error(const char *p_function, const char *, int, int64_t p_index, int64_t p_size, const char *p_index_str, const char *p_size_str, const char *p_message, bool p_editor_notify, bool p_fatal) {
	calls.push_back(enc_list({ enc_string("index_error"), enc_string(p_function), enc_int(p_index), enc_int(p_size), enc_string(p_index_str), enc_string(p_size_str), enc_string(p_message), enc_bool(p_editor_notify), enc_bool(p_fatal) }));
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
typedef List<int, CountingAllocator> CL;

static Val counts() {
	return enc_list({ enc_int(allocs), enc_int(frees) });
}

// [values forward, values backward, size, is_empty, has a _Data].
template <typename L>
static Val state(const L &p_l) {
	std::vector<Val> f;
	for (const int &v : p_l) {
		f.push_back(enc_int(v));
	}
	std::vector<Val> b;
	for (auto *e = p_l.back(); e; e = e->prev()) {
		b.push_back(enc_int(e->get()));
	}
	return enc_list({ enc_list(f), enc_list(b), enc_int(p_l.size()), enc_bool(p_l.is_empty()), enc_bool(p_l.id() != nullptr) });
}

static Val errors() {
	std::vector<Val> rows;
	List<int> a = { 1, 2 };
	List<int> b = { 3 };
	List<int>::Element *b0 = b.front();
	rows.push_back(enc_bool(a.erase(b0))); // another list's element
	a.swap(nullptr, a.front());
	a.swap(b0, a.front());
	a.swap(a.front(), b0);
	a.move_to_back(b0);
	a.move_to_front(b0);
	rows.push_back(enc_bool(a.erase((List<int>::Element *)nullptr)));
	rows.push_back(enc_bool(a.erase(9)));
	List<int> empty;
	rows.push_back(enc_bool(empty.erase(b0)));
	empty.pop_back();
	empty.pop_front();
	return enc_list({ enc_list(rows), state(a), state(b), state(empty), take_calls() });
}

static void f_insert_after_foreign() {
	List<int> a = { 1 };
	List<int> b = { 2 };
	a.insert_after(b.front(), 5);
}
static void f_insert_before_foreign() {
	List<int> a = { 1 };
	List<int> b = { 2 };
	a.insert_before(b.front(), 5);
}
static void f_insert_after_no_data() {
	List<int> a;
	List<int> b = { 2 };
	a.insert_after(b.front(), 5);
}
static void f_get_out_of_range() {
	List<int> a = { 1, 2 };
	(void)a.get(2);
}
static void f_get_const_negative() {
	const List<int> a = { 1, 2 };
	(void)a.get(-1);
}

static Val data_life() {
	std::vector<Val> rows;
	{
		CL l;
		rows.push_back(enc_list({ counts(), state(l) }));
		l.push_back(1);
		rows.push_back(enc_list({ counts(), state(l) })); // _Data + element
		l.push_front(0);
		l.erase(0);
		l.erase(1);
		rows.push_back(enc_list({ counts(), state(l) })); // the last List::erase frees _Data
		CL::Element *e = l.push_back(2);
		e->erase();
		rows.push_back(enc_list({ counts(), state(l) })); // Element::erase keeps _Data
		l.push_back(3);
		rows.push_back(enc_list({ counts(), state(l) })); // the same _Data is reused
		l.clear();
		rows.push_back(enc_list({ counts(), state(l) }));
		CL::Element *f = l.push_back(4);
		f->erase();
	}
	rows.push_back(enc_list({ counts(), enc_list({}) })); // ~List frees the empty _Data
	{
		CL s = { 1, 2 };
		CL t;
		CL::Element *e = t.push_back(9);
		e->erase(); // t keeps an empty _Data
		t = std::move(s); // clear() keeps it: overwritten, leaked
		rows.push_back(enc_list({ counts(), state(t) }));
		rows.push_back(enc_list({ counts(), state(s) }));
	}
	rows.push_back(enc_list({ counts(), enc_list({}) }));
	{
		CL one = { 7 };
		one.move_before(one.front(), nullptr); // the only element: first becomes null
		rows.push_back(enc_list({ counts(), enc_bool(one.front() == nullptr), enc_bool(one.back() != nullptr), enc_int(one.size()) }));
	} // ~List: clear() sees no front, size 1: error, _Data and element kept
	rows.push_back(enc_list({ counts(), enc_list({}) }));
	return enc_list({ enc_list(rows), take_calls() });
}

static Val transfer() {
	List<int> a = { 1, 2, 3 };
	List<int> b;
	List<int>::Element *e2 = a.find(2);
	e2->transfer_to_back(&b);
	List<int>::Element *e1 = a.front();
	e1->transfer_to_back(&b);
	List<int>::Element *e3 = a.front();
	e3->transfer_to_back(&b); // a keeps an empty _Data
	List<int>::Element *f = b.front();
	f->transfer_to_back(&b); // to the back of its own list
	return enc_list({ state(a), state(b), enc_bool(b.front()->next()->next()->get() == 2), take_calls() });
}

struct ByTens {
	bool operator()(int p_a, int p_b) const { return p_a / 10 < p_b / 10; }
};
struct Greater {
	bool operator()(int p_a, int p_b) const { return p_a > p_b; }
};

static Val sorting() {
	List<int> l = { 31, 12, 35, 18, 11, 33, 20, 15 };
	l.sort_custom<ByTens>(); // stable
	List<int> g = { 3, 1, 2 };
	g.sort_custom<Greater>();
	List<int> m = { 5, 3, 9, 1, 7, 3 };
	m.sort();
	List<int> r = { 1, 2, 3, 4, 5 };
	r.reverse();
	List<int> r2 = { 1, 2, 3, 4 };
	r2.reverse();
	return enc_list({ state(l), state(g), state(m), state(r), state(r2), take_calls() });
}

// find() with another type than T (`T_v`): std::string elements, `const char *` keys (the
// engine's String is not linked into a standalone oracle).
static Val finding() {
	List<std::string> s;
	s.push_back("a");
	s.push_back("bc");
	s.push_back("bc");
	std::vector<Val> rows;
	const List<std::string> &cs = s;
	rows.push_back(enc_bool(cs.find("bc") == s.front()->next()));
	rows.push_back(enc_bool(cs.find("zz") == nullptr));
	rows.push_back(enc_bool(s.find(std::string("a")) == s.front()));
	rows.push_back(enc_bool(s.erase("bc")));
	rows.push_back(enc_int(s.size()));
	rows.push_back(enc_bool(s.back()->get() == "bc"));
	return enc_list({ enc_list(rows), take_calls() });
}

static Val iterators() {
	List<int> l = { 1, 2, 3 };
	std::vector<Val> rows;
	List<int>::Iterator it = l.begin();
	rows.push_back(enc_int(*it));
	++it;
	rows.push_back(enc_int(*it));
	*it = 20;
	++it;
	--it;
	rows.push_back(enc_int(*it));
	rows.push_back(enc_bool(it != l.end()));
	List<int>::ConstIterator cit = it;
	rows.push_back(enc_int(*cit));
	++cit;
	++cit;
	rows.push_back(enc_bool(cit == ((const List<int> &)l).end()));
	List<int>::Iterator def;
	rows.push_back(enc_bool(def == l.end()));
	List<int>::Element *e = l.front();
	rows.push_back(enc_int(**e));
	rows.push_back(enc_int(*e->next()->operator->()));
	return enc_list({ enc_list(rows), state(l), take_calls() });
}

static Val copies() {
	List<int> a = { 1, 2, 3 };
	List<int> b(a);
	List<int> c = { 9, 8 };
	c = a;
	a.push_back(4);
	List<int> m(std::move(b));
	List<int> t = { 7 };
	t = std::move(c);
	const bool id_null = List<int>().id() == nullptr;
	return enc_list({ state(a), state(b), state(c), state(m), state(t), enc_bool(id_null), take_calls() });
}

int main() {
	write(U, "errors", errors());
	write(U, "insert_after_foreign", in_child(f_insert_after_foreign));
	write(U, "insert_before_foreign", in_child(f_insert_before_foreign));
	write(U, "insert_after_no_data", in_child(f_insert_after_no_data));
	write(U, "get_out_of_range", in_child(f_get_out_of_range));
	write(U, "get_const_negative", in_child(f_get_const_negative));
	write(U, "data_life", data_life());
	write(U, "transfer", transfer());
	write(U, "sorting", sorting());
	write(U, "finding", finding());
	write(U, "iterators", iterators());
	write(U, "copies", copies());
	return 0;
}
