//! Port of `core/math/vector2.{h,cpp}`: `Vector2`, the 2D vector of `real_t` (`f32`, or
//! `f64` with the feature `double-precision`).
//!
//! - Layout: `#[repr(C)]` `{ x, y }` (ABI: Variant, GDExtension, ADR-0010). The C++ union
//!   aliases `width` / `height` are the accessors [`Vector2::width`] / [`Vector2::width_mut`]
//!   (same storage as `x` / `y`).
//! - Floating point: same operations in the same order as the C++, in `real_t`; the
//!   `Math::` functions are the ported overloads (ADR-0006). `snapped` goes through
//!   `Math::snapped(double, double)`, the only overload, and back to `real_t`, as in C++.
//! - The C++ overloads `operator*(float/double/int32_t/int64_t, const Vector2 &)` are
//!   `Mul<Vector2>` for `f32`, `f64`, `i32`, `i64`: they call `operator*(real_t)` after the
//!   implicit conversion of the scalar to `real_t`.
//! - `const Vector2 &` parameters and `self` are passed by value (`Copy`, 8 or 16 bytes);
//!   by value, the inherent methods also take precedence over the trait methods of the same
//!   name.
//! - Relational operators: the C++ formulas (`x == p.x ? y < p.y : x < p.x`), NaN included;
//!   `partial_cmp` is the order they define.
//! - `HashMapHasherDefault` hashes a `Vector2` with `hash()`, `HashMapComparatorDefault`
//!   compares it with `is_same()`, as the C++ specializations select (ADR-0014 §4).
//! - `operator String()` is `From<Vector2> for String`. It and the `MATH_CHECKS` message of
//!   `slide` / `reflect` (and `bounce`, `-reflect`) call covered symbols of
//!   `core/string/ustring`, a unit that is not finished (ADR-0029); the message holds ASCII
//!   characters only, so its `utf8()` conversion for the error output cannot report anything
//!   (ADR-0027, `ErrorText`).
// @godot-unit: core/math/vector2

use crate::error::error_macros::{
    _err_flush_stdout, _err_print_error, DEV_ENABLED, ErrorHandlerType, GENERATE_TRAP,
};
use crate::math::Math;
use crate::math::math_defs::{CMP_EPSILON, MATH_CHECKS, UNIT_EPSILON, real_t};
use crate::math::math_funcs::_cpp_trunc_to_i32;
use crate::math::vector2i::Vector2i;
use crate::string::ustring::String;
use crate::templates::hashfuncs::{HASH_MURMUR3_SEED, hash_fmix32, hash_murmur3_one_real};
use crate::typedefs::{CLAMP, MAX, MIN, SIGN, is_zero_constructible, unlikely};
use core::cmp::Ordering;
use core::ops::{
    Add, AddAssign, Div, DivAssign, Index, IndexMut, Mul, MulAssign, Neg, Sub, SubAssign,
};

/// `struct Vector2`.
// @godot-symbol: Vector2
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vector2 {
    // @godot-symbol: Vector2::x
    pub x: real_t,
    // @godot-symbol: Vector2::y
    pub y: real_t,
}

/// `enum Vector2::Axis` (unscoped: a `#[repr(transparent)]` newtype over its underlying
/// type `unsigned int`, measured by the oracle; ADR-0005 names).
// @godot-symbol: Vector2::Axis
#[allow(non_camel_case_types)]
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Vector2_Axis(pub u32);

impl Vector2_Axis {
    // @godot-symbol: Vector2::Axis::AXIS_X
    pub const AxisX: Vector2_Axis = Vector2_Axis(0);
    // @godot-symbol: Vector2::Axis::AXIS_Y
    pub const AxisY: Vector2_Axis = Vector2_Axis(1);
}

crate::hash_map_hasher_default_enum!(Vector2_Axis => u32, |axis| axis.0);
crate::hash_map_comparator_default_eq!(Vector2_Axis);

/// `typedef Vector2 Size2`.
// @godot-symbol: Size2
pub type Size2 = Vector2;
/// `typedef Vector2 Point2`.
// @godot-symbol: Point2
pub type Point2 = Vector2;

/// `DEV_ASSERT((unsigned int)p_axis < 2)` of both `operator[]`, written out to name the
/// function `operator[]` as the C++ `FUNCTION_STR` does (ADR-0012).
#[inline(always)]
fn dev_assert_axis(axis: i32) {
    if DEV_ENABLED && unlikely((axis as u32) >= 2) {
        _err_print_error(
            "operator[]",
            file!(),
            line!() as i32,
            "FATAL: DEV_ASSERT failed  \"(unsigned int)p_axis < 2\" is false.",
            "",
            false,
            ErrorHandlerType::ErrHandlerError,
        );
        _err_flush_stdout();
        GENERATE_TRAP();
    }
}

/// `(&x)[p_axis]` outside `{0, 1}` reads or writes outside the object in C++ (UB, unchecked
/// without `DEV_ENABLED`): the Rust panics instead (ADR-0024).
#[cold]
#[inline(never)]
fn axis_out_of_bounds(axis: i32) -> ! {
    panic!("index out of bounds: the len is 2 but the index is {axis}")
}

impl Vector2 {
    // @godot-symbol: Vector2::LEFT
    pub const LEFT: Vector2 = Vector2::new(-1.0, 0.0);
    // @godot-symbol: Vector2::RIGHT
    pub const RIGHT: Vector2 = Vector2::new(1.0, 0.0);
    // @godot-symbol: Vector2::UP
    pub const UP: Vector2 = Vector2::new(0.0, -1.0);
    // @godot-symbol: Vector2::DOWN
    pub const DOWN: Vector2 = Vector2::new(0.0, 1.0);

    // @godot-symbol: Vector2::AXIS_COUNT
    pub const AXIS_COUNT: i32 = 2;

    /// `Vector2(real_t p_x, real_t p_y)`.
    // @godot-symbol: Vector2::Vector2(real_t, real_t)
    #[inline(always)]
    pub const fn new(x: real_t, y: real_t) -> Self {
        Vector2 { x, y }
    }

    /// `width`: the union alias of `x`.
    // @godot-symbol: Vector2::width
    #[inline(always)]
    pub const fn width(self) -> real_t {
        self.x
    }
    /// `width` as an lvalue (`x`).
    #[inline(always)]
    pub fn width_mut(&mut self) -> &mut real_t {
        &mut self.x
    }
    /// `height`: the union alias of `y`.
    // @godot-symbol: Vector2::height
    #[inline(always)]
    pub const fn height(self) -> real_t {
        self.y
    }
    /// `height` as an lvalue (`y`).
    #[inline(always)]
    pub fn height_mut(&mut self) -> &mut real_t {
        &mut self.y
    }

    /// `x < y ? AXIS_X : AXIS_Y`.
    // @godot-symbol: Vector2::min_axis_index() const
    #[inline(always)]
    pub fn min_axis_index(self) -> Vector2_Axis {
        if self.x < self.y {
            Vector2_Axis::AxisX
        } else {
            Vector2_Axis::AxisY
        }
    }

    /// `x < y ? AXIS_Y : AXIS_X`.
    // @godot-symbol: Vector2::max_axis_index() const
    #[inline(always)]
    pub fn max_axis_index(self) -> Vector2_Axis {
        if self.x < self.y {
            Vector2_Axis::AxisY
        } else {
            Vector2_Axis::AxisX
        }
    }

    /// A non-finite vector becomes `(0, 0)` (with a warning under `MATH_CHECKS`), as does the
    /// zero vector; otherwise each component is divided by the length.
    // @godot-symbol: Vector2::normalize()
    pub fn normalize(&mut self) {
        if !self.is_finite() {
            if MATH_CHECKS {
                crate::warn_print!(
                    "Vector2 cannot be normalized, the elements must be finite. Making (0, 0) as a fallback."
                );
            }
            self.zero();
            return;
        }

        let mut l = self.length_squared();
        if l == 0.0 {
            self.zero();
        } else {
            l = Math::sqrt(l);
            self.x /= l;
            self.y /= l;
        }
    }

    // @godot-symbol: Vector2::normalized() const
    pub fn normalized(self) -> Vector2 {
        let mut v = self;
        v.normalize();
        v
    }

    /// `Math::is_equal_approx(length_squared(), 1, (real_t)UNIT_EPSILON)` (no `sqrt`: more
    /// stringent).
    // @godot-symbol: Vector2::is_normalized() const
    pub fn is_normalized(self) -> bool {
        Math::is_equal_approx_tol(self.length_squared(), 1.0, UNIT_EPSILON as real_t)
    }

    /// `Vector2(1.0f / x, 1.0f / y)`.
    // @godot-symbol: Vector2::inverse() const
    #[inline(always)]
    pub fn inverse(self) -> Vector2 {
        Vector2::new(1.0 / self.x, 1.0 / self.y)
    }

    /// `Math::sqrt(x * x + y * y)`.
    // @godot-symbol: Vector2::length() const
    pub fn length(self) -> real_t {
        Math::sqrt(self.x * self.x + self.y * self.y)
    }

    // @godot-symbol: Vector2::length_squared() const
    pub fn length_squared(self) -> real_t {
        self.x * self.x + self.y * self.y
    }

    /// The vector scaled down to the length `p_len` if it is longer (C++ default argument
    /// `p_len = 1.0`, passed explicitly in Rust).
    // @godot-symbol: Vector2::limit_length(real_t) const
    pub fn limit_length(self, len: real_t) -> Vector2 {
        let l = self.length();
        let mut v = self;
        if l > 0.0 && len < l {
            v /= l;
            v *= len;
        }

        v
    }

    /// `x = y = 0`.
    // @godot-symbol: Vector2::zero()
    #[inline(always)]
    pub fn zero(&mut self) {
        self.x = 0.0;
        self.y = 0.0;
    }

    // @godot-symbol: Vector2::min(const Vector2 &) const
    #[inline]
    pub fn min(self, vector2: Vector2) -> Vector2 {
        Vector2::new(MIN(self.x, vector2.x), MIN(self.y, vector2.y))
    }

    // @godot-symbol: Vector2::minf(real_t) const
    #[inline]
    pub fn minf(self, scalar: real_t) -> Vector2 {
        Vector2::new(MIN(self.x, scalar), MIN(self.y, scalar))
    }

    // @godot-symbol: Vector2::max(const Vector2 &) const
    #[inline]
    pub fn max(self, vector2: Vector2) -> Vector2 {
        Vector2::new(MAX(self.x, vector2.x), MAX(self.y, vector2.y))
    }

    // @godot-symbol: Vector2::maxf(real_t) const
    #[inline]
    pub fn maxf(self, scalar: real_t) -> Vector2 {
        Vector2::new(MAX(self.x, scalar), MAX(self.y, scalar))
    }

    // @godot-symbol: Vector2::distance_to(const Vector2 &) const
    pub fn distance_to(self, vector2: Vector2) -> real_t {
        Math::sqrt(
            (self.x - vector2.x) * (self.x - vector2.x)
                + (self.y - vector2.y) * (self.y - vector2.y),
        )
    }

    // @godot-symbol: Vector2::distance_squared_to(const Vector2 &) const
    pub fn distance_squared_to(self, vector2: Vector2) -> real_t {
        (self.x - vector2.x) * (self.x - vector2.x) + (self.y - vector2.y) * (self.y - vector2.y)
    }

    /// `Math::atan2(cross(p_vector2), dot(p_vector2))`.
    // @godot-symbol: Vector2::angle_to(const Vector2 &) const
    pub fn angle_to(self, vector2: Vector2) -> real_t {
        Math::atan2(self.cross(vector2), self.dot(vector2))
    }

    /// `(p_vector2 - *this).angle()`.
    // @godot-symbol: Vector2::angle_to_point(const Vector2 &) const
    pub fn angle_to_point(self, vector2: Vector2) -> real_t {
        (vector2 - self).angle()
    }

    /// `Vector2(p_to.x - x, p_to.y - y)`, normalized.
    // @godot-symbol: Vector2::direction_to(const Vector2 &) const
    #[inline]
    pub fn direction_to(self, to: Vector2) -> Vector2 {
        let mut ret = Vector2::new(to.x - self.x, to.y - self.y);
        ret.normalize();
        ret
    }

    // @godot-symbol: Vector2::dot(const Vector2 &) const
    pub fn dot(self, other: Vector2) -> real_t {
        self.x * other.x + self.y * other.y
    }

    // @godot-symbol: Vector2::cross(const Vector2 &) const
    pub fn cross(self, other: Vector2) -> real_t {
        self.x * other.y - self.y * other.x
    }

    // @godot-symbol: Vector2::posmod(real_t) const
    pub fn posmod(self, r#mod: real_t) -> Vector2 {
        Vector2::new(Math::fposmod(self.x, r#mod), Math::fposmod(self.y, r#mod))
    }

    // @godot-symbol: Vector2::posmodv(const Vector2 &) const
    pub fn posmodv(self, modv: Vector2) -> Vector2 {
        Vector2::new(Math::fposmod(self.x, modv.x), Math::fposmod(self.y, modv.y))
    }

    /// `p_to * (dot(p_to) / p_to.length_squared())`.
    // @godot-symbol: Vector2::project(const Vector2 &) const
    pub fn project(self, to: Vector2) -> Vector2 {
        to * (self.dot(to) / to.length_squared())
    }

    /// `p_vec - *this * (dot(p_vec) - p_d)`.
    // @godot-symbol: Vector2::plane_project(real_t, const Vector2 &) const
    #[inline]
    pub fn plane_project(self, d: real_t, vec: Vector2) -> Vector2 {
        vec - self * (self.dot(vec) - d)
    }

    // @godot-symbol: Vector2::lerp(const Vector2 &, real_t) const
    #[inline]
    pub fn lerp(self, to: Vector2, weight: real_t) -> Vector2 {
        let mut res = self;
        res.x = Math::lerp(res.x, to.x, weight);
        res.y = Math::lerp(res.y, to.y, weight);
        res
    }

    /// Rotation by the interpolated angle and interpolated length; a zero-length input
    /// (no angle) falls back to [`Vector2::lerp`].
    // @godot-symbol: Vector2::slerp(const Vector2 &, real_t) const
    #[inline]
    pub fn slerp(self, to: Vector2, weight: real_t) -> Vector2 {
        let start_length_sq = self.length_squared();
        let end_length_sq = to.length_squared();
        if unlikely(start_length_sq == 0.0 || end_length_sq == 0.0) {
            // Zero length vectors have no angle, so the best we can do is either lerp or throw an error.
            return self.lerp(to, weight);
        }
        let start_length = Math::sqrt(start_length_sq);
        let result_length = Math::lerp(start_length, Math::sqrt(end_length_sq), weight);
        let angle = self.angle_to(to);
        self.rotated(angle * weight) * (result_length / start_length)
    }

    // @godot-symbol: Vector2::cubic_interpolate(const Vector2 &, const Vector2 &, const Vector2 &, real_t) const
    #[inline]
    pub fn cubic_interpolate(
        self,
        b: Vector2,
        pre_a: Vector2,
        post_b: Vector2,
        weight: real_t,
    ) -> Vector2 {
        let mut res = self;
        res.x = Math::cubic_interpolate(res.x, b.x, pre_a.x, post_b.x, weight);
        res.y = Math::cubic_interpolate(res.y, b.y, pre_a.y, post_b.y, weight);
        res
    }

    // @godot-symbol: Vector2::cubic_interpolate_in_time(const Vector2 &, const Vector2 &, const Vector2 &, real_t, real_t, real_t, real_t) const
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn cubic_interpolate_in_time(
        self,
        b: Vector2,
        pre_a: Vector2,
        post_b: Vector2,
        weight: real_t,
        b_t: real_t,
        pre_a_t: real_t,
        post_b_t: real_t,
    ) -> Vector2 {
        let mut res = self;
        res.x = Math::cubic_interpolate_in_time(
            res.x, b.x, pre_a.x, post_b.x, weight, b_t, pre_a_t, post_b_t,
        );
        res.y = Math::cubic_interpolate_in_time(
            res.y, b.y, pre_a.y, post_b.y, weight, b_t, pre_a_t, post_b_t,
        );
        res
    }

    // @godot-symbol: Vector2::bezier_interpolate(const Vector2 &, const Vector2 &, const Vector2 &, real_t) const
    #[inline]
    pub fn bezier_interpolate(
        self,
        control_1: Vector2,
        control_2: Vector2,
        end: Vector2,
        t: real_t,
    ) -> Vector2 {
        let mut res = self;
        res.x = Math::bezier_interpolate(res.x, control_1.x, control_2.x, end.x, t);
        res.y = Math::bezier_interpolate(res.y, control_1.y, control_2.y, end.y, t);
        res
    }

    // @godot-symbol: Vector2::bezier_derivative(const Vector2 &, const Vector2 &, const Vector2 &, real_t) const
    #[inline]
    pub fn bezier_derivative(
        self,
        control_1: Vector2,
        control_2: Vector2,
        end: Vector2,
        t: real_t,
    ) -> Vector2 {
        let mut res = self;
        res.x = Math::bezier_derivative(res.x, control_1.x, control_2.x, end.x, t);
        res.y = Math::bezier_derivative(res.y, control_1.y, control_2.y, end.y, t);
        res
    }

    /// `p_to` when within `p_delta` (or closer than `CMP_EPSILON`), else one step of
    /// `p_delta` towards it.
    // @godot-symbol: Vector2::move_toward(const Vector2 &, real_t) const
    pub fn move_toward(self, to: Vector2, delta: real_t) -> Vector2 {
        let v = self;
        let vd = to - v;
        let len = vd.length();
        if len <= delta || len < CMP_EPSILON as real_t {
            to
        } else {
            v + vd / len * delta
        }
    }

    /// The component of the vector along the plane of normal `p_normal`:
    /// `*this - p_normal * dot(p_normal)`. Under `MATH_CHECKS`, an error and `(0, 0)` when
    /// `p_normal` is not normalized (the message prints it, without a space before "must",
    /// as in C++).
    // @godot-symbol: Vector2::slide(const Vector2 &) const
    pub fn slide(self, normal: Vector2) -> Vector2 {
        if MATH_CHECKS {
            crate::err_fail_cond_v_msg!(
                !normal.is_normalized() => "!p_normal.is_normalized()",
                Vector2::default() => "Vector2()",
                plane_message(normal)
            );
        }
        self - normal * self.dot(normal)
    }

    /// `-reflect(p_normal)` (so `(-0, -0)` when `reflect` fails).
    // @godot-symbol: Vector2::bounce(const Vector2 &) const
    pub fn bounce(self, normal: Vector2) -> Vector2 {
        -self.reflect(normal)
    }

    /// The reflection across the plane of normal `p_normal`:
    /// `2.0f * p_normal * dot(p_normal) - *this`. Under `MATH_CHECKS`, an error and `(0, 0)`
    /// when `p_normal` is not normalized (the message of [`Vector2::slide`]).
    // @godot-symbol: Vector2::reflect(const Vector2 &) const
    pub fn reflect(self, normal: Vector2) -> Vector2 {
        if MATH_CHECKS {
            crate::err_fail_cond_v_msg!(
                !normal.is_normalized() => "!p_normal.is_normalized()",
                Vector2::default() => "Vector2()",
                plane_message(normal)
            );
        }
        2.0f32 * normal * self.dot(normal) - self
    }

    /// `Math::is_equal_approx` of each component.
    // @godot-symbol: Vector2::is_equal_approx(const Vector2 &) const
    pub fn is_equal_approx(self, v: Vector2) -> bool {
        Math::is_equal_approx(self.x, v.x) && Math::is_equal_approx(self.y, v.y)
    }

    /// `Math::is_same` of each component (equal, or both NaN).
    // @godot-symbol: Vector2::is_same(const Vector2 &) const
    pub fn is_same(self, v: Vector2) -> bool {
        Math::is_same(self.x, v.x) && Math::is_same(self.y, v.y)
    }

    // @godot-symbol: Vector2::is_zero_approx() const
    pub fn is_zero_approx(self) -> bool {
        Math::is_zero_approx(self.x) && Math::is_zero_approx(self.y)
    }

    // @godot-symbol: Vector2::is_finite() const
    pub fn is_finite(self) -> bool {
        Math::is_finite(self.x) && Math::is_finite(self.y)
    }

    /// `Math::atan2(y, x)`.
    // @godot-symbol: Vector2::angle() const
    pub fn angle(self) -> real_t {
        Math::atan2(self.y, self.x)
    }

    /// `Vector2(Math::cos(p_angle), Math::sin(p_angle))`.
    // @godot-symbol: Vector2::from_angle(real_t)
    pub fn from_angle(angle: real_t) -> Vector2 {
        Vector2::new(Math::cos(angle), Math::sin(angle))
    }

    /// `Math::abs` of each component (`-0.0` becomes `+0.0`).
    // @godot-symbol: Vector2::abs() const
    #[inline(always)]
    pub fn abs(self) -> Vector2 {
        Vector2::new(Math::abs(self.x), Math::abs(self.y))
    }

    // @godot-symbol: Vector2::rotated(real_t) const
    pub fn rotated(self, by: real_t) -> Vector2 {
        let sine = Math::sin(by);
        let cosi = Math::cos(by);
        Vector2::new(self.x * cosi - self.y * sine, self.x * sine + self.y * cosi)
    }

    /// `Vector2(y, -x)`.
    // @godot-symbol: Vector2::orthogonal() const
    #[inline]
    pub fn orthogonal(self) -> Vector2 {
        Vector2::new(self.y, -self.x)
    }

    // @godot-symbol: Vector2::sign() const
    pub fn sign(self) -> Vector2 {
        Vector2::new(SIGN(self.x), SIGN(self.y))
    }

    // @godot-symbol: Vector2::floor() const
    pub fn floor(self) -> Vector2 {
        Vector2::new(Math::floor(self.x), Math::floor(self.y))
    }

    // @godot-symbol: Vector2::ceil() const
    pub fn ceil(self) -> Vector2 {
        Vector2::new(Math::ceil(self.x), Math::ceil(self.y))
    }

    // @godot-symbol: Vector2::round() const
    pub fn round(self) -> Vector2 {
        Vector2::new(Math::round(self.x), Math::round(self.y))
    }

    /// `Math::snapped(double, double)` (the only overload) of each component, converted
    /// back to `real_t`.
    // @godot-symbol: Vector2::snapped(const Vector2 &) const
    #[allow(clippy::unnecessary_cast)] // `real_t` is `f64` in double precision
    pub fn snapped(self, step: Vector2) -> Vector2 {
        Vector2::new(
            Math::snapped(self.x as f64, step.x as f64) as real_t,
            Math::snapped(self.y as f64, step.y as f64) as real_t,
        )
    }

    /// As [`Vector2::snapped`] with the same step for both components.
    // @godot-symbol: Vector2::snappedf(real_t) const
    #[allow(clippy::unnecessary_cast)] // `real_t` is `f64` in double precision
    pub fn snappedf(self, step: real_t) -> Vector2 {
        Vector2::new(
            Math::snapped(self.x as f64, step as f64) as real_t,
            Math::snapped(self.y as f64, step as f64) as real_t,
        )
    }

    // @godot-symbol: Vector2::clamp(const Vector2 &, const Vector2 &) const
    pub fn clamp(self, min: Vector2, max: Vector2) -> Vector2 {
        Vector2::new(CLAMP(self.x, min.x, max.x), CLAMP(self.y, min.y, max.y))
    }

    // @godot-symbol: Vector2::clampf(real_t, real_t) const
    pub fn clampf(self, min: real_t, max: real_t) -> Vector2 {
        Vector2::new(CLAMP(self.x, min, max), CLAMP(self.y, min, max))
    }

    /// `width / height`.
    // @godot-symbol: Vector2::aspect() const
    #[inline]
    pub fn aspect(self) -> real_t {
        self.width() / self.height()
    }

    /// `hash_murmur3_one_real` of `x` (default seed) then `y`, finalized by `hash_fmix32`
    /// (±0.0 and every NaN hash the same, see `hash_murmur3_one_real`).
    // @godot-symbol: Vector2::hash() const
    #[inline]
    pub fn hash(&self) -> u32 {
        let h = hash_murmur3_one_real(self.x, HASH_MURMUR3_SEED);
        let h = hash_murmur3_one_real(self.y, h);
        hash_fmix32(h)
    }
}

/// `Vector2()`: `(0, 0)`.
impl Default for Vector2 {
    // @godot-symbol: Vector2::Vector2() noexcept
    #[inline(always)]
    fn default() -> Self {
        Vector2 { x: 0.0, y: 0.0 }
    }
}

/// `String::num_real(real_t, bool)`: the `float` overload, or the `double` one in double
/// precision (the overload that the C++ selects for `real_t`).
#[inline(always)]
fn num_real(num: real_t, trailing: bool) -> String {
    #[cfg(not(feature = "double-precision"))]
    {
        String::num_real_f32(num, trailing)
    }
    #[cfg(feature = "double-precision")]
    {
        String::num_real(num, trailing)
    }
}

/// The `MATH_CHECKS` message of `slide` and `reflect`:
/// `"The normal Vector2 " + p_normal.operator String() + "must be normalized."`.
fn plane_message(normal: Vector2) -> String {
    &(c"The normal Vector2 " + &String::from(normal)) + c"must be normalized."
}

/// `operator String() const`: `"(" + String::num_real(x, true) + ", " +
/// String::num_real(y, true) + ")"`.
impl From<Vector2> for String {
    // @godot-symbol: Vector2::operator String() const
    fn from(v: Vector2) -> String {
        &(&(&(c"(" + &num_real(v.x, true)) + c", ") + &num_real(v.y, true)) + c")"
    }
}

/// `operator Vector2i() const`: `Vector2i(x, y)`, each `real_t` truncated to `int32_t`
/// (out of range and NaN: the reference build's value, measured by the oracle).
impl From<Vector2> for Vector2i {
    // @godot-symbol: Vector2::operator Vector2i() const
    #[allow(clippy::unnecessary_cast)] // `real_t` is `f64` in double precision
    #[inline]
    fn from(v: Vector2) -> Vector2i {
        Vector2i::new(_cpp_trunc_to_i32(v.x as f64), _cpp_trunc_to_i32(v.y as f64))
    }
}

impl Index<i32> for Vector2 {
    type Output = real_t;
    // @godot-symbol: Vector2::operator[](int) const
    #[inline]
    fn index(&self, axis: i32) -> &real_t {
        dev_assert_axis(axis);
        match axis {
            0 => &self.x,
            1 => &self.y,
            _ => axis_out_of_bounds(axis),
        }
    }
}

impl IndexMut<i32> for Vector2 {
    // @godot-symbol: Vector2::operator[](int)
    #[inline]
    fn index_mut(&mut self, axis: i32) -> &mut real_t {
        // The pointer math of the C++ assumes x and y back to back, like an array
        // (`static_assert`s on `offsetof`): `#[repr(C)]` guarantees it here.
        dev_assert_axis(axis);
        match axis {
            0 => &mut self.x,
            1 => &mut self.y,
            _ => axis_out_of_bounds(axis),
        }
    }
}

/// `v[Vector2::AXIS_Y]`: the C++ enum converts implicitly to the `int` parameter.
impl Index<Vector2_Axis> for Vector2 {
    type Output = real_t;
    #[inline]
    fn index(&self, axis: Vector2_Axis) -> &real_t {
        &self[axis.0 as i32]
    }
}

impl IndexMut<Vector2_Axis> for Vector2 {
    #[inline]
    fn index_mut(&mut self, axis: Vector2_Axis) -> &mut real_t {
        &mut self[axis.0 as i32]
    }
}

impl Add for Vector2 {
    type Output = Vector2;
    // @godot-symbol: Vector2::operator+(const Vector2 &) const
    #[inline]
    fn add(self, v: Vector2) -> Vector2 {
        Vector2::new(self.x + v.x, self.y + v.y)
    }
}

impl AddAssign for Vector2 {
    // @godot-symbol: Vector2::operator+=(const Vector2 &)
    #[inline]
    fn add_assign(&mut self, v: Vector2) {
        self.x += v.x;
        self.y += v.y;
    }
}

impl Sub for Vector2 {
    type Output = Vector2;
    // @godot-symbol: Vector2::operator-(const Vector2 &) const
    #[inline]
    fn sub(self, v: Vector2) -> Vector2 {
        Vector2::new(self.x - v.x, self.y - v.y)
    }
}

impl SubAssign for Vector2 {
    // @godot-symbol: Vector2::operator-=(const Vector2 &)
    #[inline]
    fn sub_assign(&mut self, v: Vector2) {
        self.x -= v.x;
        self.y -= v.y;
    }
}

impl Mul for Vector2 {
    type Output = Vector2;
    // @godot-symbol: Vector2::operator*(const Vector2 &) const
    #[inline]
    fn mul(self, v1: Vector2) -> Vector2 {
        Vector2::new(self.x * v1.x, self.y * v1.y)
    }
}

impl Mul<real_t> for Vector2 {
    type Output = Vector2;
    // @godot-symbol: Vector2::operator*(real_t) const
    #[inline]
    fn mul(self, rvalue: real_t) -> Vector2 {
        Vector2::new(self.x * rvalue, self.y * rvalue)
    }
}

impl MulAssign<real_t> for Vector2 {
    // @godot-symbol: Vector2::operator*=(real_t)
    #[inline]
    fn mul_assign(&mut self, rvalue: real_t) {
        self.x *= rvalue;
        self.y *= rvalue;
    }
}

impl MulAssign for Vector2 {
    /// `*this = *this * p_rvalue`.
    // @godot-symbol: Vector2::operator*=(const Vector2 &)
    #[inline]
    fn mul_assign(&mut self, rvalue: Vector2) {
        *self = *self * rvalue;
    }
}

impl Div for Vector2 {
    type Output = Vector2;
    // @godot-symbol: Vector2::operator/(const Vector2 &) const
    #[inline]
    fn div(self, v1: Vector2) -> Vector2 {
        Vector2::new(self.x / v1.x, self.y / v1.y)
    }
}

impl Div<real_t> for Vector2 {
    type Output = Vector2;
    // @godot-symbol: Vector2::operator/(real_t) const
    #[inline]
    fn div(self, rvalue: real_t) -> Vector2 {
        Vector2::new(self.x / rvalue, self.y / rvalue)
    }
}

impl DivAssign<real_t> for Vector2 {
    // @godot-symbol: Vector2::operator/=(real_t)
    #[inline]
    fn div_assign(&mut self, rvalue: real_t) {
        self.x /= rvalue;
        self.y /= rvalue;
    }
}

impl DivAssign for Vector2 {
    /// `*this = *this / p_rvalue`.
    // @godot-symbol: Vector2::operator/=(const Vector2 &)
    #[inline]
    fn div_assign(&mut self, rvalue: Vector2) {
        *self = *self / rvalue;
    }
}

impl Neg for Vector2 {
    type Output = Vector2;
    // @godot-symbol: Vector2::operator-() const
    #[inline]
    fn neg(self) -> Vector2 {
        Vector2::new(-self.x, -self.y)
    }
}

impl PartialEq for Vector2 {
    // @godot-symbol: Vector2::operator==(const Vector2 &) const
    #[inline]
    fn eq(&self, vec2: &Vector2) -> bool {
        self.x == vec2.x && self.y == vec2.y
    }
    // @godot-symbol: Vector2::operator!=(const Vector2 &) const
    #[allow(clippy::partialeq_ne_impl)]
    #[inline]
    fn ne(&self, vec2: &Vector2) -> bool {
        self.x != vec2.x || self.y != vec2.y
    }
}

/// The order of the C++ relational operators: `y` decides when the `x` are equal, else
/// `x`; incomparable (NaN) gives `None`, for which each operator is false, as in C++.
impl PartialOrd for Vector2 {
    #[inline]
    fn partial_cmp(&self, other: &Vector2) -> Option<Ordering> {
        if self.x == other.x {
            self.y.partial_cmp(&other.y)
        } else {
            self.x.partial_cmp(&other.x)
        }
    }
    // @godot-symbol: Vector2::operator<(const Vector2 &) const
    #[inline]
    fn lt(&self, vec2: &Vector2) -> bool {
        if self.x == vec2.x {
            self.y < vec2.y
        } else {
            self.x < vec2.x
        }
    }
    // @godot-symbol: Vector2::operator>(const Vector2 &) const
    #[inline]
    fn gt(&self, vec2: &Vector2) -> bool {
        if self.x == vec2.x {
            self.y > vec2.y
        } else {
            self.x > vec2.x
        }
    }
    // @godot-symbol: Vector2::operator<=(const Vector2 &) const
    #[inline]
    fn le(&self, vec2: &Vector2) -> bool {
        if self.x == vec2.x {
            self.y <= vec2.y
        } else {
            self.x < vec2.x
        }
    }
    // @godot-symbol: Vector2::operator>=(const Vector2 &) const
    #[inline]
    fn ge(&self, vec2: &Vector2) -> bool {
        if self.x == vec2.x {
            self.y >= vec2.y
        } else {
            self.x > vec2.x
        }
    }
}

/// `operator*(float p_scalar, const Vector2 &p_vec)`: `p_vec * p_scalar`.
impl Mul<Vector2> for f32 {
    type Output = Vector2;
    // @godot-symbol: operator*(float, const Vector2 &)
    #[inline]
    fn mul(self, vec: Vector2) -> Vector2 {
        vec * self as real_t
    }
}

/// `operator*(double p_scalar, const Vector2 &p_vec)`: `p_vec * p_scalar`, the scalar
/// converted to `real_t` (rounded to nearest in single precision).
impl Mul<Vector2> for f64 {
    type Output = Vector2;
    // @godot-symbol: operator*(double, const Vector2 &)
    #[inline]
    fn mul(self, vec: Vector2) -> Vector2 {
        vec * self as real_t
    }
}

/// `operator*(int32_t p_scalar, const Vector2 &p_vec)`: `p_vec * p_scalar`, the scalar
/// converted to `real_t`.
impl Mul<Vector2> for i32 {
    type Output = Vector2;
    // @godot-symbol: operator*(int32_t, const Vector2 &)
    #[inline]
    fn mul(self, vec: Vector2) -> Vector2 {
        vec * self as real_t
    }
}

/// `operator*(int64_t p_scalar, const Vector2 &p_vec)`: `p_vec * p_scalar`, the scalar
/// converted to `real_t`.
impl Mul<Vector2> for i64 {
    type Output = Vector2;
    // @godot-symbol: operator*(int64_t, const Vector2 &)
    #[inline]
    fn mul(self, vec: Vector2) -> Vector2 {
        vec * self as real_t
    }
}

// SAFETY: all-zero bytes are `Vector2(0, 0)`, the default value.
// @godot-symbol: is_zero_constructible<Vector2>
unsafe impl is_zero_constructible for Vector2 {
    const VALUE: bool = true;
}

crate::hash_map_hasher_default_self!(Vector2);

/// `HashMapComparatorDefault<T, std::enable_if_t<has_is_same_method_v<T>>>` for `Vector2`:
/// `p_lhs.is_same(p_rhs)` (written out: `is_same` takes its `Copy` argument by value).
impl crate::templates::hashfuncs::HashMapComparatorDefaultImpl for Vector2 {
    #[inline(always)]
    fn compare(lhs: &Self, rhs: &Self) -> bool {
        lhs.is_same(*rhs)
    }
}
