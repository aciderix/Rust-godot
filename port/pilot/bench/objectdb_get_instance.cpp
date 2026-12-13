// Benchmark of the pilot of ADR-0008, step 5: the cost of ObjectDB::get_instance in the real
// object.cpp, built with the engine's flags (-O2, THREADS_ENABLED, DEBUG_ENABLED), to compare
// with the Rust handles (rust/crates/gd-pilot-object/examples/bench_handles.rs). Not an
// oracle: no golden, timings vary with the machine.
// Run: python3 port/pilot/bench/run.py

#include "core/os/memory.cpp"
#include "core/object/object.cpp"

#include <chrono>
#include <cstdio>

void _err_print_error(const char *, const char *, int, const char *, bool, ErrorHandlerType) {}
void _err_print_error(const char *, const char *, int, const char *, const char *, bool, ErrorHandlerType) {}
void _err_flush_stdout() {}
// Referenced by object.cpp, never reached (its global maps stay empty).
void StringName::unref() { abort(); }

struct FakeObject {
	alignas(Object) unsigned char mem[sizeof(Object)] = {};
};

int main() {
	static FakeObject f;
	Object *o = reinterpret_cast<Object *>(f.mem);
	o->_ancestry = 0;
	o->_instance_id = ObjectDB::add_instance(o);
	volatile uint64_t raw_id = (uint64_t)o->_instance_id;
	const int n = 20000000;
	Object *volatile sink = nullptr;
	for (int i = 0; i < n / 10; i++) {
		sink = ObjectDB::get_instance(ObjectID(raw_id));
	}
	auto t0 = std::chrono::steady_clock::now();
	for (int i = 0; i < n; i++) {
		sink = ObjectDB::get_instance(ObjectID(raw_id));
	}
	auto t1 = std::chrono::steady_clock::now();
	(void)sink;
	printf("C++ ObjectDB::get_instance: %.2f ns\n", std::chrono::duration<double, std::nano>(t1 - t0).count() / n);
	ObjectDB::remove_instance(o);
	return 0;
}
