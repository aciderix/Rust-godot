// Standalone C++ oracle for core/variant/variant, step 4 of the pilot of ADR-0008: a Variant
// of the types NIL, BOOL, INT, FLOAT, STRING and OBJECT, with the real variant.cpp: its
// constructors, copy, assignment (same type and other type) and destruction, the reference
// counts of the RefCounted objects it holds, and the detection of a freed object
// (get_validated_object, get_validated_object_with_check). Mirrored by
// rust/crates/gd-pilot-object/tests/variant.rs.
//
// memory.cpp, char_range.cpp, ustring.cpp (first: it asserts that Array, Dictionary and Object
// are incomplete), object.cpp, ref_counted.cpp and variant.cpp are compiled unchanged; what
// the linker still references from units that are not ported is defined below as abort()
// and never reached. As in steps 2 and 3, the objects are zeroed buffers of sizeof(RefCounted)
// on which the constructors' work is done by hand (ancestry, counters, ObjectDB::add_instance);
// freeing a plain object is the destructor's work on ObjectDB (remove_instance). Each
// RefCounted object keeps one extra reference: its death (memdelete -> predelete_handler ->
// _predelete) would need the vtable of Object, that is the whole engine, and Ref<T> already
// measured it (core__object__ref_counted.cpp).
// Run: python3 port/oracle/run.py --cpp-standalone core/variant/variant
// oracle: defines -fno-access-control -Wno-invalid-offsetof -ffunction-sections -Wl,--gc-sections

#include "port_oracle_stream.h"

#include "core/os/memory.cpp"
#include "core/string/char_range.cpp"
#include "core/string/ustring.cpp"

#include "core/object/object.cpp"
#include "core/object/ref_counted.cpp"
#include "core/variant/variant.cpp"
#include "core/templates/hashfuncs.cpp"

#include "core/io/resource.h"
#include "core/string/translation_server.h"
#include "core/config/engine.h"
#include "core/extension/gdextension_manager.h"

#include <vector>

using namespace PortOracleStream;

static const char *U = "core/variant/variant";

void _err_print_error(const char *, const char *, int, const char *, bool, ErrorHandlerType) {
	error_count++;
}
void _err_print_error(const char *, const char *, int, const char *, const char *, bool, ErrorHandlerType) {
	error_count++;
}
void _err_print_error(const char *, const char *, int, const char *, const String &, bool, ErrorHandlerType) {
	error_count++;
}
void _err_flush_stdout() {}
void _err_print_index_error(const char *, const char *, int, int64_t, int64_t, const char *, const char *, const char *, bool, bool) {
	error_count++;
}

// --- code of units that are not ported, referenced by variant.cpp: never reached ---------

void print_error(const String &) { abort(); }
bool is_print_verbose_enabled() { abort(); }
Array::~Array() { abort(); }
Array::Array() { abort(); }
Array::Array(const Array &) { abort(); }
const Variant &Array::operator[](int) const { abort(); }
Error Array::resize(int) { abort(); }
void Array::set(int, const Variant &) { abort(); }
int Array::size() const { abort(); }
AABB::operator String() const { abort(); }
Basis::operator String() const { abort(); }
Projection::operator String() const { abort(); }
Quaternion::operator String() const { abort(); }
Transform3D::operator String() const { abort(); }
Color::operator String() const { abort(); }
Color Color::hex(uint32_t) { abort(); }
Color Color::html(const String &) { abort(); }
bool Color::html_is_valid(const String &) { abort(); }
Color Color::named(const String &) { abort(); }
String Resource::get_path() const { abort(); }
void Array::operator=(const Array &) { abort(); }
Callable::operator String() const { abort(); }
void Callable::operator=(const Callable &) { abort(); }
Dictionary::ConstIterator Dictionary::begin() const { abort(); }
Dictionary::ConstIterator Dictionary::end() const { abort(); }
void Dictionary::operator=(const Dictionary &) { abort(); }
NodePath::NodePath(const NodePath &) { abort(); }
NodePath::operator String() const { abort(); }
void NodePath::operator=(const NodePath &) { abort(); }
NodePath::~NodePath() { abort(); }
Plane::operator String() const { abort(); }
Rect2::operator String() const { abort(); }
Rect2i::operator String() const { abort(); }
Signal::operator String() const { abort(); }
StringName::StringName(const String &, bool) { abort(); }
StringName::StringName(const StringName &) { abort(); }
StringName &StringName::operator=(const StringName &) { abort(); }
void StringName::unref() { abort(); }
Transform2D::operator String() const { abort(); }
StringName TranslationDomain::translate(const StringName &, const StringName &) const { abort(); }
StringName TranslationServer::translate(const StringName &, const StringName &) const { abort(); }
Vector2::operator String() const { abort(); }
Vector2i::operator String() const { abort(); }
Vector3::operator String() const { abort(); }
Vector3i::operator String() const { abort(); }
Vector4::operator String() const { abort(); }
Vector4i::operator String() const { abort(); }
bool AABB::is_same(const AABB &) const { abort(); }
bool Basis::is_same(const Basis &) const { abort(); }
bool Color::is_same(const Color &) const { abort(); }
bool Plane::is_same(const Plane &) const { abort(); }
bool Projection::is_same(const Projection &) const { abort(); }
bool Quaternion::is_same(const Quaternion &) const { abort(); }
bool Transform2D::is_same(const Transform2D &) const { abort(); }
bool Transform3D::is_same(const Transform3D &) const { abort(); }
bool Vector2::is_same(const Vector2 &) const { abort(); }
bool Vector3::is_same(const Vector3 &) const { abort(); }
bool Vector4::is_same(const Vector4 &) const { abort(); }
bool Array::recursive_equal(const Array &, int) const { abort(); }
Callable::Callable(const Callable &) { abort(); }
Callable::Callable(const Object *, const StringName &) { abort(); }
Callable::~Callable() { abort(); }
Dictionary::Dictionary(const Dictionary &) { abort(); }
bool Dictionary::recursive_equal(const Dictionary &, int) const { abort(); }
NodePath::NodePath(const String &) { abort(); }
Signal::Signal(const Object *, const StringName &) { abort(); }
uint32_t StringName::get_empty_hash() { abort(); }
Variant::operator bool() const { abort(); }
void *VariantPools::alloc_small() { abort(); }
void *VariantPools::alloc_medium() { abort(); }
void *VariantPools::alloc_large() { abort(); }
void VariantPools::free_small(void *) { abort(); }
void VariantPools::free_medium(void *) { abort(); }
void VariantPools::free_large(void *) { abort(); }
bool Array::is_empty() const { abort(); }
uint32_t Array::recursive_hash(int) const { abort(); }
void Basis::set_quaternion(const Quaternion &) { abort(); }
uint32_t Callable::hash() const { abort(); }
bool Dictionary::is_empty() const { abort(); }
uint32_t Dictionary::recursive_hash(int) const { abort(); }
Dictionary::~Dictionary() { abort(); }
void NodePath::_update_hash_cache() const { abort(); }
bool NodePath::is_empty() const { abort(); }
Projection::Projection(const Transform3D &) { abort(); }
Projection::operator Transform3D() const { abort(); }
StringName Signal::get_name() const { abort(); }
void Variant::construct(Variant::Type, Variant &, const Variant **, int, Callable::CallError &) { abort(); }
void Variant::evaluate(const Operator &, const Variant &, const Variant &, Variant &, bool &) { abort(); }
Quaternion Basis::get_quaternion() const { abort(); }
Engine *Engine::get_singleton() { abort(); }
GDExtensionManager *GDExtensionManager::get_singleton() { abort(); }
void GDExtensionManager::untrack_instance_binding(void *, Object *) { abort(); }
Rect2::operator Rect2i() const { abort(); }
Rect2i::operator Rect2() const { abort(); }
Vector2::operator Vector2i() const { abort(); }
Vector2i::operator Vector2() const { abort(); }
Vector3::operator Vector3i() const { abort(); }
Vector3i::operator Vector3() const { abort(); }
Vector4i::operator Vector4() const { abort(); }

struct FakeObject {
	alignas(RefCounted) unsigned char mem[sizeof(RefCounted)] = {};
};
static const int POOL = 8;
static std::vector<FakeObject> pool(POOL);

static Object *obj(int p_index) {
	return reinterpret_cast<Object *>(pool[p_index].mem);
}
static RefCounted *rc(int p_index) {
	return reinterpret_cast<RefCounted *>(pool[p_index].mem);
}
static int index_of(const Object *p_obj) {
	return p_obj ? (int)(reinterpret_cast<const FakeObject *>(p_obj) - pool.data()) : -1;
}
// Objects 0-3: plain Objects; 4-7: RefCounted (with an extra anchoring reference).
static void build(int p_index) {
	Object *o = obj(p_index);
	if (p_index >= 4) {
		RefCounted *r = rc(p_index);
		r->_ancestry = (uint32_t)Object::AncestralClass::REF_COUNTED;
		r->refcount.init();
		r->refcount_init.init();
		r->dereference_count.set(0);
	} else {
		o->_ancestry = 0;
	}
	o->_instance_id = ObjectDB::add_instance(o);
	if (p_index >= 4) {
		rc(p_index)->init_ref(); // the anchor
	}
}
// The destructor's work on ObjectDB (plain objects only).
static void free_plain(int p_index) {
	ObjectDB::remove_instance(obj(p_index));
	obj(p_index)->_instance_id = ObjectID();
}

static const char *const STRS[] = { "", "a", "hello", "Godot" };

// The type, then the value of the basic types, the validated object (index) and the
// previously-freed flag of an object.
static void put_variant(Out &o, const Variant &p_v) {
	o.i(p_v.get_type());
	switch (p_v.get_type()) {
		case Variant::BOOL:
			o.b(p_v._data._bool);
			break;
		case Variant::INT:
			o.i(p_v._data._int);
			break;
		case Variant::FLOAT:
			o.d(p_v._data._float);
			break;
		case Variant::STRING: {
			const String &s = *reinterpret_cast<const String *>(p_v._data._mem);
			o.i(s.size());
			for (int i = 0; i < s.size(); i++) {
				o.u(s.ptr()[i]);
			}
		} break;
		case Variant::OBJECT: {
			bool freed = false;
			o.i(index_of(p_v.get_validated_object_with_check(freed)));
			o.b(freed);
			o.i(index_of(p_v.get_validated_object()));
			o.b(p_v._get_obj().id.is_valid());
			o.b(p_v._get_obj().id.is_ref_counted());
		} break;
		default:
			break;
	}
}

static Variant make(Rng &r, std::vector<bool> &p_live) {
	switch (r.next() % 6) {
		case 0:
			return Variant();
		case 1:
			return Variant(r.next() % 2 == 0);
		case 2:
			return Variant((int64_t)(r.next() % 2000) - 1000);
		case 3:
			return Variant((double)(int64_t)(r.next() % 2000) / 8.0 - 100.0);
		case 4:
			return Variant(String(STRS[r.next() % 4]));
		default: {
			int i = (int)(r.next() % (POOL + 1));
			if (i == POOL) {
				return Variant((const Object *)nullptr);
			}
			if (!p_live[i]) {
				build(i);
				p_live[i] = true;
			}
			return Variant(obj(i));
		}
	}
}

int main() {
	Out o(U);
	std::vector<bool> live(POOL, false);
	const int NV = 6;
	Variant vars[NV];
	Rng r(5051);
	for (int s = 0; s < 6000; s++) {
		uint64_t k = r.next() % 6;
		int a = (int)(r.next() % NV);
		int b = (int)(r.next() % NV);
		o.u(k);
		o.i(a);
		o.i(b);
		switch (k) {
			case 0: // assign a new value (construction, then assignment, then destruction)
				vars[a] = make(r, live);
				break;
			case 1: // copy assignment (same type or another type)
				vars[a] = vars[b];
				break;
			case 2: { // copy construction of a temporary
				Variant t(vars[b]);
				put_variant(o, t);
			} break;
			case 3: // clear
				vars[a] = Variant();
				break;
			case 4: { // free a plain object (its Variants keep the stale id)
				int i = (int)(r.next() % 4);
				if (live[i]) {
					free_plain(i);
					live[i] = false;
					o.i(i);
				} else {
					o.i(-1);
				}
			} break;
			default: // read
				put_variant(o, vars[a]);
				break;
		}
		for (int i = 4; i < POOL; i++) {
			o.i(live[i] ? rc(i)->get_reference_count() : -1);
		}
	}
	for (int j = 0; j < NV; j++) {
		vars[j] = Variant();
	}
	for (int i = 4; i < POOL; i++) {
		o.i(live[i] ? rc(i)->get_reference_count() : -1);
	}
	o.emit("variants");
	return 0;
}
