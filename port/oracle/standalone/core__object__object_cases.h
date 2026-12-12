// Cases of the standalone oracles core__object__object{,.release}.cpp (not an oracle program
// itself): step 2 of the pilot of ADR-0008, ObjectDB (add_instance, remove_instance,
// get_instance) of the real object.cpp. Mirrored by
// rust/crates/gd-pilot-object/tests/object_db.rs.
//
// ObjectDB reads two fields of an object, `_ancestry` (is_ref_counted) and `_instance_id`
// (get_instance_id). The objects given to it here are zeroed buffers of sizeof(Object) with
// these two fields set: what ObjectDB sees of a real object. No constructor of Object is
// linked (its vtable would pull in the whole engine). memory.cpp and object.cpp are
// compiled unchanged; with -ffunction-sections -Wl,--gc-sections the linker keeps what
// ObjectDB uses. Engine errors are recorded.
#pragma once

#include "port_oracle_stream.h"

#include "core/os/memory.cpp"
#include "core/object/object.cpp"

#include <string>
#include <vector>

using namespace PortOracleStream;

static const char *U = "core/object/object";

// [function, error, message, editor_notify, type] of every engine error.
static std::vector<Val> calls;

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	error_count++;
	calls.push_back(enc_list({ enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	error_count++;
	calls.push_back(enc_list({ enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_flush_stdout() {}

// Code of units that are not ported, referenced by object.cpp: never reached (the global
// HashMap<StringName, …> of object.cpp stay empty, so their destructors unref nothing).
void StringName::unref() { abort(); }

static Val take_calls() {
	Val v = enc_list(calls);
	calls.clear();
	error_count = 0;
	return v;
}

struct FakeObject {
	alignas(Object) unsigned char mem[sizeof(Object)] = {};
};
static const int POOL = 48;
static std::vector<FakeObject> pool(POOL);

static Object *obj(int p_index) {
	return reinterpret_cast<Object *>(pool[p_index].mem);
}
static int index_of(Object *p_obj) {
	return p_obj ? (int)(reinterpret_cast<FakeObject *>(p_obj) - pool.data()) : -1;
}
// What Object::_construct_object does around ObjectDB::add_instance.
static ObjectID add(int p_index, bool p_ref_counted) {
	Object *o = obj(p_index);
	o->_ancestry = p_ref_counted ? (uint32_t)Object::AncestralClass::REF_COUNTED : 0;
	o->_instance_id = ObjectDB::add_instance(o);
	return o->_instance_id;
}
// What Object::detach_from_objectdb does.
static void remove(int p_index) {
	ObjectDB::remove_instance(obj(p_index));
	obj(p_index)->_instance_id = ObjectID();
}
// ObjectDB::debug_objects: the index of every object it visits (slot order), then -2.
static void put_debug_objects(Out &o) {
	ObjectDB::debug_objects([](Object *p_obj, void *p_user) { reinterpret_cast<Out *>(p_user)->i(index_of(p_obj)); }, &o);
	o.i(-2);
}
static void put_state(Out &o) {
	o.u(ObjectDB::slot_count);
	o.u(ObjectDB::slot_max);
	o.u(ObjectDB::validator_counter);
}

static void objectdb_cases(const std::string &p_prefix) {
	{
		// A fresh ObjectDB has no slot: even ObjectID() is out of range.
		Out o(U);
		o.i(index_of(ObjectDB::get_instance(ObjectID())));
		put_state(o);
		o.emit(p_prefix + "objectdb_fresh");
		write(U, (p_prefix + "objectdb_fresh_errors").c_str(), take_calls());
	}
	{
		// Random creations, destructions and lookups (valid or stale ids).
		Out o(U);
		std::vector<int> free_objs, live;
		for (int i = 0; i < POOL; i++) {
			free_objs.push_back(i);
		}
		std::vector<uint64_t> issued;
		Rng r(2029);
		for (int s = 0; s < 6000; s++) {
			uint64_t k = r.next() % 100;
			if (k < 45 && !free_objs.empty()) {
				size_t j = r.next() % free_objs.size();
				int idx = free_objs[j];
				free_objs[j] = free_objs.back();
				free_objs.pop_back();
				bool ref = r.next() % 2;
				ObjectID id = add(idx, ref);
				live.push_back(idx);
				issued.push_back((uint64_t)id);
				o.u(0);
				o.i(idx);
				o.u((uint64_t)id);
				put_state(o);
			} else if (k < 85 && !live.empty()) {
				size_t j = r.next() % live.size();
				int idx = live[j];
				live[j] = live.back();
				live.pop_back();
				remove(idx);
				free_objs.push_back(idx);
				o.u(1);
				o.i(idx);
				put_state(o);
			} else if (!issued.empty()) {
				uint64_t id = issued[r.next() % issued.size()];
				o.u(2);
				o.u(id);
				o.i(index_of(ObjectDB::get_instance(ObjectID(id))));
			} else {
				o.u(3);
			}
			if (s % 500 == 499) {
				put_debug_objects(o);
			}
		}
		for (int idx : live) {
			remove(idx);
		}
		put_state(o);
		o.emit(p_prefix + "objectdb_sequence");
		calls.clear();
	}
	{
		// Error paths and edge cases.
		Out o(U);
		(void)take_calls();
		// A slot beyond slot_max.
		o.i(index_of(ObjectDB::get_instance(ObjectID(uint64_t(ObjectDB::slot_max)))));
		ObjectID a = add(0, false);
		ObjectID b = add(1, true);
		o.u((uint64_t)a);
		o.u((uint64_t)b);
		// ObjectID() names slot 0 with validator 0.
		o.i(index_of(ObjectDB::get_instance(ObjectID())));
		// A stale validator: no error, nullptr.
		o.i(index_of(ObjectDB::get_instance(ObjectID((uint64_t)a ^ (uint64_t(1) << OBJECTDB_SLOT_MAX_COUNT_BITS)))));
#ifdef DEBUG_ENABLED
		// remove_instance of an object whose id names another object's slot, then with a
		// wrong validator: errors, nothing removed.
		obj(2)->_instance_id = a;
		ObjectDB::remove_instance(obj(2));
		obj(2)->_instance_id = ObjectID();
		put_state(o);
		obj(0)->_instance_id = ObjectID((uint64_t)a ^ (uint64_t(1) << OBJECTDB_SLOT_MAX_COUNT_BITS));
		ObjectDB::remove_instance(obj(0));
		obj(0)->_instance_id = a;
		put_state(o);
		o.i(index_of(ObjectDB::get_instance(a)));
#else
		// Without DEBUG_ENABLED, remove_instance trusts the id: the slot of `a` is freed
		// although obj(2) is not the object there; `a` is then unknown to ObjectDB.
		obj(2)->_instance_id = a;
		ObjectDB::remove_instance(obj(2));
		obj(2)->_instance_id = ObjectID();
		put_state(o);
		o.i(index_of(ObjectDB::get_instance(a)));
		a = add(0, false);
		o.u((uint64_t)a);
#endif
		// add_instance onto an occupied slot: the free list is corrupted on purpose.
		uint32_t saved = ObjectDB::object_slots[ObjectDB::slot_count].next_free;
		ObjectDB::object_slots[ObjectDB::slot_count].next_free = (uint64_t)a & OBJECTDB_SLOT_MAX_COUNT_MASK;
		o.u((uint64_t)ObjectDB::add_instance(obj(3)));
		ObjectDB::object_slots[ObjectDB::slot_count].next_free = saved;
		put_state(o);
		// The validator counter wraps to 1, never 0.
		ObjectDB::validator_counter = OBJECTDB_VALIDATOR_MASK - 1;
		for (int i = 4; i < 7; i++) {
			o.u((uint64_t)add(i, i == 5));
		}
		for (int i = 4; i < 7; i++) {
			o.i(index_of(ObjectDB::get_instance(obj(i)->get_instance_id())));
			remove(i);
		}
		put_debug_objects(o);
		remove(0);
		remove(1);
		put_state(o);
		put_debug_objects(o);
		o.emit(p_prefix + "objectdb_edges");
		write(U, (p_prefix + "objectdb_edge_errors").c_str(), take_calls());
	}
}
