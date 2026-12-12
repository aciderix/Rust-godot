// Standalone C++ oracle for core/templates/cowdata: layout, capacity policy, every public
// operation (random sequences on 4 handles that share buffers), element lifecycle (a tracked
// element type), error messages, and the CRASH_BAD_INDEX of get / get_m (forked children).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/cowdata
//
// memory.cpp is compiled into the program (CowData allocates with Memory::alloc_static).
// reserve() is never called: it waits for print_string / OS in the port (WARN_VERBOSE), and
// -ffunction-sections -Wl,--gc-sections drops what is not used. Private members are read with
// -fno-access-control. resize<false> leaves new elements uninitialized in C++ (ADR-0025):
// the sequences write them (set) before any content is recorded.
// Mirrored by rust/crates/gd-core/tests/core__templates__cowdata.rs.
// oracle: defines -fno-access-control -ffunction-sections -Wl,--gc-sections

#include "port_oracle_stream.h"

#include "core/os/memory.cpp"
#include "core/templates/cowdata.h"

#include <sys/wait.h>
#include <unistd.h>

#include <cstdint>
#include <string>
#include <utility>
#include <vector>

using namespace PortOracleStream;

static const char *U = "core/templates/cowdata";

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
// the source without one (id 0), whose destruction is not logged: C++ moves have no Rust
// counterpart (Rust moves bytes, and a moved-from value is never dropped).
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
	~Tracked() {
		if (id) {
			life.push_back("dtor_" + std::to_string(id));
		}
	}
};

static_assert(!std::is_trivially_copyable_v<Tracked>);
static_assert(!is_zero_constructible_v<Tracked>);

// --- element helpers -----------------------------------------------------------------------

static int value_of(int p_v) { return p_v; }
static int value_of(const Tracked &p_v) { return p_v.value; }
template <typename T>
static T make(int p_v);
template <>
int make<int>(int p_v) { return p_v; }
template <>
Tracked make<Tracked>(int p_v) { return Tracked(p_v); }

// FNV-1a 64 of the values (int32 little-endian bytes).
template <typename T>
static uint64_t contents_hash(const CowData<T> &p_c) {
	uint64_t h = 0xcbf29ce484222325ull;
	for (int64_t i = 0; i < p_c.size(); i++) {
		uint32_t v = (uint32_t)value_of(p_c.ptr()[i]);
		for (int k = 0; k < 4; k++) {
			h = (h ^ ((v >> (8 * k)) & 0xff)) * 0x100000001b3ull;
		}
	}
	return h;
}

// The reference count, read from the header: CowData::refcount() is ill-formed once
// instantiated (`!_ptr ? 0 : *_get_refcount()` mixes int and SafeNumeric<USize>), so no
// engine code calls it.
template <typename T>
static uint64_t rc(const CowData<T> &p_c) {
	return p_c._ptr ? p_c._get_refcount()->get() : 0;
}

template <typename T>
static void put_state(Out &o, CowData<T> (&p_h)[4]) {
	for (int k = 0; k < 4; k++) {
		o.i(p_h[k].size());
		o.u(p_h[k].capacity());
		o.u(rc(p_h[k]));
		o.u(contents_hash(p_h[k]));
	}
}

// One random operation on the handles (op in [0, 18)).
template <typename T>
static void random_op(Out &o, CowData<T> (&h)[4], Rng &r) {
	const uint64_t op = r.next() % 18;
	const uint64_t a = r.next();
	const uint64_t b = r.next();
	const int i = (int)(a % 4);
	const int j = (int)((a >> 8) % 4);
	const int v = (int)(uint32_t)b;
	// A position in [-1, size + 1]: invalid at both ends.
	const int64_t pos = (int64_t)((b >> 32) % (uint64_t)(h[i].size() + 3)) - 1;
	o.i((int64_t)op);
	int64_t ret = -1;
	switch (op) {
		case 0:
			ret = h[i].push_back(make<T>(v));
			break;
		case 1:
			ret = h[i].insert(pos, make<T>(v));
			break;
		case 2:
			h[i].remove_at(pos);
			break;
		case 3:
			h[i].set(pos, make<T>(v));
			break;
		case 4:
			ret = h[i].template resize<true>((int64_t)(b % 40) - 2);
			break;
		case 5: {
			// resize<false>, then the new elements are written before anything reads them. For a
			// non-trivial type the C++ would leave objects unconstructed (UB): not done.
			if constexpr (!std::is_same_v<T, int>) {
				o.tok("skip");
				break;
			}
			const int64_t prev = h[i].size();
			const int64_t n = (int64_t)(b % 40);
			ret = h[i].template resize<false>(n);
			for (int64_t k = prev; k < n; k++) {
				h[i].set(k, make<T>((int)(k * 7 + v)));
			}
		} break;
		case 6:
			h[i].clear();
			break;
		case 7:
			h[i] = h[j];
			break;
		case 8:
			h[i] = std::move(h[j]);
			break;
		case 9:
			ret = h[i].append(h[j].span());
			break;
		case 10:
			if (i == j) {
				o.tok("skip");
			} else {
				ret = h[i].append(h[j]);
			}
			break;
		case 11:
			if (h[i].size() > 0) {
				h[i].ptrw()[0] = make<T>(v);
			} else {
				o.tok("empty");
			}
			break;
		case 12:
			if (pos >= 0 && pos < h[i].size()) {
				h[i].get_m(pos) = make<T>(v);
			} else {
				o.tok("skip");
			}
			break;
		case 13: {
			CowData<T> t(h[j]);
			o.u(rc(t));
			h[i] = std::move(t);
		} break;
		case 14: {
			CowData<T> t(std::move(h[j]));
			h[i] = t;
		} break;
		case 15:
			h[i] = CowData<T>({ make<T>(v), make<T>(v + 1), make<T>(v + 2) });
			break;
		case 16:
			h[i] = CowData<T>(h[j].span());
			break;
		case 17:
			if (pos >= 0 && pos < h[i].size()) {
				o.i(value_of(h[i].get(pos)));
			} else {
				o.tok("skip");
			}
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
		CowData<T> h[4];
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

// --- fixed script with the tracked type ---------------------------------------------------

static Val tracked_script() {
	life.clear();
	next_id = 1;
	std::vector<Val> steps;
	auto step = [&](const char *p_what) {
		std::vector<Val> l;
		for (const std::string &e : life) {
			l.push_back(enc_string(e));
		}
		life.clear();
		steps.push_back(enc_list({ enc_string(p_what), enc_list(l), take_calls() }));
	};
	{
		CowData<Tracked> a;
		a.push_back(Tracked(1));
		a.push_back(Tracked(2));
		a.push_back(Tracked(3));
		step("push_back x3");
		CowData<Tracked> b(a);
		step("copy construct (shared)");
		b.set(1, Tracked(9));
		step("set on a shared buffer (fork)");
		a.insert(1, Tracked(5));
		step("insert (sole owner)");
		a.remove_at(0);
		step("remove_at");
		a.resize<true>(6);
		step("resize<true> grow");
		a.resize<true>(2);
		step("resize<true> shrink");
		CowData<Tracked> c;
		c.append(a.span());
		step("append span into empty");
		c.append(c.span());
		step("append own span");
		a = c;
		step("copy assign");
		b.clear();
		step("clear");
		CowData<Tracked> d(std::move(c));
		step("move construct");
		d.remove_at(1);
		step("remove_at on a shared buffer (fork)");
		d.append(a);
		step("append CowData");
		CowData<Tracked> e({ Tracked(7), Tracked(8) });
		step("initializer_list");
		CowData<Tracked> f(e.span());
		step("span constructor");
		e = std::move(f);
		step("move assign");
		d.ptrw();
		step("ptrw (sole owner)");
		CowData<Tracked> g(d);
		g.get_m(0) = Tracked(4);
		step("get_m on a shared buffer (fork)");
	}
	step("destruction");
	return enc_list(steps);
}

// --- errors and crashes ----------------------------------------------------------------------

static Val error_messages() {
	(void)take_calls();
	CowData<int> c({ 1, 2, 3 });
	c.set(5, 0);
	c.set(-1, 0);
	c.remove_at(3);
	c.remove_at(-1);
	Error e1 = c.insert(5, 0);
	Error e2 = c.insert(-1, 0);
	Error e3 = c.resize<true>(-1);
	Error e4 = c.resize<false>(-5);
	return enc_list({ enc_int(e1), enc_int(e2), enc_int(e3), enc_int(e4), enc_int(c.size()), take_calls() });
}

static void f_get_past_end() {
	CowData<int> c({ 1, 2, 3 });
	volatile int64_t i = 3;
	(void)c.get(i);
}
static void f_get_m_negative() {
	CowData<int> c({ 1, 2, 3 });
	volatile int64_t i = -1;
	(void)c.get_m(i);
}
static void f_get_empty() {
	CowData<int> c;
	volatile int64_t i = 0;
	(void)c.get(i);
}

// --- layout and capacity policy ------------------------------------------------------------

static Val layout() {
	return enc_list({
			enc_uint(CowData<int>::REF_COUNT_OFFSET),
			enc_uint(CowData<int>::CAPACITY_OFFSET),
			enc_uint(CowData<int>::SIZE_OFFSET),
			enc_uint(CowData<int>::DATA_OFFSET),
			enc_uint(CowData<int>::MAX_INT),
			enc_uint(sizeof(CowData<int>)),
			enc_uint(sizeof(SafeNumeric<uint64_t>)),
			enc_uint(Memory::MAX_ALIGN),
			enc_bool(is_zero_constructible_v<CowData<int>>),
	});
}

static const uint64_t CAPS[] = { 0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 100, 1000, 4294967295ull, 4294967296ull,
	9223372036854775807ull, 9223372036854775808ull, 12297829382473034410ull, 18446744073709551613ull,
	18446744073709551614ull, 18446744073709551615ull };

static Val capacity_policy() {
	std::vector<Val> grow, next, smaller;
	for (uint64_t p : CAPS) {
		grow.push_back(enc_uint(CowData<int>::grow_capacity(p)));
		for (uint64_t s : CAPS) {
			next.push_back(enc_uint(CowData<int>::next_capacity(p, s)));
			smaller.push_back(enc_uint(CowData<int>::smaller_capacity(p, s)));
		}
	}
	return enc_list({ enc_list(grow), enc_list(next), enc_list(smaller) });
}

int main() {
	write(U, "layout", layout());
	write(U, "capacity_policy", capacity_policy());
	write(U, "error_messages", error_messages());
	write(U, "crash_get_past_end", in_child(f_get_past_end));
	write(U, "crash_get_m_negative", in_child(f_get_m_negative));
	write(U, "crash_get_empty", in_child(f_get_empty));
	write(U, "tracked_script", tracked_script());
	random_case<int>("random_int", 3000, 2026);
	next_id = 1;
	life.clear();
	random_case<Tracked>("random_tracked", 600, 1612);
	return 0;
}
