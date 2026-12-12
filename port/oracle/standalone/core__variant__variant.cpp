// Standalone C++ oracle for core/variant/variant, first measurements of the pilot of
// ADR-0008 (object model): the binary layout of Variant and of what it stores for an Object
// (ObjData: ObjectID + Object *), of ObjectID, Callable, Signal, StringName and Ref<T>, the
// ObjectDB bit layout of an ObjectID, and the Variant::Type values, in this build
// (single precision). Variant: core__variant__variant.double.cpp (REAL_T_IS_DOUBLE).
// Only headers are used: no engine function is called.
// Run: python3 port/oracle/run.py --cpp-standalone core/variant/variant
// oracle: defines -fno-access-control -Wno-invalid-offsetof -ffunction-sections -Wl,--gc-sections

#include "port_oracle_stream.h"

#include "core/object/object.h"
#include "core/object/ref_counted.h"
#include "core/variant/callable.h"
#include "core/variant/variant.h"

#include <cstddef>
#include <string>

using namespace PortOracleStream;

static std::string real_suffix() {
	return sizeof(real_t) == 8 ? "_f64" : "_f32";
}

int main() {
	write("core/variant/variant", ("layout" + real_suffix()).c_str(), enc_list({
			enc_uint(sizeof(Variant)),
			enc_uint(alignof(Variant)),
			enc_uint(offsetof(Variant, type)),
			enc_uint(sizeof(Variant::Type)),
			enc_bool(std::is_signed_v<std::underlying_type_t<Variant::Type>>),
			enc_uint(offsetof(Variant, _data)),
			enc_uint(sizeof(Variant::_data)),
			enc_uint(sizeof(Variant::ObjData)),
			enc_uint(offsetof(Variant::ObjData, id)),
			enc_uint(offsetof(Variant::ObjData, obj)),
			enc_int(Variant::VARIANT_MAX),
			enc_int(Variant::NIL),
			enc_int(Variant::BOOL),
			enc_int(Variant::INT),
			enc_int(Variant::FLOAT),
			enc_int(Variant::STRING),
			enc_int(Variant::OBJECT),
			enc_int(Variant::CALLABLE),
			enc_int(Variant::SIGNAL),
			enc_int(Variant::DICTIONARY),
			enc_int(Variant::ARRAY),
	}));
	write("core/object/object_id", "layout", enc_list({
			enc_uint(sizeof(ObjectID)),
			enc_uint(alignof(ObjectID)),
			enc_bool(is_zero_constructible<ObjectID>::value),
	}));
	write("core/object/object", ("objectdb_layout" + real_suffix()).c_str(), enc_list({
			enc_int(OBJECTDB_VALIDATOR_BITS),
			enc_uint(OBJECTDB_VALIDATOR_MASK),
			enc_int(OBJECTDB_SLOT_MAX_COUNT_BITS),
			enc_uint(OBJECTDB_SLOT_MAX_COUNT_MASK),
			enc_uint(OBJECTDB_REFERENCE_BIT),
			enc_uint(sizeof(ObjectDB::ObjectSlot)),
			enc_uint(sizeof(Object)),
			enc_uint(alignof(Object)),
			enc_uint(sizeof(RefCounted)),
			enc_uint(sizeof(Ref<RefCounted>)),
	}));
	write("core/variant/callable", "layout", enc_list({
			enc_uint(sizeof(Callable)),
			enc_uint(alignof(Callable)),
			enc_uint(sizeof(Signal)),
			enc_uint(alignof(Signal)),
			enc_uint(sizeof(StringName)),
	}));
	return 0;
}
