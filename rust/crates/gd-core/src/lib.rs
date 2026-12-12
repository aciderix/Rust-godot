//! `gd-core` — Rust port of Godot's `core/` layer.
//!
//! Module tree mirrors the C++ directory tree 1:1 (`core/error/error_list.cpp`
//! → `src/error/error_list.rs`). Every file declares the units it ports with
//! `// @godot-unit: <unit>` and each ported C++ symbol with
//! `// @godot-symbol: <id>` (ids from `port/units/<slug>/symbols.json`).
//! See `port/RULES.md` before changing anything.

pub mod core_globals;
pub mod error;
pub mod input;
pub mod math;
pub mod object;
pub mod os;
pub mod string;
pub mod templates;
pub mod thirdparty;
pub mod typedefs;
pub mod variant;
