## Golden writer for the Godot -> Rust parity pipeline.
## Encoding contract: see rust/crates/gd-parity/src/lib.rs (must stay in sync).
## Values are typed and floats are exported as their exact IEEE-754 bits.
extends RefCounted

static var _out_dir := ""
static var _unit := ""
static var _count := 0
static var _failed := false


static func begin(unit: String) -> void:
	_unit = unit
	_count = 0
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--out="):
			_out_dir = a.substr(6)
	if _out_dir.is_empty():
		push_error("golden: missing --out=<dir>")
		_failed = true
		return
	DirAccess.make_dir_recursive_absolute(_out_dir)


static func f64_hex(x: float) -> String:
	return PackedFloat64Array([x]).to_byte_array().hex_encode()


static func enc(v: Variant) -> Dictionary:
	match typeof(v):
		TYPE_NIL:
			return {"t": "nil"}
		TYPE_BOOL:
			return {"t": "bool", "v": v}
		TYPE_INT:
			return {"t": "int", "v": str(v)}
		TYPE_FLOAT:
			return {"t": "float", "v": f64_hex(v), "s": str(v)}
		TYPE_STRING:
			return {"t": "String", "v": v}
		TYPE_STRING_NAME:
			return {"t": "StringName", "v": String(v)}
		TYPE_NODE_PATH:
			return {"t": "NodePath", "v": String(v)}
		TYPE_VECTOR2, TYPE_VECTOR2I:
			return {"t": type_string(typeof(v)), "v": [enc(v.x), enc(v.y)]}
		TYPE_VECTOR3, TYPE_VECTOR3I:
			return {"t": type_string(typeof(v)), "v": [enc(v.x), enc(v.y), enc(v.z)]}
		TYPE_VECTOR4, TYPE_VECTOR4I, TYPE_QUATERNION:
			return {"t": type_string(typeof(v)), "v": [enc(v.x), enc(v.y), enc(v.z), enc(v.w)]}
		TYPE_COLOR:
			return {"t": "Color", "v": [enc(v.r), enc(v.g), enc(v.b), enc(v.a)]}
		TYPE_RECT2, TYPE_RECT2I:
			return {"t": type_string(typeof(v)), "v": [enc(v.position), enc(v.size)]}
		TYPE_TRANSFORM2D:
			return {"t": "Transform2D", "v": [enc(v.x), enc(v.y), enc(v.origin)]}
		TYPE_BASIS:
			return {"t": "Basis", "v": [enc(v.x), enc(v.y), enc(v.z)]}
		TYPE_TRANSFORM3D:
			return {"t": "Transform3D", "v": [enc(v.basis), enc(v.origin)]}
		TYPE_PLANE:
			return {"t": "Plane", "v": [enc(v.normal), enc(v.d)]}
		TYPE_AABB:
			return {"t": "AABB", "v": [enc(v.position), enc(v.size)]}
		TYPE_PROJECTION:
			return {"t": "Projection", "v": [enc(v.x), enc(v.y), enc(v.z), enc(v.w)]}
		TYPE_DICTIONARY:
			var items := []
			for k in v:
				items.append([enc(k), enc(v[k])])
			return {"t": "Dictionary", "v": items}
		TYPE_ARRAY, TYPE_PACKED_BYTE_ARRAY, TYPE_PACKED_INT32_ARRAY, TYPE_PACKED_INT64_ARRAY, \
		TYPE_PACKED_FLOAT32_ARRAY, TYPE_PACKED_FLOAT64_ARRAY, TYPE_PACKED_STRING_ARRAY, \
		TYPE_PACKED_VECTOR2_ARRAY, TYPE_PACKED_VECTOR3_ARRAY, TYPE_PACKED_COLOR_ARRAY, TYPE_PACKED_VECTOR4_ARRAY:
			var items := []
			for x in v:
				items.append(enc(x))
			return {"t": type_string(typeof(v)), "v": items}
		_:
			return {"t": type_string(typeof(v)), "v": var_to_str(v)}


## Write one golden case: <out>/<case>.json. `value` is any Variant (usually an Array of cases).
static func write(case_name: String, value: Variant) -> void:
	var doc := {
		"unit": _unit,
		"case": case_name,
		"engine": Engine.get_version_info().string,
		# real_t precision of the oracle build (Vector2 components are real_t).
		"precision": "double" if Vector2(1.0 / 3.0, 0.0).x == 1.0 / 3.0 else "single",
		"value": enc(value),
	}
	# Readable metadata, compact value (goldens can hold 10^5+ items; same layout as
	# run.py --cpp-standalone).
	var text := "{\n"
	for k in doc:
		if k != "value":
			text += "  %s: %s,\n" % [JSON.stringify(k), JSON.stringify(doc[k])]
	text += "  \"value\": %s\n}\n" % JSON.stringify(doc["value"], "", false)
	var f := FileAccess.open(_out_dir.path_join(case_name + ".json"), FileAccess.WRITE)
	f.store_string(text)
	f.close()
	_count += 1


static func done(tree: SceneTree) -> void:
	print("golden: %s -> %d case(s) in %s" % [_unit, _count, _out_dir])
	tree.quit(1 if _failed else 0)
