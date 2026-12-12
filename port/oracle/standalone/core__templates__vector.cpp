// Standalone C++ oracle for core/templates/vector: error messages, the CRASH_BAD_INDEX of
// VectorWriteProxy (forked children), exhaustive tables of slice / find / rfind, random
// sequences of every public operation on 4 handles that share buffers, and the element
// lifecycle (tracked type).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/vector
//
// memory.cpp is compiled into the program. reserve() is never called (it waits for OS in the
// port). resize() of an int leaves new elements uninitialized in C++ (ADR-0025): the sequences
// write them before anything reads them. Private members (_cowdata) are read with
// -fno-access-control. Mirrored by rust/crates/gd-core/tests/core__templates__vector.rs.
// oracle: defines -fno-access-control -ffunction-sections -Wl,--gc-sections

#include "port_oracle_stream.h"

#include "core/os/memory.cpp"
#include "core/templates/vector.h"

#include <sys/wait.h>
#include <unistd.h>

#include <cstdint>
#include <string>
#include <utility>
#include <vector>

using namespace PortOracleStream;

static const char *U = "core/templates/vector";

// --- engine errors ----------------------------------------------------------------------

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

// Logs constructions, copies, copy assignments and destructions with an identity. Moves (move
// constructor and move assignment, used by SWAP) steal the identity silently: C++ moves have
// no Rust counterpart (bytes are moved, a moved-from value is never dropped).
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
		id = p_other.id;
		value = p_other.value;
		p_other.id = 0;
		return *this;
	}
	bool operator==(const Tracked &p_other) const { return value == p_other.value; }
	bool operator!=(const Tracked &p_other) const { return value != p_other.value; }
	bool operator<(const Tracked &p_other) const { return value < p_other.value; }
	~Tracked() {
		if (id) {
			life.push_back("dtor_" + std::to_string(id));
		}
	}
};

static Val take_life() {
	std::vector<Val> l;
	for (const std::string &e : life) {
		l.push_back(enc_string(e));
	}
	life.clear();
	return enc_list(l);
}

// --- state ---------------------------------------------------------------------------------

static uint64_t rc(const Vector<int> &p_v) {
	return p_v._cowdata._ptr ? p_v._cowdata._get_refcount()->get() : 0;
}

static uint64_t fnv_bytes(const uint8_t *p_b, size_t p_n, uint64_t p_h = 0xcbf29ce484222325ull) {
	for (size_t k = 0; k < p_n; k++) {
		p_h = (p_h ^ p_b[k]) * 0x100000001b3ull;
	}
	return p_h;
}

// FNV-1a 64 of the values (int32 little-endian bytes).
static uint64_t contents_hash(const Vector<int> &p_v) {
	uint64_t h = 0xcbf29ce484222325ull;
	for (int64_t i = 0; i < p_v.size(); i++) {
		uint32_t x = (uint32_t)p_v[i];
		for (int k = 0; k < 4; k++) {
			h = (h ^ ((x >> (8 * k)) & 0xff)) * 0x100000001b3ull;
		}
	}
	return h;
}

static void put_state(Out &o, Vector<int> (&p_h)[4]) {
	for (int k = 0; k < 4; k++) {
		o.i(p_h[k].size());
		o.u(p_h[k].capacity());
		o.u(rc(p_h[k]));
		o.u(contents_hash(p_h[k]));
	}
}

// One random operation (op in [0, 29)). Values come from a small domain so that find / erase
// / count / bsearch hit.
static void random_op(Out &o, Vector<int> (&h)[4], Rng &r) {
	const uint64_t op = r.next() % 29;
	const uint64_t a = r.next();
	const uint64_t b = r.next();
	const int i = (int)(a % 4);
	const int j = (int)((a >> 8) % 4);
	const int v = (int)(b % 16) - 4;
	const int64_t s = h[i].size();
	// A position in [-1, size + 1] and an index in [-size - 2, size + 2].
	const int64_t pos = (int64_t)((b >> 32) % (uint64_t)(s + 3)) - 1;
	const int64_t idx = (int64_t)((b >> 40) % (uint64_t)(2 * s + 5)) - s - 2;
	o.i((int64_t)op);
	int64_t ret = -1;
	switch (op) {
		case 0:
			ret = h[i].push_back(v);
			break;
		case 1:
			ret = h[i].append(v);
			break;
		case 2:
			ret = h[i].insert(pos, v);
			break;
		case 3:
			h[i].remove_at(pos);
			break;
		case 4:
			ret = h[i].erase(v);
			break;
		case 5:
			h[i].fill(v);
			break;
		case 6:
			h[i].reverse();
			break;
		case 7:
			h[i].set(pos, v);
			break;
		case 8:
			if (pos >= 0 && pos < s) {
				h[i].write[pos] = v;
			} else {
				o.tok("skip");
			}
			break;
		case 9: {
			// resize of an int: resize<false>; the new elements are written before any read.
			const int64_t n = (int64_t)(b % 40) - 2;
			ret = h[i].resize(n);
			for (int64_t k = s; k < h[i].size(); k++) {
				h[i].set(k, (int)(k * 3 + v));
			}
		} break;
		case 10:
			ret = h[i].resize_initialized((int64_t)(b % 40) - 2);
			break;
		case 11: {
			const int64_t sj = h[j].size();
			const int64_t e = (int64_t)((b >> 48) % (uint64_t)(2 * sj + 5)) - sj - 2;
			const int64_t bg = (int64_t)((b >> 40) % (uint64_t)(2 * sj + 5)) - sj - 2;
			h[i] = h[j].slice(bg, e);
		} break;
		case 12:
			ret = h[i].find(v, idx);
			break;
		case 13:
			ret = h[i].rfind(v, idx);
			break;
		case 14:
			ret = h[i].count(v);
			o.b(h[i].has(v));
			break;
		case 15:
			h[i].sort();
			break;
		case 16: {
			Vector<int> sorted = h[i];
			sorted.sort();
			o.i(sorted.bsearch(v, true));
			ret = sorted.bsearch(v, false);
		} break;
		case 17:
			h[i].ordered_insert(v);
			break;
		case 18:
			h[i] = h[j].duplicate();
			break;
		case 19:
			h[i].append_array(h[j]);
			break;
		case 20:
			h[i].append_array(h[j].span());
			break;
		case 21: {
			Vector<uint8_t> bytes = h[i].to_byte_array();
			o.i(bytes.size());
			o.u(fnv_bytes(bytes.ptr(), (size_t)bytes.size()));
		} break;
		case 22:
			o.b(h[i] == h[j]);
			ret = h[i] != h[j];
			break;
		case 23:
			h[i] = h[j];
			break;
		case 24:
			h[i] = std::move(h[j]);
			break;
		case 25:
			h[i].clear();
			break;
		case 26:
			if (pos >= 0 && pos < s) {
				o.i(h[i].get(pos));
				ret = std::as_const(h[i])[pos];
			} else {
				o.tok("skip");
			}
			break;
		case 27: {
			// Non-const iteration (begin() forks a shared buffer).
			int64_t sum = 0;
			for (Vector<int>::Iterator it = h[i].begin(); it != h[i].end(); ++it) {
				sum = sum * 31 + *it;
			}
			ret = sum;
		} break;
		case 28: {
			int64_t sum = 0;
			const Vector<int> &c = h[i];
			for (Vector<int>::ConstIterator it = c.begin(); it != c.end(); ++it) {
				sum = sum * 31 + *it;
			}
			ret = sum;
		} break;
	}
	o.i(ret);
	o.i((int64_t)calls.size());
	calls.clear();
	put_state(o, h);
}

static void random_case() {
	Out o(U);
	{
		Vector<int> h[4];
		Rng r(4242);
		for (int s = 0; s < 4000; s++) {
			random_op(o, h, r);
		}
	}
	o.emit("random_int");
	calls.clear();
}

// --- tables ----------------------------------------------------------------------------------

// slice(begin, end) of {0, 1, 2, 3, 4} for begin, end in [-8, 8]: [size, values…, errors].
static Val slice_table() {
	(void)take_calls();
	const Vector<int> v{ 0, 1, 2, 3, 4 };
	std::vector<Val> rows;
	for (int64_t bg = -8; bg <= 8; bg++) {
		for (int64_t e = -8; e <= 8; e++) {
			Vector<int> s = v.slice(bg, e);
			std::vector<Val> row = { enc_int(bg), enc_int(e), enc_int(s.size()) };
			for (int x : s) {
				row.push_back(enc_int(x));
			}
			row.push_back(enc_int((int64_t)calls.size()));
			calls.clear();
			rows.push_back(enc_list(row));
		}
		// The default end (CowData<T>::MAX_INT).
		Vector<int> s = v.slice(bg);
		rows.push_back(enc_list({ enc_int(bg), enc_string("default"), enc_int(s.size()), enc_int(s.is_empty() ? -1 : s[0]) }));
	}
	error_count = 0;
	return enc_list(rows);
}

// find / rfind of each value in [-1, 10] from every index in [-13, 13] of a fixed vector.
static Val find_table() {
	const Vector<int> v{ 3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5 };
	std::vector<Val> rows;
	for (int x = -1; x <= 10; x++) {
		std::vector<Val> row = { enc_int(x), enc_int(v.count(x)), enc_bool(v.has(x)), enc_int(v.find(x)), enc_int(v.rfind(x)) };
		for (int64_t from = -13; from <= 13; from++) {
			row.push_back(enc_int(v.find(x, from)));
			row.push_back(enc_int(v.rfind(x, from)));
		}
		rows.push_back(enc_list(row));
	}
	return enc_list(rows);
}

static Val error_messages() {
	(void)take_calls();
	Vector<int> v{ 1, 2, 3 };
	v.set(6, 500);
	v.remove_at(-1);
	Error e1 = v.insert(9, 0);
	Vector<int> s1 = v.slice(5, 1);
	Vector<int> s2 = v.slice(-1, -2);
	bool pb = v.push_back(4);
	bool ap = v.append(5);
	return enc_list({ enc_int(e1), enc_int(s1.size()), enc_int(s2.size()), enc_bool(pb), enc_bool(ap), enc_int(v.size()), take_calls() });
}

static void f_write_past_end() {
	Vector<int> v{ 1, 2, 3 };
	volatile int64_t i = 3;
	v.write[i] = 0;
}
static void f_write_negative() {
	Vector<int> v{ 1, 2, 3 };
	volatile int64_t i = -1;
	v.write[i] = 0;
}
static void f_index_past_end() {
	const Vector<int> v{ 1, 2, 3 };
	volatile int64_t i = 5;
	(void)v[i];
}

// --- lifecycle with the tracked type ---------------------------------------------------------

static Val tracked_script() {
	life.clear();
	next_id = 1;
	(void)take_calls();
	std::vector<Val> steps;
	auto step = [&](const char *p_what) {
		steps.push_back(enc_list({ enc_string(p_what), take_life(), take_calls() }));
	};
	{
		Vector<Tracked> v;
		v.push_back(Tracked(3));
		v.push_back(Tracked(1));
		v.append(Tracked(2));
		step("push_back x2, append");
		{
			Tracked t = v.get(0);
			(void)t;
		}
		step("get (non-const: a copy)");
		(void)std::as_const(v)[1];
		(void)std::as_const(v).get(1);
		step("operator[] const and get const");
		v.insert(1, Tracked(7));
		step("insert");
		v.set(0, Tracked(8));
		step("set");
		Vector<Tracked> w = v;
		step("copy (shared)");
		w.fill(Tracked(5));
		step("fill on a shared buffer (fork)");
		v.reverse();
		step("reverse");
		Vector<Tracked> s = v.slice(1, 3);
		step("slice");
		v.erase(Tracked(7));
		step("erase");
		v.ordered_insert(Tracked(4));
		step("ordered_insert");
		Vector<Tracked> d = v.duplicate();
		step("duplicate (shared)");
		d.append_array(s);
		step("append_array on a shared buffer (fork)");
		d.append_array(s.span());
		step("append_array span");
		d.remove_at(0);
		step("remove_at");
		(void)d.write[0];
		step("write proxy (sole owner)");
		Vector<Tracked> e = d;
		(void)e.write[1];
		step("write proxy on a shared buffer (fork)");
		e.sort();
		step("sort");
		v.clear();
		step("clear");
		w = std::move(e);
		step("move assign");
		[[maybe_unused]] Vector<Tracked> f(std::move(s));
		step("move construct");
		Vector<Tracked> g({ Tracked(9), Tracked(6) });
		step("initializer_list");
		Vector<Tracked> k(g.span());
		step("span constructor");
		k.resize(4);
		step("resize (non-trivial: initialized)");
		k.resize_initialized(1);
		step("resize_initialized (shrink)");
	}
	step("destruction");
	return enc_list(steps);
}

int main() {
	write(U, "error_messages", error_messages());
	write(U, "crash_write_past_end", in_child(f_write_past_end));
	write(U, "crash_write_negative", in_child(f_write_negative));
	write(U, "crash_index_past_end", in_child(f_index_past_end));
	write(U, "slice_table", slice_table());
	write(U, "find_table", find_table());
	write(U, "tracked_script", tracked_script());
	random_case();
	return 0;
}
