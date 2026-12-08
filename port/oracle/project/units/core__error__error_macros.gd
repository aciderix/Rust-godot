## Oracle for unit core/error/error_macros: real engine errors raised through the
## C++ macros (via script-reachable engine code), captured from stderr by run.py.
## The Rust test checks the produced text (type, index/condition formatting).
# oracle: capture-stderr
extends SceneTree


func _init() -> void:
	var a := PackedInt32Array()
	# ERR_FAIL_INDEX(p_index, size()) -> _err_print_index_error formatting.
	for i in [10, -3, 0, 9223372036854775807, -9223372036854775808]:
		a.set(i, 1)
	a.resize(2)
	a.set(2, 1)
	# ERR_FAIL_COND_V(p_size < 0, ERR_INVALID_PARAMETER) -> "Returning: ..." formatting.
	a.resize(-1)
	# _err_print_error type strings.
	push_error("custom error")
	push_warning("custom warning")
	quit()
