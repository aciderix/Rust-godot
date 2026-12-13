## Oracle of the pilot of ADR-0008, step 6 (core/object/method_bind), seen from scripts:
## 1. the MethodInfo and compatibility hash (MethodInfo::get_compatibility_hash, the hash that
##    GDExtension uses to find a method) of every method of Object and RefCounted, with the
##    Variant::hash of each default argument (`hash()`);
## 2. generic calls through Object.callv (MethodBind::call, call_with_variant_args_dv): too
##    few, too many and invalid arguments; the variadic `call` and `emit_signal`. The engine errors are captured from stderr (each
##    case starts with a marker error); the value golden records what the method received and
##    returned. Mirrored by rust/crates/gd-pilot-object/tests/method_bind.rs.
# oracle: capture-stderr
extends SceneTree

const Golden = preload("res://lib/golden.gd")

const LOGGER := """extends Object
var received := []
func _notification(what):
	received.append(what)
"""


func prop(p: Dictionary) -> Array:
	return [p.name, p.type, p.class_name, p.hint, p.hint_string, p.usage]


func method_infos(cls: String) -> void:
	var rows := []
	var methods := ClassDB.class_get_method_list(cls, true)
	methods.sort_custom(func(a, b): return a.name < b.name)
	for m in methods:
		var args := []
		for a in m.args:
			args.append(prop(a))
		var defs := []
		for d in m.default_args:
			defs.append([d, hash(d)])
		rows.append([m.name, m.flags, m.hash, prop(m["return"]), args, defs])
	Golden.write("method_infos_" + cls.to_lower(), rows)


# One generic call: a marker error, the call, then what the call returned and what the
# method received (the notifications the logger script got; the blocking flag).
func call_case(rows: Array, obj, method: String, args: Array) -> void:
	push_error("case %d: %s%s" % [rows.size(), method, var_to_str(args)])
	obj.received = []
	var ret = obj.callv(method, args)
	rows.append([method, args, ret, obj.received.duplicate(), obj.is_blocking_signals()])
	obj.set_block_signals(false)


func _init() -> void:
	Golden.begin("core/object/method_bind")
	method_infos("Object")
	method_infos("RefCounted")

	var script := GDScript.new()
	script.source_code = LOGGER
	script.reload()
	var obj = Object.new()
	obj.set_script(script)

	var rows := []
	# notification(what: int, reversed: bool = false)
	call_case(rows, obj, "notification", [])
	call_case(rows, obj, "notification", [1001])
	call_case(rows, obj, "notification", [1002, true])
	call_case(rows, obj, "notification", [1003, true, 5])
	call_case(rows, obj, "notification", ["x"])
	call_case(rows, obj, "notification", [1005, "y"])
	call_case(rows, obj, "notification", ["1006", "z"])
	call_case(rows, obj, "notification", [1007.9])
	call_case(rows, obj, "notification", [true])
	call_case(rows, obj, "notification", [null])
	call_case(rows, obj, "notification", [1010, 2])
	call_case(rows, obj, "notification", [1011, ""])
	# set_block_signals(enable: bool)
	call_case(rows, obj, "set_block_signals", ["yes"])
	call_case(rows, obj, "set_block_signals", [""])
	call_case(rows, obj, "set_block_signals", [1.5])
	call_case(rows, obj, "set_block_signals", [])
	# is_class(class: String) -> bool
	call_case(rows, obj, "is_class", ["Object"])
	call_case(rows, obj, "is_class", [5])
	call_case(rows, obj, "is_class", ["Object", 1])
	# get_instance_id() -> int
	call_case(rows, obj, "get_instance_id", [1])
	# call(method, ...) and emit_signal(signal, ...): variadic (MethodBindVarArgTR)
	call_case(rows, obj, "call", [])
	call_case(rows, obj, "call", [5])
	call_case(rows, obj, "call", ["notification", 1012])
	call_case(rows, obj, "emit_signal", [])
	call_case(rows, obj, "emit_signal", ["script_changed"])
	Golden.write("callv", rows)

	obj.free()
	Golden.done(self)
