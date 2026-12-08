//! Port of `core/string/ustring.h` / `ustring.cpp` — IN PROGRESS.
//!
//! Only the translation-marker macros needed by already ported units exist so
//! far. `String` itself is not ported yet (see port/STATUS.md).
// @godot-unit: core/string/ustring

/// `#define TTRC(m_value) (m_value)` — marks a string for translation template
/// extraction without translating it. The extraction tooling must match
/// `ttrc!("...")` in Rust sources exactly as it matches `TTRC("...")` in C++.
#[macro_export]
macro_rules! ttrc {
    ($value:expr) => {
        $value
    };
}
