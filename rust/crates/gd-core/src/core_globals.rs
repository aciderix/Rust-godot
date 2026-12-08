//! Port of `core/core_globals.h` — state needed from global functions that cannot
//! be stored in Engine or OS (circular includes).
// @godot-unit: core/core_globals

/// `class CoreGlobals` (static members only). The C++ `static inline bool`s are
/// plain globals written during startup/shutdown and read anywhere; in Rust they
/// are atomics (`Relaxed`: independent flags, as unsynchronized in C++).
// @godot-symbol: CoreGlobals
pub mod CoreGlobals {
    use core::sync::atomic::AtomicBool;

    // @godot-symbol: CoreGlobals::leak_reporting_enabled
    pub static leak_reporting_enabled: AtomicBool = AtomicBool::new(true);
    // @godot-symbol: CoreGlobals::print_line_enabled
    pub static print_line_enabled: AtomicBool = AtomicBool::new(true);
    // @godot-symbol: CoreGlobals::print_error_enabled
    pub static print_error_enabled: AtomicBool = AtomicBool::new(true);
    // @godot-symbol: CoreGlobals::print_ready
    pub static print_ready: AtomicBool = AtomicBool::new(false);
}
