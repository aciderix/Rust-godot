// Standalone C++ oracle for core/object/ref_counted, step 3 of the pilot of ADR-0008: the
// counters of RefCounted (init_ref, reference, unreference, deinit_ref, get_reference_count,
// is_referenced) and the Ref<T> smart pointer (from a raw pointer, copy, move, assignment,
// unref, temporaries), on random sequences, and the order in which Ref<T> takes the new object
// and releases the old one. Mirrored by
// rust/crates/gd-pilot-object/tests/ref_counted.rs.
//
// memory.cpp and ref_counted.cpp are compiled unchanged. As for ObjectDB (step 2), no
// constructor of Object is linked (its vtable would pull in the whole engine): the objects are
// zeroed buffers of sizeof(RefCounted) on which the constructor's work is done by hand
// (REF_COUNTED ancestry, refcount.init(), refcount_init.init(), dereference_count 0). With no
// script instance, extension or instance binding, reference() / unreference() only count.
// predelete_handler (object.cpp) is defined here: it records which object Ref<T>::unref asks
// memdelete to destroy and refuses, so the buffer is kept and can be built again.
// Run: python3 port/oracle/run.py --cpp-standalone core/object/ref_counted
// oracle: defines -fno-access-control -ffunction-sections -Wl,--gc-sections

#include "port_oracle_stream.h"

#include "core/os/memory.cpp"
#include "core/object/ref_counted.cpp"

#include <utility>
#include <vector>

using namespace PortOracleStream;

static const char *U = "core/object/ref_counted";

void _err_print_error(const char *, const char *, int, const char *, bool, ErrorHandlerType) {
	error_count++;
}
void _err_print_error(const char *, const char *, int, const char *, const char *, bool, ErrorHandlerType) {
	error_count++;
}
void _err_flush_stdout() {}

struct FakeRefCounted {
	alignas(RefCounted) unsigned char mem[sizeof(RefCounted)] = {};
};
static const int POOL = 10;
static std::vector<FakeRefCounted> pool(POOL);
static std::vector<int> deleted; // memdelete requests, in order

static RefCounted *rc(int p_index) {
	return reinterpret_cast<RefCounted *>(pool[p_index].mem);
}
static int index_of(const Object *p_obj) {
	return p_obj ? (int)(reinterpret_cast<const FakeRefCounted *>(p_obj) - pool.data()) : -1;
}
// The work of RefCounted::RefCounted() (and of Object(true) on the ancestry).
static void build(int p_index) {
	RefCounted *r = rc(p_index);
	r->_ancestry = (uint32_t)Object::AncestralClass::REF_COUNTED;
	r->refcount.init();
	r->refcount_init.init();
	r->dereference_count.set(0);
}

// A Ref member of each object (empty unless a case sets it).
static Ref<RefCounted> owned[POOL];

bool predelete_handler(Object *p_object) {
	int i = index_of(p_object);
	deleted.push_back(i);
	// What the destructor would do next: release the members, here the Ref member.
	owned[i].unref();
	return false; // keep the buffer
}

// Every object: reference count, refcount_init, is_referenced; then the memdelete requests
// since the last call, then -2.
static void put_all(Out &o) {
	for (int i = 0; i < POOL; i++) {
		o.u(rc(i)->get_reference_count());
		o.u(rc(i)->refcount_init.get());
		o.b(rc(i)->is_referenced());
	}
	for (int d : deleted) {
		o.i(d);
	}
	deleted.clear();
	o.i(-2);
}

int main() {
	{
		// The counters alone: a valid lifecycle per object (built, then init_ref /
		// reference / unreference / deinit_ref while alive), and reference() / init_ref() on
		// a dead object (count 0), which fail; a dead object is built again.
		Out o(U);
		std::vector<bool> alive(POOL, false);
		Rng r(3031);
		for (int s = 0; s < 4000; s++) {
			int i = (int)(r.next() % POOL);
			if (!alive[i] && r.next() % 3 == 0 && rc(i)->get_reference_count() == 0) {
				// A dead object (count 0): reference() and init_ref() fail and change nothing.
				if (r.next() % 2 == 0) {
					o.u(5);
					o.i(i);
					o.b(rc(i)->reference());
				} else {
					o.u(6);
					o.i(i);
					o.b(rc(i)->init_ref());
				}
			} else if (!alive[i]) {
				build(i);
				alive[i] = true;
				o.u(0);
				o.i(i);
			} else {
				uint64_t k = r.next() % 4;
				o.u(1 + k);
				o.i(i);
				switch (k) {
					case 0:
						o.b(rc(i)->init_ref());
						break;
					case 1:
						o.b(rc(i)->reference());
						break;
					case 2: {
						bool die = rc(i)->unreference();
						o.b(die);
						if (die) {
							alive[i] = false;
						}
					} break;
					default:
						rc(i)->deinit_ref();
						break;
				}
			}
			o.u(rc(i)->get_reference_count());
			o.u(rc(i)->refcount_init.get());
			o.b(rc(i)->is_referenced());
		}
		o.emit("counters");
	}
	{
		// Ref<RefCounted> on random operations; an object is built again once memdelete was
		// requested for it.
		Out o(U);
		for (int i = 0; i < POOL; i++) {
			build(i);
		}
		std::vector<bool> fresh(POOL, true); // built, never given to a Ref
		std::vector<bool> dead(POOL, false);
		const int NREFS = 6;
		Ref<RefCounted> refs[NREFS];
		Rng r(4049);
		for (int s = 0; s < 6000; s++) {
			uint64_t k = r.next() % 8;
			int a = (int)(r.next() % NREFS);
			int b = (int)(r.next() % NREFS);
			o.u(k);
			o.i(a);
			o.i(b);
			switch (k) {
				case 0: { // Ref = new object (operator=(T *): init_ref)
					int i = (int)(r.next() % POOL);
					if (dead[i]) {
						build(i);
						dead[i] = false;
						fresh[i] = true;
					}
					if (!fresh[i]) {
						o.i(-3);
						break;
					}
					fresh[i] = false;
					o.i(i);
					refs[a] = rc(i);
				} break;
				case 1: // copy assignment
					refs[a] = refs[b];
					break;
				case 2: // move assignment
					refs[a] = std::move(refs[b]);
					break;
				case 3: // unref
					refs[a].unref();
					break;
				case 4: { // a temporary copy
					Ref<RefCounted> t(refs[b]);
					o.i(index_of(t.ptr()));
				} break;
				case 5: // the raw pointer of a referenced object (init_ref on it again)
					refs[a] = refs[b].ptr();
					break;
				case 6: { // copy construction, then move construction into refs[a]
					Ref<RefCounted> t(refs[b]);
					Ref<RefCounted> m(std::move(t));
					o.b(t.is_null());
					refs[a] = m;
				} break;
				default: // comparisons
					o.b(refs[a] == refs[b]);
					o.b(refs[a] != refs[b]);
					o.b(refs[a] < refs[b]);
					o.b(refs[a].is_valid());
					o.b(refs[a] == refs[b].ptr());
					break;
			}
			for (int d : deleted) {
				dead[d] = true;
			}
			for (int j = 0; j < NREFS; j++) {
				o.i(index_of(refs[j].ptr()));
			}
			put_all(o);
		}
		for (int j = 0; j < NREFS; j++) {
			refs[j].unref();
		}
		put_all(o);
		o.emit("refs");
	}
	{
		// The order of ref_pointer: the new object is taken before the old one is released.
		// X (0) holds, as a member, the last Ref to Y (1); r0 holds X; r0 = Y (a raw pointer):
		// Y survives the destruction of X, which releases its member.
		Out o(U);
		for (int i = 0; i < POOL; i++) {
			build(i);
		}
		deleted.clear();
		Ref<RefCounted> r0 = rc(0);
		owned[0] = rc(1);
		put_all(o);
		r0 = rc(1);
		o.i(index_of(r0.ptr()));
		put_all(o);
		r0.unref();
		put_all(o);
		o.emit("refs_order");
	}
	return 0;
}
