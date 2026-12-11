//! Port of `core/os/thread_safe.h` + `core/os/thread_safe.cpp`: the macros that give a
//! class a recursive mutex (`_thread_safe_`) and lock it in its methods, and the per-thread
//! flag telling whether the current thread may use nodes freely.
//!
//! The macros keep the C++ names in snake case (ADR-0014): `_thread_safe_class_!`,
//! `_thread_safe_method_!`, `_thread_safe_lock_!`, `_thread_safe_unlock_!`. A Rust macro
//! cannot add a field from inside a struct body, so `_thread_safe_class_!` takes the struct
//! definition and adds the field; the others take the object (`self`), which a Rust macro
//! cannot name by itself.
// @godot-unit: core/os/thread_safe

// @godot-na: #define THREAD_SAFE_CPP -- include guard of thread_safe.cpp (so it can be included in other files); a Rust module is compiled once (ADR-0014)

use core::cell::Cell;

/// `#define _THREAD_SAFE_CLASS_ mutable Mutex _thread_safe_;` — gives the class the
/// recursive mutex used by the other macros: `_thread_safe_class_! { struct Foo { … } }`.
/// The field is private, like in the C++ classes, which place the macro in their private
/// section; it is the first field (the order of fields is not observable). The struct
/// literal must initialize it: `_thread_safe_: Mutex::new()`.
// @godot-symbol: #define _THREAD_SAFE_CLASS_
#[macro_export]
macro_rules! _thread_safe_class_ {
    ($(#[$attr:meta])* $vis:vis struct $name:ident { $($body:tt)* }) => {
        $(#[$attr])*
        $vis struct $name {
            _thread_safe_: $crate::os::mutex::Mutex,
            $($body)*
        }
    };
}

/// `#define _THREAD_SAFE_METHOD_ MutexLock _thread_safe_method_(_thread_safe_);` — holds
/// the mutex of `$self` until the end of the enclosing block: `_thread_safe_method_!(self);`.
// @godot-symbol: #define _THREAD_SAFE_METHOD_
#[macro_export]
macro_rules! _thread_safe_method_ {
    ($self:expr) => {
        let _thread_safe_method_ = $crate::os::mutex::MutexLock::new(&$self._thread_safe_);
    };
}

/// `#define _THREAD_SAFE_LOCK_ _thread_safe_.lock();`
// @godot-symbol: #define _THREAD_SAFE_LOCK_
#[macro_export]
macro_rules! _thread_safe_lock_ {
    ($self:expr) => {
        $self._thread_safe_.lock();
    };
}

/// `#define _THREAD_SAFE_UNLOCK_ _thread_safe_.unlock();`
// @godot-symbol: #define _THREAD_SAFE_UNLOCK_
#[macro_export]
macro_rules! _thread_safe_unlock_ {
    ($self:expr) => {
        $self._thread_safe_.unlock();
    };
}

thread_local! {
    /// `static thread_local bool current_thread_safe_for_nodes = false;`
    // @godot-symbol: current_thread_safe_for_nodes
    static current_thread_safe_for_nodes: Cell<bool> = const { Cell::new(false) };
}

// @godot-symbol: is_current_thread_safe_for_nodes()
pub fn is_current_thread_safe_for_nodes() -> bool {
    current_thread_safe_for_nodes.with(Cell::get)
}

// @godot-symbol: set_current_thread_safe_for_nodes(bool)
pub fn set_current_thread_safe_for_nodes(safe: bool) {
    current_thread_safe_for_nodes.with(|c| c.set(safe));
}
