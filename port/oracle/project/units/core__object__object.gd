## Oracle of the pilot of ADR-0008, step 6 (second part, core/object/object): signals and
## callables, seen from scripts. An Object emits its native signals (`script_changed`,
## `property_list_changed`) to native methods of other Objects (`notification`), whose logger
## script records what they receive, in order. Connect (and its errors), emit (arguments, call
## errors, blocked signals, a signal that does not exist), disconnect (and its errors),
## CONNECT_ONE_SHOT, CONNECT_REFERENCE_COUNTED, the connections a freed object leaves, and a
## receiver freed by another during the emission (skipped: its callable is no longer valid).
## Engine errors are captured from stderr (each case starts with a marker error); the value
## golden records the results, the log, and the instance ids (they appear in some messages).
## Mirrored by rust/crates/gd-pilot-object/tests/signals.rs.
# oracle: capture-stderr
extends SceneTree

const Golden = preload("res://lib/golden.gd")

const LOGGER := """extends Object
static var log := []
static var victim: Object = null
var tag := ""
func _notification(what):
	log.append([tag, what])
	if what == 2001 and victim:
		var v = victim
		victim = null
		v.free()
"""

var logger: GDScript
var rows := []


func receiver(tag: String) -> Object:
	var r = Object.new()
	r.set_script(logger)
	r.tag = tag
	return r


# A marker error, the action, then its result and the receivers' log since the marker.
func step(desc: String, action: Callable) -> void:
	push_error("case %d: %s" % [rows.size(), desc])
	logger.log.clear()
	var result = action.call()
	rows.append([desc, result, logger.log.duplicate(true)])


func _init() -> void:
	Golden.begin("core/object/object")
	logger = GDScript.new()
	logger.source_code = LOGGER
	logger.reload()

	var e = Object.new()
	var r1 = receiver("r1")
	var r2 = receiver("r2")
	var r3 = receiver("r3")
	var c1 := Callable(r1, "notification")
	var c2 := Callable(r2, "notification")
	var c3 := Callable(r3, "notification")
	var ids := [e.get_instance_id(), r1.get_instance_id(), r2.get_instance_id(), r3.get_instance_id()]

	step("emit, no connection", func(): return e.emit_signal("script_changed"))
	step("emit, no such signal", func(): return e.emit_signal("no_such_signal"))
	step("connect r1", func(): return e.connect("script_changed", c1))
	step("connect r1 again", func(): return e.connect("script_changed", c1))
	step("connect, no such signal", func(): return e.connect("no_such_signal", c1))
	step("connect, null callable", func(): return e.connect("script_changed", Callable()))
	step("connect r2", func(): return e.connect("script_changed", c2))
	step("emit 1001", func(): return e.emit_signal("script_changed", 1001))
	step("emit, no argument", func(): return e.emit_signal("script_changed"))
	step("emit, a String", func(): return e.emit_signal("script_changed", "x"))
	step("emit 1003, true, 5", func(): return e.emit_signal("script_changed", 1003, true, 5))
	step("emit, blocked", func():
		e.set_block_signals(true)
		var err = e.emit_signal("script_changed", 1004)
		e.set_block_signals(false)
		return err)
	step("is_connected r1, r3", func(): return [e.is_connected("script_changed", c1), e.is_connected("script_changed", c3)])
	step("disconnect r1", func():
		e.disconnect("script_changed", c1)
		return e.emit_signal("script_changed", 1005))
	step("disconnect r1 again", func(): e.disconnect("script_changed", c1))
	step("disconnect, no such signal", func(): e.disconnect("no_such_signal", c1))
	step("reconnect r1 (after r2)", func():
		e.connect("script_changed", c1)
		return e.emit_signal("script_changed", 1006))
	step("one shot", func():
		var a = e.connect("property_list_changed", c3, CONNECT_ONE_SHOT)
		var b = e.emit_signal("property_list_changed", 1007)
		var c = e.is_connected("property_list_changed", c3)
		var d = e.emit_signal("property_list_changed", 1008)
		return [a, b, c, d])
	step("reference counted", func():
		var a = e.connect("property_list_changed", c3, CONNECT_REFERENCE_COUNTED)
		var b = e.connect("property_list_changed", c3, CONNECT_REFERENCE_COUNTED)
		e.disconnect("property_list_changed", c3)
		var c = e.is_connected("property_list_changed", c3)
		e.disconnect("property_list_changed", c3)
		var d = e.is_connected("property_list_changed", c3)
		return [a, b, c, d])
	step("free r1 (connected)", func():
		var before = e.get_signal_connection_list("script_changed").size()
		r1.free()
		var after = e.get_signal_connection_list("script_changed").size()
		return [before, after, e.is_connected("script_changed", c1), e.emit_signal("script_changed", 1009)])
	step("free the emitter", func():
		var before = r2.get_incoming_connections().size()
		e.free()
		return [before, r2.get_incoming_connections().size()])

	var e2 = Object.new()
	var killer = receiver("killer")
	var victim = receiver("victim")
	var after = receiver("after")
	step("a receiver frees another during the emission", func():
		e2.connect("script_changed", Callable(killer, "notification"))
		e2.connect("script_changed", Callable(victim, "notification"))
		e2.connect("script_changed", Callable(after, "notification"))
		logger.victim = victim
		return e2.emit_signal("script_changed", 2001))

	e2.free()
	killer.free()
	after.free()
	r2.free()
	r3.free()
	Golden.write("signals", [ids, rows])
	Golden.done(self)
