#pragma once

// Golden writer for C++-side oracle cases. Encoding contract identical to
// port/oracle/project/lib/golden.gd and rust/crates/gd-parity/src/lib.rs.
//
// Run:  bin/godot.linuxbsd.editor.x86_64 --headless --test --no-skip --test-case="[Oracle]*"
// (from the repository root; output under $GODOT_ORACLE_OUT or ./port/golden).

#include "core/io/dir_access.h"
#include "core/io/file_access.h"
#include "core/io/json.h"
#include "core/os/os.h"
#include "core/variant/array.h"
#include "core/variant/dictionary.h"
#include "core/version.h"

#include <cstring>

namespace PortOracle {

inline Dictionary tagged(const String &p_t, const Variant &p_v) {
	Dictionary d;
	d["t"] = p_t;
	d["v"] = p_v;
	return d;
}

inline Dictionary enc_bool(bool p_v) { return tagged("bool", p_v); }
inline Dictionary enc_int(int64_t p_v) { return tagged("int", itos(p_v)); }
inline Dictionary enc_uint(uint64_t p_v) { return tagged("int", String::num_uint64(p_v)); }

inline Dictionary enc_float(double p_v) {
	uint8_t b[8];
	static_assert(sizeof(double) == 8);
	memcpy(b, &p_v, 8); // little-endian hosts only (oracle runs on x86_64/arm64)
	Dictionary d = tagged("float", String::hex_encode_buffer(b, 8));
	d["s"] = rtos(p_v);
	return d;
}

inline Dictionary enc_string(const String &p_v) { return tagged("String", p_v); }
inline Dictionary enc_list(const Array &p_items) { return tagged("Array", p_items); }

inline String out_dir() {
	String out = OS::get_singleton()->get_environment("GODOT_ORACLE_OUT");
	return out.is_empty() ? String("port/golden") : out;
}

inline void write(const String &p_unit, const String &p_case, const Dictionary &p_value) {
	const String dir = out_dir().path_join(p_unit.replace("/", "__"));
	DirAccess::make_dir_recursive_absolute(dir);
	Dictionary doc;
	doc["unit"] = p_unit;
	doc["case"] = p_case;
	doc["engine"] = GODOT_VERSION_FULL_BUILD;
	doc["precision"] = sizeof(real_t) == 8 ? "double" : "single";
	doc["source"] = "cpp_module";
	doc["value"] = p_value;
	Ref<FileAccess> f = FileAccess::open(dir.path_join(p_case + ".json"), FileAccess::WRITE);
	REQUIRE(f.is_valid());
	f->store_string(JSON::stringify(doc, "  ", false) + "\n");
}

} // namespace PortOracle
