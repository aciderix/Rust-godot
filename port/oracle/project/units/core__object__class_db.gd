## Oracle of the pilot of ADR-0008, step 6 (core/object/class_db): properties, seen from
## scripts, on the native class Resource (a group and four properties, `resource_name` emits
## `changed` when set):
## 1. the property list ClassDB keeps for Resource (`class_get_property_list`, no inheritance);
## 2. `Object.set` / `get` and `ClassDB.class_set_property` / `class_get_property` with values
##    of the right type, of another type (the setter still runs with the converted value; the
##    call is not valid), on a name that is not a property, on a method's name. A logger
##    script records each `changed` it receives. Engine errors are captured from stderr.
## Mirrored by rust/crates/gd-pilot-object/tests/class_db.rs.
# oracle: capture-stderr
extends SceneTree

const Golden = preload("res://lib/golden.gd")

const LOGGER := """extends Object
static var log := []
func on_changed():
	log.append("changed")
"""

var logger_script: GDScript
var rows := []


func prop(p: Dictionary) -> Array:
	return [p.name, p.type, p.class_name, p.hint, p.hint_string, p.usage]


func step(desc: String, action: Callable) -> void:
	push_error("case %d: %s" % [rows.size(), desc])
	logger_script.log.clear()
	var result = action.call()
	rows.append([desc, result, logger_script.log.duplicate()])


func _init() -> void:
	Golden.begin("core/object/class_db")

	var props := []
	for p in ClassDB.class_get_property_list("Resource", true):
		props.append(prop(p))
	Golden.write("property_list_resource", props)

	logger_script = GDScript.new()
	logger_script.source_code = LOGGER
	logger_script.reload()
	var logger = Object.new()
	logger.set_script(logger_script)
	var res := Resource.new()
	res.changed.connect(Callable(logger, "on_changed"))

	step("get resource_name", func(): return res.get("resource_name"))
	step("set resource_name abc", func():
		res.set("resource_name", "abc")
		return res.get("resource_name"))
	step("class_set_property resource_name def", func():
		return [ClassDB.class_set_property(res, "resource_name", "def"), ClassDB.class_get_property(res, "resource_name")])
	step("class_set_property resource_name 5", func():
		return [ClassDB.class_set_property(res, "resource_name", 5), res.get("resource_name")])
	step("class_set_property resource_local_to_scene yes", func():
		return [ClassDB.class_set_property(res, "resource_local_to_scene", "yes"), res.get("resource_local_to_scene")])
	step("class_set_property resource_local_to_scene 0", func():
		return [ClassDB.class_set_property(res, "resource_local_to_scene", 0), res.get("resource_local_to_scene")])
	step("class_set_property resource_local_to_scene true", func():
		return [ClassDB.class_set_property(res, "resource_local_to_scene", true), res.get("resource_local_to_scene")])
	step("class_set_property no_such", func(): return ClassDB.class_set_property(res, "no_such", 1))
	step("class_set_property is_class (a method)", func(): return ClassDB.class_set_property(res, "is_class", 1))
	step("class_set_property changed (a signal)", func(): return ClassDB.class_set_property(res, "changed", 1))
	step("class_get_property no_such", func(): return ClassDB.class_get_property(res, "no_such"))
	step("get no_such", func(): return res.get("no_such"))
	step("set no_such", func():
		res.set("no_such", 1)
		return res.get("no_such"))

	Golden.write("properties", rows)
	logger.free()
	Golden.done(self)
