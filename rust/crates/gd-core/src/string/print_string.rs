//! Port of `core/string/print_string.{h,cpp}`: the engine's `print_line` family and the
//! registered print handlers.
//!
//! Every function and type of this unit takes or stores a `String` (and, for some, calls
//! `OS`, `Variant` or `Color`): they wait for those units, which come later in the core's
//! implementation cycle (ADR-0019). Only the reentrance guard `is_printing` is ported. It is
//! used by the printing functions once they exist.
// @godot-unit: core/string/print_string

use core::cell::Cell;

thread_local! {
    /// `static thread_local bool is_printing`: set while a printing function runs, so that
    /// a print from inside a print handler falls back to `__print_fallback` (reentrance).
    // @godot-symbol: is_printing
    #[allow(dead_code)] // read by the printing functions, which wait for core/string/ustring
    pub(crate) static is_printing: Cell<bool> = const { Cell::new(false) };
}

// @godot-na: _print_func -- `extern void (*_print_func)(String)` is declared in print_string.h but defined and used nowhere in the engine: no behavior, and any use would fail to link (ADR-0013 §2)

// @godot-wait: PrintHandlerFunc -- core/string/ustring : `void (*)(void *, const String &, bool, bool)`
// @godot-wait: PrintHandlerList -- core/string/ustring : holds a PrintHandlerFunc
// @godot-wait: PrintHandlerList::printfunc -- core/string/ustring : a PrintHandlerFunc
// @godot-wait: PrintHandlerList::userdata -- core/string/ustring : field of PrintHandlerList
// @godot-wait: PrintHandlerList::next -- core/string/ustring : field of PrintHandlerList
// @godot-wait: print_handler_list -- core/string/ustring : a PrintHandlerList *
// @godot-wait: add_print_handler(PrintHandlerList *) -- core/string/ustring : links a PrintHandlerList
// @godot-wait: remove_print_handler(const PrintHandlerList *) -- core/string/ustring : unlinks a PrintHandlerList
// @godot-wait: __print_fallback(const String &, bool, bool) -- core/string/ustring : prints p_string.utf8()
// @godot-wait: __print_line(const String &) -- core/string/ustring, core/os/os : OS::print of p_string.utf8(), then the handlers
// @godot-wait: __print_line_rich(const String &) -- core/string/ustring, core/os/os, core/math/color, core/variant/variant : BBCode to ANSI with String, Color::from_string and vformat, then OS::print_rich
// @godot-wait: print_raw(const String &) -- core/string/ustring, core/os/os : OS::print of p_string.utf8()
// @godot-wait: print_error(const String &) -- core/string/ustring, core/os/os : OS::printerr of p_string.utf8(), then the handlers
// @godot-wait: is_print_verbose_enabled() -- core/os/os : OS::get_singleton()->is_stdout_verbose()
// @godot-wait: stringify_variants(const Span<Variant> &) -- core/variant/variant, core/string/ustring : String(Variant), joined with spaces
// @godot-wait: print_line(Args...) -- core/variant/variant, core/string/ustring, core/os/os : Variant array, stringify_variants, __print_line
// @godot-wait: print_line_rich(Args...) -- core/variant/variant, core/string/ustring, core/os/os, core/math/color : Variant array, stringify_variants, __print_line_rich
// @godot-wait: #define print_verbose -- core/os/os, core/variant/variant, core/string/ustring : is_print_verbose_enabled(), then print_line
