// Standalone C++ oracle for core/os/memory (default build: DEBUG_ENABLED, ADR-0020).
// Run: python3 port/oracle/run.py --cpp-standalone core/os/memory
//
// memory.cpp is not header-only: it is compiled into this program unchanged (through
// core__os__memory_oracle.h, shared with the .release and .dev variants), with the engine
// flags of memory.cpp; its error reports are recorded. Nothing else in this program allocates through
// Memory (std containers use the global operator new, which Godot does not replace), so
// every counter delta below is exact.
//
// Counters (ADR-0020 §1): a case starts with "headroom 0" (a filler block brings the
// usage up to the peak), so the peak delta of each step depends on the steps of the case
// only. A failed realloc raises the counters by ~2^62 for good: it runs in a forked child.
// Each step records [usage delta, peak delta] as signed 64-bit integers.

#include "core__os__memory_oracle.h"

// --- constants, get_aligned_address ---------------------------------------------------

static Val constants() {
	return enc_list({ enc_uint(Memory::SIZE_OFFSET), enc_uint(Memory::ELEMENT_OFFSET), enc_uint(Memory::DATA_OFFSET), enc_uint(Memory::MAX_ALIGN), enc_uint(Memory::get_mem_available()) });
}

// Rows [address, alignment, result]; alignment 0 is a division by zero (never used).
static Val aligned_address() {
	const size_t M = SIZE_MAX;
	const size_t addrs[] = { 0, 1, 2, 3, 7, 8, 9, 15, 16, 17, 31, 100, 4095, 4096, 4097, M - 16, M - 15, M - 8, M - 1, M };
	const size_t aligns[] = { 1, 2, 3, 4, 8, 16, 24, 32, 64, 4096, M - 1, M };
	std::vector<Val> rows;
	for (size_t a : addrs) {
		for (size_t al : aligns) {
			rows.push_back(enc_list({ enc_uint(a), enc_uint(al), enc_uint(Memory::get_aligned_address(a, al)) }));
		}
	}
	return enc_list(rows);
}

// --- alloc_static / alloc_static_zeroed / free_static -------------------------------

// Rows [zeroed, pad_align, size, alloc deltas, header size, MAX_ALIGN-aligned, zero-filled
// (zeroed only), free deltas, errors].
static Val alloc_free() {
	void *filler = level();
	std::vector<Val> rows;
	const size_t sizes[] = { 0, 1, 7, 8, 9, 16, 17, 100, 4096, size_t(1) << 20 };
	for (int zeroed = 0; zeroed < 2; zeroed++) {
		for (int pad = 0; pad < 2; pad++) {
			for (size_t n : sizes) {
				Step s = begin();
				void *p = zeroed ? Memory::alloc_static_zeroed(n, pad) : Memory::alloc_static(n, pad);
				Val d_alloc = deltas(s);
				Val hdr = enc_uint(header_size(p));
				Val aligned = enc_bool((uintptr_t)p % Memory::MAX_ALIGN == 0);
				Val zero = enc_bool(zeroed ? all_zero(p, n) : true);
				fill_pattern(p, n); // the whole block is usable
				s = begin();
				Memory::free_static(p, pad);
				rows.push_back(enc_list({ enc_bool(zeroed), enc_bool(pad), enc_uint(n), d_alloc, hdr, aligned, zero, deltas(s), take_calls() }));
			}
		}
	}
	Memory::free_static(filler);
	return enc_list(rows);
}

// Failures that leave the counters unchanged. Rows [name, result is null, deltas, errors].
static Val failures() {
	void *filler = level();
	std::vector<Val> rows;
	for (int pad = 0; pad < 2; pad++) {
		Step s = begin();
		void *p = Memory::alloc_static(HUGE_SIZE, pad);
		rows.push_back(enc_list({ enc_string("alloc_static(2^62)"), enc_bool(pad), enc_bool(p == nullptr), deltas(s), take_calls() }));
		s = begin();
		p = Memory::alloc_static_zeroed(HUGE_SIZE, pad);
		rows.push_back(enc_list({ enc_string("alloc_static_zeroed(2^62)"), enc_bool(pad), enc_bool(p == nullptr), deltas(s), take_calls() }));
		s = begin();
		p = Memory::realloc_static(nullptr, HUGE_SIZE, pad);
		rows.push_back(enc_list({ enc_string("realloc_static(nullptr, 2^62)"), enc_bool(pad), enc_bool(p == nullptr), deltas(s), take_calls() }));
		s = begin();
		Memory::free_static(nullptr, pad);
		rows.push_back(enc_list({ enc_string("free_static(nullptr)"), enc_bool(pad), enc_bool(true), deltas(s), take_calls() }));
	}
	Memory::free_static(filler);
	return enc_list(rows);
}

// --- realloc_static ---------------------------------------------------------------

// Rows [name, pad_align, result is null, header size (0 if null), first bytes kept, deltas, errors].
static Val reallocs() {
	void *filler = level();
	std::vector<Val> rows;
	for (int pad = 0; pad < 2; pad++) {
		auto row = [&](const char *p_name, const Step &p_s, void *p_r, size_t p_kept) {
			rows.push_back(enc_list({ enc_string(p_name), enc_bool(pad), enc_bool(p_r == nullptr), enc_uint(p_r ? header_size(p_r) : 0), enc_bool(p_r ? has_pattern(p_r, p_kept) : true), deltas(p_s), take_calls() }));
		};
		Step s = begin();
		void *p = Memory::realloc_static(nullptr, 10, pad);
		row("realloc(nullptr, 10)", s, p, 0);
		fill_pattern(p, 10);
		s = begin();
		p = Memory::realloc_static(p, 100, pad);
		row("realloc(10 -> 100)", s, p, 10);
		fill_pattern(p, 100);
		s = begin();
		p = Memory::realloc_static(p, size_t(1) << 20, pad);
		row("realloc(100 -> 2^20)", s, p, 100);
		s = begin();
		p = Memory::realloc_static(p, 5, pad);
		row("realloc(2^20 -> 5)", s, p, 5);
		s = begin();
		p = Memory::realloc_static(p, 5, pad);
		row("realloc(5 -> 5)", s, p, 5);
		s = begin();
		p = Memory::realloc_static(p, 64, pad);
		row("realloc(5 -> 64)", s, p, 5);
		s = begin();
		p = Memory::realloc_static(p, 0, pad);
		row("realloc(64 -> 0)", s, p, 0);
	}
	Memory::free_static(filler);
	return enc_list(rows);
}

// realloc to 2^62 fails after the counters and the header were updated (memory.cpp
// l. 135-153): the block stays valid and is freed afterwards. Runs in a child.
static void f_realloc_fail() {
	void *filler = level();
	std::vector<Val> rows;
	for (int pad = 0; pad < 2; pad++) {
		Step s = begin();
		void *p = Memory::alloc_static(10, pad);
		fill_pattern(p, 10);
		rows.push_back(enc_list({ enc_string("alloc(10)"), enc_bool(pad), deltas(s), take_calls() }));
		s = begin();
		void *r = Memory::realloc_static(p, HUGE_SIZE, pad);
		rows.push_back(enc_list({ enc_string("realloc(10 -> 2^62)"), enc_bool(pad), enc_bool(r == nullptr), enc_uint(header_size(p)), enc_bool(has_pattern(p, 10)), deltas(s), take_calls() }));
		s = begin();
		Memory::free_static(p, pad);
		rows.push_back(enc_list({ enc_string("free"), enc_bool(pad), deltas(s), take_calls() }));
	}
	Memory::free_static(filler);
	child_send(enc_list(rows));
}

// --- alloc_aligned_static / realloc_aligned_static / free_aligned_static -------------

// The offset stored before the block depends on the malloc address modulo the
// alignment. For each alignment, blocks are allocated until every residue of the malloc
// address (a multiple of 16, malloc's alignment here) has been seen. Rows [alignment,
// residue, offset, aligned, usage delta of the allocation].
static Val aligned_offsets() {
	void *filler = level();
	std::vector<Val> rows;
	const size_t aligns[] = { 1, 2, 4, 8, 16, 32, 64, 128 };
	for (size_t a : aligns) {
		const size_t residues = a > 16 ? a / 16 : 1;
		std::vector<int64_t> offset_of(residues, -1);
		std::vector<void *> live;
		size_t seen = 0;
		for (size_t k = 0; k < 4096 && seen < residues; k++) {
			Step s = begin();
			void *p2 = Memory::alloc_aligned_static(1 + 24 * (k % 11), a);
			Val d = deltas(s);
			live.push_back(p2);
			const uint32_t offset = *((uint32_t *)p2 - 1);
			const uintptr_t p1 = (uintptr_t)p2 - offset;
			const size_t residue = p1 % a;
			const size_t slot = a > 16 ? residue / 16 : 0;
			if (offset_of[slot] < 0) {
				offset_of[slot] = offset;
				seen++;
				rows.push_back(enc_list({ enc_uint(a), enc_uint(residue), enc_uint(offset), enc_bool((uintptr_t)p2 % a == 0), d }));
			}
		}
		for (void *p : live) {
			Memory::free_aligned_static(p);
		}
	}
	Memory::free_static(filler);
	return enc_list(rows);
}

// Rows [name, result is null, aligned, first bytes kept, deltas, errors].
static Val aligned_steps() {
	void *filler = level();
	std::vector<Val> rows;
	auto row = [&](const char *p_name, const Step &p_s, void *p_r, size_t p_align, size_t p_kept) {
		rows.push_back(enc_list({ enc_string(p_name), enc_bool(p_r == nullptr), enc_bool(p_r ? (uintptr_t)p_r % p_align == 0 : true), enc_bool(p_r ? has_pattern(p_r, p_kept) : true), deltas(p_s), take_calls() }));
	};
	Step s = begin();
	void *p = Memory::alloc_aligned_static(100, 32);
	row("alloc_aligned(100, 32)", s, p, 32, 0);
	fill_pattern(p, 100);
	s = begin();
	p = Memory::realloc_aligned_static(p, 300, 100, 64);
	row("realloc_aligned(100 -> 300, 64)", s, p, 64, 100);
	fill_pattern(p, 300);
	s = begin();
	p = Memory::realloc_aligned_static(p, 50, 50, 16);
	row("realloc_aligned(300 -> 50, 16)", s, p, 16, 50);
	s = begin();
	Memory::free_aligned_static(p);
	row("free_aligned", s, nullptr, 1, 0);
	s = begin();
	p = Memory::realloc_aligned_static(nullptr, 40, 0, 8);
	row("realloc_aligned(nullptr, 40, 8)", s, p, 8, 0);
	s = begin();
	void *q = Memory::alloc_aligned_static(HUGE_SIZE, 16);
	row("alloc_aligned(2^62, 16)", s, q, 16, 0);
	s = begin();
	q = Memory::realloc_aligned_static(p, HUGE_SIZE, 40, 16); // frees p, returns nullptr
	row("realloc_aligned(40 -> 2^62, 16)", s, q, 16, 0);
	s = begin();
	p = Memory::alloc_aligned_static(0, 4096);
	row("alloc_aligned(0, 4096)", s, p, 4096, 0);
	Memory::free_aligned_static(p);
	Memory::free_static(filler);
	return enc_list(rows);
}

// --- memnew / memdelete and friends --------------------------------------------------

// Rows [name, value (or -1), usage delta since the start of the case, events, errors].
static Val memnew_steps() {
	void *filler = level();
	base_usage = Memory::get_mem_usage();
	next_id = 0;
	std::vector<Val> rows;
	auto row = [&](const char *p_name, int64_t p_value) {
		rows.push_back(enc_list({ enc_string(p_name), enc_int(p_value), enc_int(d_now()), take_events(), take_calls() }));
	};

	Tracked *t = memnew(Tracked(5));
	row("memnew(Tracked(5))", t->v);
	memdelete(t);
	row("memdelete", -1);
	t = memnew(Tracked);
	row("memnew(Tracked)", t->v);
	memdelete(t);
	row("memdelete", -1);
	memdelete((Tracked *)nullptr);
	row("memdelete(nullptr)", -1);

	Pod *pod = memnew(Pod);
	row("memnew(Pod)", -1);
	memdelete(pod);
	row("memdelete(Pod)", -1);

	t = memnew_allocator(Tracked(6), LogAllocator);
	row("memnew_allocator(Tracked(6), LogAllocator)", t->v);
	memdelete_allocator<Tracked, LogAllocator>(t);
	row("memdelete_allocator<LogAllocator>", -1);
	memdelete_allocator<Tracked, LogAllocator>(nullptr);
	row("memdelete_allocator<LogAllocator>(nullptr)", -1);
	t = memnew_allocator(Tracked(7), DefaultAllocator);
	row("memnew_allocator(Tracked(7), DefaultAllocator)", t->v);
	memdelete_allocator<Tracked, DefaultAllocator>(t);
	row("memdelete_allocator<DefaultAllocator>", -1);

	alignas(Tracked) uint8_t buf[sizeof(Tracked)];
	Tracked *pt = memnew_placement(buf, Tracked(9));
	row("memnew_placement(buf, Tracked(9))", pt == (Tracked *)buf ? pt->v : -1);
	pt->~Tracked();
	row("~Tracked", -1);

	void *o = operator new(24, DefaultAllocator());
	row("operator new(24, DefaultAllocator)", -1);
	Memory::free_static(o, false);
	row("free_static", -1);
	o = operator new(24, log_alloc_func);
	row("operator new(24, allocfunc)", -1);
	Memory::free_static(o, false);
	row("free_static", -1);

	o = DefaultAllocator::alloc(16);
	row("DefaultAllocator::alloc(16)", -1);
	DefaultAllocator::free(o);
	row("DefaultAllocator::free", -1);

	DefaultTypedAllocator<Tracked> typed;
	t = typed.new_allocation(int64_t(11));
	row("DefaultTypedAllocator::new_allocation(11)", t->v);
	typed.delete_allocation(t);
	row("DefaultTypedAllocator::delete_allocation", -1);

	int local = 0;
	row("predelete_handler(nullptr)", predelete_handler(nullptr));
	row("predelete_handler(&local)", predelete_handler(&local));
	static_assert(std::is_same_v<memnew_result_t<Tracked>, Tracked *>);
	static_assert(std::is_same_v<decltype(_post_initialize((Tracked *)nullptr)), Tracked *>);
	row("_post_initialize(nullptr)", _post_initialize((Tracked *)nullptr) == nullptr);

	Memory::free_static(filler);
	return enc_list(rows);
}

// Rows [name, memarr_len, header size, element-count header, element values, usage delta
// since the start of the case, events, errors].
static Val arrays() {
	void *filler = level();
	base_usage = Memory::get_mem_usage();
	next_id = 0;
	std::vector<Val> rows;
	auto row = [&](const char *p_name, const void *p_arr, std::vector<Val> p_values) {
		rows.push_back(enc_list({ enc_string(p_name), enc_uint(p_arr ? memarr_len((const uint8_t *)p_arr) : 0), enc_uint(p_arr ? header_size(p_arr) : 0), enc_uint(p_arr ? elem_count_header(p_arr) : 0), enc_list(p_values), enc_int(d_now()), take_events(), take_calls() }));
	};

	Tracked *ta = memnew_arr(Tracked, 3);
	row("memnew_arr(Tracked, 3)", ta, { enc_int(ta[0].v), enc_int(ta[1].v), enc_int(ta[2].v), enc_uint(memarr_len(ta)) });
	memdelete_arr(ta);
	row("memdelete_arr(Tracked)", nullptr, {});

	Pod *pa = memnew_arr(Pod, 4);
	row("memnew_arr(Pod, 4)", pa, { enc_uint(memarr_len(pa)) });
	memdelete_arr(pa);
	row("memdelete_arr(Pod)", nullptr, {});

	int *z = memnew_arr(int, 0);
	row("memnew_arr(int, 0)", z, { enc_bool(z == nullptr) });

	uint8_t *f = memnew_arr(uint8_t, HUGE_SIZE);
	row("memnew_arr(uint8_t, 2^62)", f, { enc_bool(f == nullptr) });

	// sizeof(uint64_t) * 2^61 wraps to 0 (size_t arithmetic): a 0-byte block whose
	// element count says 2^61 (trivially constructible: nothing is written).
	uint64_t *w = memnew_arr(uint64_t, size_t(1) << 61);
	row("memnew_arr(uint64_t, 2^61)", w, { enc_bool(w == nullptr) });
	memdelete_arr(w);
	row("memdelete_arr(uint64_t)", nullptr, {});

	memdelete_arr((int *)nullptr);
	row("memdelete_arr((int *)nullptr)", nullptr, {});

	Memory::free_static(filler);
	return enc_list(rows);
}

// memnew_arr_placement / copy_arr_placement / destruct_arr_placement.
// Rows [name, element values, usage delta, events, errors].
static Val placement_arrays() {
	void *filler = level();
	base_usage = Memory::get_mem_usage();
	next_id = 0;
	std::vector<Val> rows;
	auto row = [&](const char *p_name, std::vector<Val> p_values) {
		rows.push_back(enc_list({ enc_string(p_name), enc_list(p_values), enc_int(d_now()), take_events(), take_calls() }));
	};

	int ib[4] = { -1, -1, -1, -1 };
	memnew_arr_placement(ib, 4);
	row("memnew_arr_placement(int, 4)", { enc_int(ib[0]), enc_int(ib[1]), enc_int(ib[2]), enc_int(ib[3]) });
	ib[0] = 9;
	memnew_arr_placement(ib, 0);
	row("memnew_arr_placement(int, 0)", { enc_int(ib[0]) });

	alignas(Tracked) uint8_t tb[3 * sizeof(Tracked)];
	Tracked *tp = (Tracked *)tb;
	memnew_arr_placement(tp, 3);
	row("memnew_arr_placement(Tracked, 3)", { enc_int(tp[0].v), enc_int(tp[1].v), enc_int(tp[2].v) });

	int src[3] = { 4, 5, 6 };
	int dst[3] = { 0, 0, 0 };
	copy_arr_placement(dst, src, 3);
	row("copy_arr_placement(int, 3)", { enc_int(dst[0]), enc_int(dst[1]), enc_int(dst[2]) });

	alignas(Tracked) uint8_t qb[3 * sizeof(Tracked)];
	Tracked *tq = (Tracked *)qb;
	copy_arr_placement(tq, tp, 3);
	row("copy_arr_placement(Tracked, 3)", { enc_int(tq[0].v), enc_int(tq[1].v), enc_int(tq[2].v) });

	destruct_arr_placement(tp, 3);
	row("destruct_arr_placement(Tracked, 3)", {});
	destruct_arr_placement(tq, 3);
	row("destruct_arr_placement(Tracked copies, 3)", {});
	destruct_arr_placement(ib, 4);
	row("destruct_arr_placement(int, 4)", { enc_int(ib[0]) });

	Memory::free_static(filler);
	return enc_list(rows);
}

// --- _GlobalNil --------------------------------------------------------------------

static Val global_nil() {
	_GlobalNil &n = _GlobalNilClass::_nil;
	_GlobalNil local;
	return enc_list({
			enc_list({ enc_int(n.color), enc_bool(n.left == &n), enc_bool(n.right == &n), enc_bool(n.parent == &n) }),
			enc_list({ enc_int(local.color), enc_bool(local.left == &local), enc_bool(local.right == &local), enc_bool(local.parent == &local) }),
			enc_list({ enc_uint(sizeof(_GlobalNil)), enc_uint(alignof(_GlobalNil)), enc_uint(offsetof(_GlobalNil, color)), enc_uint(offsetof(_GlobalNil, right)), enc_uint(offsetof(_GlobalNil, left)), enc_uint(offsetof(_GlobalNil, parent)) }),
	});
}

int main() {
	write(U, "constants", constants());
	write(U, "get_aligned_address", aligned_address());
	write(U, "alloc_free", alloc_free());
	write(U, "failures", failures());
	write(U, "realloc", reallocs());
	write(U, "realloc_fail", in_child(f_realloc_fail));
	write(U, "aligned_offsets", aligned_offsets());
	write(U, "aligned_steps", aligned_steps());
	write(U, "memnew", memnew_steps());
	write(U, "arrays", arrays());
	write(U, "placement_arrays", placement_arrays());
	write(U, "global_nil", global_nil());
	return 0;
}
