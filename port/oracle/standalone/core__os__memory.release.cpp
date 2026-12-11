// Standalone C++ oracle for core/os/memory, build without DEBUG_ENABLED (template_release):
// no counters (get_mem_usage() / get_mem_max_usage() are 0, ADR-0020), and the header is
// only there when p_pad_align is true (memory.cpp l. 83-87, 125-129, 178-182).
// Run: python3 port/oracle/run.py --cpp-standalone core/os/memory
// oracle: defines -UDEBUG_ENABLED

#include "core__os__memory_oracle.h"

#ifdef DEBUG_ENABLED
#error "this variant must be built without DEBUG_ENABLED"
#endif

// Rows [name, usage, peak, available] after each step.
static Val release_stats() {
	std::vector<Val> rows;
	auto row = [&](const char *p_name) {
		rows.push_back(enc_list({ enc_string(p_name), enc_uint(Memory::get_mem_usage()), enc_uint(Memory::get_mem_max_usage()), enc_uint(Memory::get_mem_available()) }));
	};
	row("start");
	void *a = Memory::alloc_static(100, false);
	row("alloc_static(100, false)");
	void *b = Memory::alloc_static(100, true);
	row("alloc_static(100, true)");
	b = Memory::realloc_static(b, 1000, true);
	row("realloc_static(100 -> 1000, true)");
	Tracked *t = memnew_arr(Tracked, 2);
	row("memnew_arr(Tracked, 2)");
	memdelete_arr(t);
	Memory::free_static(b, true);
	Memory::free_static(a, false);
	row("freed");
	events.clear();
	return enc_list(rows);
}

// Rows [pad_align, size, header size (pad only, else 0), MAX_ALIGN-aligned, zero-filled
// (zeroed only), errors].
static Val release_alloc() {
	std::vector<Val> rows;
	const size_t sizes[] = { 0, 1, 8, 100, size_t(1) << 20 };
	for (int zeroed = 0; zeroed < 2; zeroed++) {
		for (int pad = 0; pad < 2; pad++) {
			for (size_t n : sizes) {
				void *p = zeroed ? Memory::alloc_static_zeroed(n, pad) : Memory::alloc_static(n, pad);
				Val hdr = enc_uint(pad ? header_size(p) : 0);
				Val aligned = enc_bool((uintptr_t)p % Memory::MAX_ALIGN == 0);
				Val zero = enc_bool(zeroed ? all_zero(p, n) : true);
				fill_pattern(p, n);
				Memory::free_static(p, pad);
				rows.push_back(enc_list({ enc_bool(zeroed), enc_bool(pad), enc_uint(n), hdr, aligned, zero, take_calls() }));
			}
		}
	}
	return enc_list(rows);
}

// Rows [name, pad_align, result is null, header size (pad and non-null only), first
// bytes kept, errors].
static Val release_realloc() {
	std::vector<Val> rows;
	for (int pad = 0; pad < 2; pad++) {
		auto row = [&](const char *p_name, void *p_r, size_t p_kept) {
			rows.push_back(enc_list({ enc_string(p_name), enc_bool(pad), enc_bool(p_r == nullptr), enc_uint(p_r && pad ? header_size(p_r) : 0), enc_bool(p_r ? has_pattern(p_r, p_kept) : true), take_calls() }));
		};
		void *p = Memory::realloc_static(nullptr, 10, pad);
		row("realloc(nullptr, 10)", p, 0);
		fill_pattern(p, 10);
		p = Memory::realloc_static(p, 100, pad);
		row("realloc(10 -> 100)", p, 10);
		fill_pattern(p, 100);
		p = Memory::realloc_static(p, 5, pad);
		row("realloc(100 -> 5)", p, 5);
		// Fails: the block stays valid (and, with the header, records 2^62).
		void *r = Memory::realloc_static(p, HUGE_SIZE, pad);
		rows.push_back(enc_list({ enc_string("realloc(5 -> 2^62)"), enc_bool(pad), enc_bool(r == nullptr), enc_uint(pad ? header_size(p) : 0), enc_bool(has_pattern(p, 5)), take_calls() }));
		// realloc(p, 0) without the header is the C library's realloc(p, 0) (glibc: frees
		// and returns nullptr; no error since p_bytes == 0).
		p = Memory::realloc_static(p, 0, pad);
		row("realloc(5 -> 0)", p, 0);
	}
	return enc_list(rows);
}

// Rows [name, pad_align, result is null, errors].
static Val release_failures() {
	std::vector<Val> rows;
	for (int pad = 0; pad < 2; pad++) {
		void *p = Memory::alloc_static(HUGE_SIZE, pad);
		rows.push_back(enc_list({ enc_string("alloc_static(2^62)"), enc_bool(pad), enc_bool(p == nullptr), take_calls() }));
		p = Memory::alloc_static_zeroed(HUGE_SIZE, pad);
		rows.push_back(enc_list({ enc_string("alloc_static_zeroed(2^62)"), enc_bool(pad), enc_bool(p == nullptr), take_calls() }));
		p = Memory::realloc_static(nullptr, HUGE_SIZE, pad);
		rows.push_back(enc_list({ enc_string("realloc_static(nullptr, 2^62)"), enc_bool(pad), enc_bool(p == nullptr), take_calls() }));
		Memory::free_static(nullptr, pad);
		rows.push_back(enc_list({ enc_string("free_static(nullptr)"), enc_bool(pad), enc_bool(true), take_calls() }));
	}
	return enc_list(rows);
}

// memnew / memnew_arr without counters: rows [name, value, header size, element count,
// events, errors] (event usage deltas are all 0).
static Val release_memnew() {
	base_usage = Memory::get_mem_usage();
	next_id = 0;
	std::vector<Val> rows;
	Tracked *t = memnew(Tracked(5));
	rows.push_back(enc_list({ enc_string("memnew(Tracked(5))"), enc_int(t->v), enc_uint(0), enc_uint(0), take_events(), take_calls() }));
	memdelete(t);
	rows.push_back(enc_list({ enc_string("memdelete"), enc_int(-1), enc_uint(0), enc_uint(0), take_events(), take_calls() }));
	Tracked *a = memnew_arr(Tracked, 2);
	rows.push_back(enc_list({ enc_string("memnew_arr(Tracked, 2)"), enc_int(a[1].v), enc_uint(header_size(a)), enc_uint(memarr_len(a)), take_events(), take_calls() }));
	memdelete_arr(a);
	rows.push_back(enc_list({ enc_string("memdelete_arr"), enc_int(-1), enc_uint(0), enc_uint(0), take_events(), take_calls() }));
	return enc_list(rows);
}

int main() {
	write(U, "release_stats", release_stats());
	write(U, "release_alloc", release_alloc());
	write(U, "release_realloc", release_realloc());
	write(U, "release_failures", release_failures());
	write(U, "release_memnew", release_memnew());
	return 0;
}
