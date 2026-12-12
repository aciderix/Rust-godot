// Standalone C++ oracle for core/templates/local_vector: capacity policy (normal and tight),
// error messages, the CRASH_BAD_UNSIGNED_INDEX of operator[] (forked children), element
// lifecycle (a tracked element type, fixed script and random sequences), random sequences on
// int vectors, a uint64_t index, iterators and to_byte_array.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/local_vector
//
// memory.cpp is compiled into the program (LocalVector allocates with Memory::realloc_static).
// reserve() is never called with a size below the current size: its WARN_VERBOSE waits for
// print_string / OS in the port; is_print_verbose_enabled() is defined here as abort().
// Private members are read with -fno-access-control. resize() of an int leaves the new
// elements uninitialized in C++ (ADR-0025): the sequences write them before any read.
// find() of a uint64_t index compares int64_t with uint64_t (-Wsign-compare): no engine code
// instantiates it, the case misc does (-Wno-sign-compare; the comparison is well defined).
// Mirrored by rust/crates/gd-core/tests/core__templates__local_vector.rs.
// oracle: defines -fno-access-control -ffunction-sections -Wl,--gc-sections -Wno-sign-compare

#include "port_oracle_stream.h"

#include "core/os/memory.cpp"
#include "core/templates/local_vector.h"

#include <sys/wait.h>
#include <unistd.h>

#include <cstdint>
#include <string>
#include <utility>
#include <vector>

using namespace PortOracleStream;

static const char *U = "core/templates/local_vector";

// --- engine errors ----------------------------------------------------------------------

// [function, error, message, editor_notify, type] of every engine error.
static std::vector<Val> calls;
static int child_fd = -1;
static void child_send(const Val &p_v) {
	(void)!::write(child_fd, p_v.json.data(), p_v.json.size());
	close(child_fd);
	child_fd = -1;
}

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	error_count++;
	calls.push_back(enc_list({ enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	error_count++;
	calls.push_back(enc_list({ enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}
// The text of core/error/error_macros.cpp.
void _err_print_index_error(const char *p_function, const char *p_file, int p_line, int64_t p_index, int64_t p_size, const char *p_index_str, const char *p_size_str, const char *p_message, bool p_editor_notify, bool p_fatal) {
	std::string err = std::string(p_fatal ? "FATAL: " : "") + "Index " + p_index_str + " = " + std::to_string(p_index) + " is out of bounds (" + p_size_str + " = " + std::to_string(p_size) + ").";
	_err_print_error(p_function, p_file, p_line, err.c_str(), p_message, p_editor_notify, ERR_HANDLER_ERROR);
}
// A CRASH_* flushes just before its trap: a child sends its records then.
void _err_flush_stdout() {
	if (child_fd >= 0) {
		child_send(enc_list(calls));
	}
}
// WARN_VERBOSE of reserve(): never reached by the cases (they never shrink with reserve).
bool is_print_verbose_enabled() {
	abort();
}

static Val take_calls() {
	Val v = enc_list(calls);
	calls.clear();
	error_count = 0;
	return v;
}

// Runs p_f in a child; returns [what the child sent, terminating signal or -1].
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

// --- a tracked element type ---------------------------------------------------------------

// Logs its lifecycle with an identity: construction from a value, default construction (T()),
// copy construction, copy assignment and destruction. A move steals the identity and leaves
// the source without one (id 0); a move assignment first releases the target's identity
// ("dtor"), as a Rust assignment drops the old value. The destruction of an object without
// identity is not logged: Rust moves bytes, and a moved-from value is never dropped.
static std::vector<std::string> life;
static int next_id = 1;

struct Tracked {
	int id = 0;
	int value = 0;

	Tracked() :
			id(next_id++) { life.push_back("ctor_" + std::to_string(id)); }
	explicit Tracked(int p_value) :
			id(next_id++), value(p_value) { life.push_back("make_" + std::to_string(id) + "_" + std::to_string(p_value)); }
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
		if (id) {
			life.push_back("dtor_" + std::to_string(id));
		}
		id = p_other.id;
		value = p_other.value;
		p_other.id = 0;
		return *this;
	}
	~Tracked() {
		if (id) {
			life.push_back("dtor_" + std::to_string(id));
		}
	}
	bool operator==(const Tracked &p_other) const { return value == p_other.value; }
	bool operator<(const Tracked &p_other) const { return value < p_other.value; }
};

static_assert(!std::is_trivially_copyable_v<Tracked>);
static_assert(!std::is_trivially_constructible_v<Tracked>);
static_assert(!is_zero_constructible_v<Tracked>);

static int value_of(int p_v) { return p_v; }
static int value_of(const Tracked &p_v) { return p_v.value; }
template <typename T>
static T make(int p_v);
template <>
int make<int>(int p_v) { return p_v; }
template <>
Tracked make<Tracked>(int p_v) { return Tracked(p_v); }

// FNV-1a 64 of the values (int32 little-endian bytes).
template <typename T, typename UU, bool tight>
static uint64_t contents_hash(const LocalVector<T, UU, false, tight> &p_v) {
	uint64_t h = 0xcbf29ce484222325ull;
	for (UU i = 0; i < p_v.size(); i++) {
		uint32_t v = (uint32_t)value_of(p_v.ptr()[i]);
		for (int k = 0; k < 4; k++) {
			h = (h ^ ((v >> (8 * k)) & 0xff)) * 0x100000001b3ull;
		}
	}
	return h;
}

static Val take_life() {
	std::vector<Val> l;
	for (const std::string &e : life) {
		l.push_back(enc_string(e));
	}
	life.clear();
	return enc_list(l);
}

// --- capacity policy ----------------------------------------------------------------------

template <bool tight>
static void capacity_run(Out &o) {
	LocalVector<int, uint32_t, false, tight> v;
	o.u(v.get_capacity());
	for (int i = 0; i < 100; i++) {
		v.push_back(i);
		o.u(v.size());
		o.u(v.get_capacity());
	}
	v.resize(3);
	o.u(v.size());
	o.u(v.get_capacity());
	v.resize(250);
	for (uint32_t i = 3; i < 250; i++) {
		v[i] = (int)i;
	}
	o.u(v.size());
	o.u(v.get_capacity());
	o.u(contents_hash(v));
	v.reset();
	o.u(v.size());
	o.u(v.get_capacity());
	o.b(v.ptr() == nullptr);
	v.resize_initialized(7);
	o.u(v.get_capacity());
	o.u(contents_hash(v));
	v.clear();
	o.u(v.size());
	o.u(v.get_capacity());
	LocalVector<int, uint32_t, false, tight> w{ 1, 2, 3, 4, 5 };
	o.u(w.get_capacity());
	w.push_back(6);
	o.u(w.get_capacity());
	LocalVector<int, uint32_t, false, tight> e{};
	o.u(e.get_capacity());
	o.b(e.ptr() == nullptr);
}

static void case_capacity() {
	Out o(U);
	capacity_run<false>(o);
	capacity_run<true>(o);
	o.emit("capacity");
}

// --- errors and crashes ------------------------------------------------------------------

static Val error_messages() {
	calls.clear();
	error_count = 0;
	std::vector<Val> r;
	LocalVector<int> v{ 10, 20, 30 };
	v.remove_at(3);
	v.remove_at(UINT32_MAX);
	v.remove_at_unordered(5);
	v.insert(5, 7);
	v.insert((uint32_t)-1, 7);
	r.push_back(enc_uint(v.size()));
	r.push_back(enc_bool(v.erase(99)));
	r.push_back(enc_bool(v.erase_unordered(99)));
	r.push_back(enc_uint(v.erase_multiple_unordered(99)));
	TightLocalVector<uint8_t, uint64_t> w;
	w.push_back(1);
	w.remove_at(1);
	w.insert(3, 2);
	r.push_back(enc_uint(w.size()));
	r.push_back(take_calls());
	return enc_list(r);
}

static void f_index_const() {
	LocalVector<int> v{ 1, 2, 3 };
	const LocalVector<int> &c = v;
	volatile int x = c[3];
	(void)x;
}
static void f_index_mut() {
	LocalVector<int> v{ 1, 2, 3 };
	v[UINT32_MAX] = 4;
}
static void f_index_empty() {
	LocalVector<int> v;
	volatile int x = v[0];
	(void)x;
}

// --- fixed script with the tracked type ---------------------------------------------------

static Val tracked_script() {
	life.clear();
	next_id = 1;
	calls.clear();
	std::vector<Val> steps;
	auto step = [&](const char *p_what) {
		steps.push_back(enc_list({ enc_string(p_what), take_life(), take_calls() }));
	};
	{
		LocalVector<Tracked> a;
		a.push_back(Tracked(1));
		a.push_back(Tracked(2));
		a.push_back(Tracked(3));
		step("push_back x3 (rvalues, growth)");
		Tracked t(4);
		step("make t");
		a.push_back(t);
		step("push_back lvalue (copy)");
		a.insert(1, Tracked(9));
		step("insert in the middle");
		a.insert(a.size(), Tracked(10));
		step("insert at the end");
		a.insert(42, Tracked(11));
		step("insert out of bounds");
		a.remove_at(0);
		step("remove_at first");
		a.remove_at_unordered(1);
		step("remove_at_unordered");
		a.remove_at(a.size() - 1);
		step("remove_at last");
		a.remove_at(17);
		step("remove_at out of bounds");
		steps.push_back(enc_list({ enc_string("values"), enc_uint(contents_hash(a)), enc_uint(a.size()) }));
		a.push_back(Tracked(2));
		a.push_back(Tracked(2));
		a.push_back(Tracked(5));
		step("push_back 2, 2, 5");
		steps.push_back(enc_list({ enc_string("erase 2"), enc_bool(a.erase(Tracked(2))), take_life() }));
		steps.push_back(enc_list({ enc_string("erase_unordered 5"), enc_bool(a.erase_unordered(Tracked(5))), take_life() }));
		steps.push_back(enc_list({ enc_string("erase_multiple_unordered 2"), enc_uint(a.erase_multiple_unordered(Tracked(2))), take_life() }));
		a.resize(1);
		step("resize shrink");
		a.resize(4);
		step("resize grow (constructs)");
		a.resize_initialized(5);
		step("resize_initialized");
		a[0] = Tracked(8);
		a[1] = Tracked(6);
		a[2] = Tracked(7);
		step("move assignments through operator[]");
		a.reverse();
		step("reverse");
		a.sort();
		step("sort");
		a.ordered_insert(Tracked(5));
		step("ordered_insert");
		steps.push_back(enc_list({ enc_string("values"), enc_uint(contents_hash(a)), enc_uint(a.size()) }));
		LocalVector<Tracked> b(a);
		step("copy constructor");
		LocalVector<Tracked> c(std::move(b));
		step("move constructor");
		b = a.span();
		step("operator=(Span)");
		b = c;
		step("operator=(const LocalVector &)");
		c = std::move(a);
		step("operator=(LocalVector &&)");
		{
			Vector<Tracked> vec;
			vec.push_back(Tracked(30));
			vec.push_back(Tracked(31));
			step("Vector built");
			b = std::move(vec);
			step("operator=(Vector &&)");
		}
		step("Vector destroyed");
		LocalVector<Tracked> d{ Tracked(40), Tracked(41) };
		step("initializer_list constructor");
		LocalVector<Tracked> e(d.span());
		step("Span constructor");
		e.clear();
		step("clear");
		d.reset();
		step("reset");
		steps.push_back(enc_list({ enc_string("sizes"), enc_uint(b.size()), enc_uint(c.size()), enc_uint(d.size()), enc_uint(e.size()), enc_uint(d.get_capacity()) }));
	}
	step("end of scope");
	return enc_list(steps);
}

// --- random sequences ---------------------------------------------------------------------

template <typename T>
static void put_state(Out &o, LocalVector<T> (&p_h)[4]) {
	for (int k = 0; k < 4; k++) {
		o.u(p_h[k].size());
		o.u(p_h[k].get_capacity());
		o.u(contents_hash(p_h[k]));
	}
}

// One random operation on the handles (op in [0, 20)).
template <typename T>
static void random_op(Out &o, LocalVector<T> (&h)[4], Rng &r) {
	const uint64_t op = r.next() % 20;
	const uint64_t a = r.next();
	const uint64_t b = r.next();
	const int i = (int)(a % 4);
	const int j = (int)((a >> 8) % 4);
	const int v = (int)((b >> 16) % 23);
	// A position in [-1, size + 1] (as uint32_t: invalid at both ends).
	const uint32_t pos = (uint32_t)((int64_t)((b >> 32) % (uint64_t)(h[i].size() + 3)) - 1);
	o.i((int64_t)op);
	int64_t ret = -1;
	switch (op) {
		case 0:
			h[i].push_back(make<T>(v));
			break;
		case 1: {
			T t = make<T>(v);
			h[i].push_back(t);
		} break;
		case 2:
			h[i].insert(pos, make<T>(v));
			break;
		case 3:
			h[i].remove_at(pos);
			break;
		case 4:
			h[i].remove_at_unordered(pos);
			break;
		case 5:
			ret = h[i].erase(make<T>(v));
			break;
		case 6:
			ret = h[i].erase_unordered(make<T>(v));
			break;
		case 7:
			ret = h[i].erase_multiple_unordered(make<T>(v));
			break;
		case 8: {
			const uint32_t prev = h[i].size();
			const uint32_t n = (uint32_t)(b % 40);
			h[i].resize(n);
			if constexpr (std::is_same_v<T, int>) {
				for (uint32_t k = prev; k < n; k++) {
					h[i][k] = (int)(k * 7 + v);
				}
			}
		} break;
		case 9:
			h[i].resize_initialized((uint32_t)(b % 40));
			break;
		case 10:
			h[i].clear();
			break;
		case 11:
			h[i].reset();
			break;
		case 12:
			h[i].reverse();
			break;
		case 13:
			h[i].sort();
			break;
		case 14:
			h[i].ordered_insert(make<T>(v));
			break;
		case 15: {
			const int64_t from = (int64_t)((b >> 40) % (uint64_t)(2 * h[i].size() + 5)) - (int64_t)h[i].size() - 2;
			ret = h[i].find(make<T>(v), from);
			o.b(h[i].has(make<T>(v)));
		} break;
		case 16:
			if (i == j) {
				o.tok("skip");
			} else {
				h[i] = h[j].span();
			}
			break;
		case 17:
			if (i == j) {
				o.tok("skip");
			} else {
				h[i] = std::move(h[j]);
			}
			break;
		case 18: {
			LocalVector<T> t(h[j]);
			h[i] = std::move(t);
		} break;
		case 19:
			h[i] = LocalVector<T>({ make<T>(v), make<T>(v + 1), make<T>(v + 2) });
			break;
	}
	o.i(ret);
	o.i((int64_t)calls.size());
	calls.clear();
	put_state(o, h);
}

template <typename T>
static void random_case(const char *p_name, int p_steps, uint64_t p_seed) {
	Out o(U);
	{
		LocalVector<T> h[4];
		Rng r(p_seed);
		for (int s = 0; s < p_steps; s++) {
			random_op(o, h, r);
		}
	}
	if constexpr (std::is_same_v<T, Tracked>) {
		for (const std::string &e : life) {
			o.tok(e);
		}
		life.clear();
	}
	o.emit(p_name);
	calls.clear();
}

// --- uint64_t index, iterators, to_byte_array ---------------------------------------------

static void case_misc() {
	Out o(U);
	TightLocalVector<uint8_t, uint64_t> w;
	for (int k = 0; k < 20; k++) {
		w.push_back((uint8_t)(k * 13));
		o.u(w.get_capacity());
	}
	w.insert(3, 200);
	w.remove_at(0);
	w.remove_at_unordered(2);
	o.u(w.size());
	o.i(w.find(200));
	o.i(w.find(26, -5));
	o.i(w.find(13, -100));
	o.u(w.erase_multiple_unordered(26));
	for (uint64_t k = 0; k < w.size(); k++) {
		o.u(w[k]);
	}
	Vector<uint8_t> wb = w.to_byte_array();
	o.i(wb.size());
	for (int k = 0; k < wb.size(); k++) {
		o.u(wb[k]);
	}
	LocalVector<int> v{ 5, -3, 8, 1 };
	Vector<uint8_t> vb = v.to_byte_array();
	o.i(vb.size());
	for (int k = 0; k < vb.size(); k++) {
		o.u(vb[k]);
	}
	LocalVector<int> empty;
	o.i(empty.to_byte_array().size());
	int64_t sum = 0;
	for (int &x : v) {
		x *= 2;
	}
	for (const int &x : static_cast<const LocalVector<int> &>(v)) {
		sum += x;
	}
	o.i(sum);
	o.i(v.end().operator->() - v.begin().operator->());
	const LocalVector<int> &cv = v;
	o.i(cv.end().operator->() - cv.begin().operator->());
	LocalVector<int>::Iterator it = v.begin();
	++it;
	o.i(*it);
	--it;
	o.i(*it);
	o.b(it == v.begin());
	o.b(it != v.end());
	LocalVector<int>::ConstIterator cit = cv.end();
	--cit;
	o.i(*cit);
	o.b(LocalVector<int>::Iterator() == LocalVector<int>::Iterator(nullptr));
	LocalVector<int>::ConstIterator cit2(cit);
	o.b(cit2 == cit);
	o.b(empty.begin() == empty.end());
	o.u(v.span().size());
	o.i(v.span()[2]);
	LocalVector<int> s{ 4, 2, 9, 1, 7 };
	s.sort_custom<Comparator<int>>();
	for (uint32_t k = 0; k < s.size(); k++) {
		o.i(s[k]);
	}
	s.ordered_insert(5);
	s.ordered_insert(0);
	s.ordered_insert(10);
	for (uint32_t k = 0; k < s.size(); k++) {
		o.i(s[k]);
	}
	o.b(is_zero_constructible_v<LocalVector<int>>);
	o.u(sizeof(LocalVector<int>));
	o.u(sizeof(TightLocalVector<uint8_t, uint64_t>));
	o.emit("misc");
}

int main() {
	case_capacity();
	write(U, "error_messages", error_messages());
	write(U, "crash_index_const", in_child(f_index_const));
	write(U, "crash_index_mut", in_child(f_index_mut));
	write(U, "crash_index_empty", in_child(f_index_empty));
	write(U, "tracked_script", tracked_script());
	random_case<int>("random_int", 3000, 2027);
	next_id = 1;
	life.clear();
	random_case<Tracked>("random_tracked", 800, 1613);
	case_misc();
	return 0;
}
