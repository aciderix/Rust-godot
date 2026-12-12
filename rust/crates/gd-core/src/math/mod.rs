//! Port of `core/math/`.

pub mod math_defs;
pub mod math_funcs;
pub mod math_funcs_binary;
pub mod random_pcg;
pub mod vector2;
pub mod vector2i;

/// C++ `namespace Math`, which several headers extend: re-exports their items so
/// that ported code can keep writing `Math::PI`, `Math::next_power_of_2(…)`.
pub mod Math {
    pub use super::math_defs::Math::*;
    pub use super::math_funcs::*;
    pub use super::math_funcs_binary::*;
}
