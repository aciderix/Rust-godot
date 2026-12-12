//! Port of `core/math/vector2i.{h,cpp}`: `Vector2i`, the 2D vector of `int32_t`.
//!
//! - Layout: `#[repr(C)]` `{ x, y }` (ABI: Variant, GDExtension, ADR-0010). The C++ union
//!   aliases `width` / `height` are the accessors [`Vector2i::width`] / [`Vector2i::width_mut`]
//!   (same storage as `x` / `y`).
//! - `+ - *` and unary `-` wrap on overflow like the C++ builds (UB in C++, ADR-0016 §1);
//!   `/` and `%` go through `Math::division_no_overflow` / `Math::modulo_no_overflow` like
//!   the C++ (`MIN / -1` wraps, `MIN % -1` is 0). Division by zero is not guarded by the
//!   C++ (SIGFPE); Variant's operators reject it before, so the Rust panics (ADR-0016 §3).
//! - `float` / `double` → `int32_t` conversions (`snapped`, `operator*(float, …)`) give the
//!   value of the reference build, measured by the oracle (ADR-0006, ADR-0016 §4).
//! - The C++ overloads `operator*(int32_t/int64_t/float/double, const Vector2i &)` are
//!   `Mul<Vector2i>` for `i32`, `i64`, `f32`, `f64`: they call `operator*(int32_t)` after
//!   the implicit conversion of the scalar to `int32_t`, as overload resolution selects.
//! - `self` and `const Vector2i &` parameters are passed by value (`Copy`, 8 bytes): by
//!   value, `min` / `max` / `clamp` take precedence over those of `Ord`.
//! - `HashMapHasherDefault` hashes a `Vector2i` with `hash()`, `HashMapComparatorDefault`
//!   compares it with `==` (no `is_same` method), as the C++ specializations select.
// @godot-unit: core/math/vector2i

use crate::error::error_macros::{
    _err_flush_stdout, _err_print_error, DEV_ENABLED, ErrorHandlerType, GENERATE_TRAP,
};
use crate::math::Math;
use crate::math::math_defs::real_t;
use crate::math::math_funcs::_cpp_trunc_to_i32;
use crate::math::vector2::Vector2;
use crate::string::ustring::{String, itos};
use crate::templates::hashfuncs::{HASH_MURMUR3_SEED, hash_fmix32, hash_murmur3_one_32};
use crate::typedefs::{CLAMP, MAX, MIN, SIGN, is_zero_constructible, unlikely};
use core::cmp::Ordering;
use core::ops::{
    Add, AddAssign, Div, DivAssign, Index, IndexMut, Mul, MulAssign, Neg, Rem, RemAssign, Sub,
    SubAssign,
};

/// `struct Vector2i`.
// @godot-symbol: Vector2i
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq)]
pub struct Vector2i {
    // @godot-symbol: Vector2i::x
    pub x: i32,
    // @godot-symbol: Vector2i::y
    pub y: i32,
}

/// `enum Vector2i::Axis` (unscoped: a `#[repr(transparent)]` newtype over its underlying
/// type `unsigned int`, measured by the oracle; ADR-0005 names).
// @godot-symbol: Vector2i::Axis
#[allow(non_camel_case_types)]
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Vector2i_Axis(pub u32);

impl Vector2i_Axis {
    // @godot-symbol: Vector2i::Axis::AXIS_X
    pub const AxisX: Vector2i_Axis = Vector2i_Axis(0);
    // @godot-symbol: Vector2i::Axis::AXIS_Y
    pub const AxisY: Vector2i_Axis = Vector2i_Axis(1);
}

crate::hash_map_hasher_default_enum!(Vector2i_Axis => u32, |axis| axis.0);
crate::hash_map_comparator_default_eq!(Vector2i_Axis);

/// `typedef Vector2i Size2i`.
// @godot-symbol: Size2i
pub type Size2i = Vector2i;
/// `typedef Vector2i Point2i`.
// @godot-symbol: Point2i
pub type Point2i = Vector2i;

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

impl Vector2i {
    // @godot-symbol: Vector2i::LEFT
    pub const LEFT: Vector2i = Vector2i::new(-1, 0);
    // @godot-symbol: Vector2i::RIGHT
    pub const RIGHT: Vector2i = Vector2i::new(1, 0);
    // @godot-symbol: Vector2i::UP
    pub const UP: Vector2i = Vector2i::new(0, -1);
    // @godot-symbol: Vector2i::DOWN
    pub const DOWN: Vector2i = Vector2i::new(0, 1);

    // @godot-symbol: Vector2i::AXIS_COUNT
    pub const AXIS_COUNT: i32 = 2;

    /// `Vector2i(int32_t p_x, int32_t p_y)`.
    // @godot-symbol: Vector2i::Vector2i(int32_t, int32_t)
    #[inline(always)]
    pub const fn new(x: i32, y: i32) -> Self {
        Vector2i { x, y }
    }

    /// `width`: the union alias of `x`.
    // @godot-symbol: Vector2i::width
    #[inline(always)]
    pub const fn width(self) -> i32 {
        self.x
    }
    /// `width` as an lvalue (`x`).
    #[inline(always)]
    pub fn width_mut(&mut self) -> &mut i32 {
        &mut self.x
    }
    /// `height`: the union alias of `y`.
    // @godot-symbol: Vector2i::height
    #[inline(always)]
    pub const fn height(self) -> i32 {
        self.y
    }
    /// `height` as an lvalue (`y`).
    #[inline(always)]
    pub fn height_mut(&mut self) -> &mut i32 {
        &mut self.y
    }

    /// `x < y ? AXIS_X : AXIS_Y`.
    // @godot-symbol: Vector2i::min_axis_index() const
    #[inline(always)]
    pub fn min_axis_index(self) -> Vector2i_Axis {
        if self.x < self.y {
            Vector2i_Axis::AxisX
        } else {
            Vector2i_Axis::AxisY
        }
    }

    /// `x < y ? AXIS_Y : AXIS_X`.
    // @godot-symbol: Vector2i::max_axis_index() const
    #[inline(always)]
    pub fn max_axis_index(self) -> Vector2i_Axis {
        if self.x < self.y {
            Vector2i_Axis::AxisY
        } else {
            Vector2i_Axis::AxisX
        }
    }

    // @godot-symbol: Vector2i::min(const Vector2i &) const
    #[inline]
    pub fn min(self, vector2i: Vector2i) -> Vector2i {
        Vector2i::new(MIN(self.x, vector2i.x), MIN(self.y, vector2i.y))
    }

    // @godot-symbol: Vector2i::mini(int32_t) const
    #[inline]
    pub fn mini(self, scalar: i32) -> Vector2i {
        Vector2i::new(MIN(self.x, scalar), MIN(self.y, scalar))
    }

    // @godot-symbol: Vector2i::max(const Vector2i &) const
    #[inline]
    pub fn max(self, vector2i: Vector2i) -> Vector2i {
        Vector2i::new(MAX(self.x, vector2i.x), MAX(self.y, vector2i.y))
    }

    // @godot-symbol: Vector2i::maxi(int32_t) const
    #[inline]
    pub fn maxi(self, scalar: i32) -> Vector2i {
        Vector2i::new(MAX(self.x, scalar), MAX(self.y, scalar))
    }

    /// `(p_to - *this).length()` (the subtraction wraps).
    // @godot-symbol: Vector2i::distance_to(const Vector2i &) const
    #[inline]
    pub fn distance_to(self, to: Vector2i) -> f64 {
        (to - self).length()
    }

    /// `(p_to - *this).length_squared()` (the subtraction wraps).
    // @godot-symbol: Vector2i::distance_squared_to(const Vector2i &) const
    #[inline]
    pub fn distance_squared_to(self, to: Vector2i) -> i64 {
        (to - self).length_squared()
    }

    /// `x * (int64_t)x + y * (int64_t)y`: the sum overflows only for `(INT32_MIN, INT32_MIN)`
    /// and wraps like the C++ build (ADR-0016 §1).
    // @godot-symbol: Vector2i::length_squared() const
    #[inline]
    pub fn length_squared(self) -> i64 {
        (self.x as i64 * self.x as i64).wrapping_add(self.y as i64 * self.y as i64)
    }

    /// `Math::sqrt((double)length_squared())`.
    // @godot-symbol: Vector2i::length() const
    #[inline]
    pub fn length(self) -> f64 {
        Math::sqrt(self.length_squared() as f64)
    }

    /// `width / (real_t)height`.
    // @godot-symbol: Vector2i::aspect() const
    #[inline]
    pub fn aspect(self) -> real_t {
        self.width() as real_t / self.height() as real_t
    }

    // @godot-symbol: Vector2i::sign() const
    #[inline]
    pub fn sign(self) -> Vector2i {
        Vector2i::new(SIGN(self.x), SIGN(self.y))
    }

    /// `Math::abs` of each component (`abs(INT32_MIN)` wraps to `INT32_MIN`).
    // @godot-symbol: Vector2i::abs() const
    #[inline]
    pub fn abs(self) -> Vector2i {
        Vector2i::new(Math::abs(self.x), Math::abs(self.y))
    }

    // @godot-symbol: Vector2i::clamp(const Vector2i &, const Vector2i &) const
    pub fn clamp(self, min: Vector2i, max: Vector2i) -> Vector2i {
        Vector2i::new(CLAMP(self.x, min.x, max.x), CLAMP(self.y, min.y, max.y))
    }

    // @godot-symbol: Vector2i::clampi(int32_t, int32_t) const
    pub fn clampi(self, min: i32, max: i32) -> Vector2i {
        Vector2i::new(CLAMP(self.x, min, max), CLAMP(self.y, min, max))
    }

    /// `Math::snapped(double, double)` (the only overload) of each component, converted back
    /// to `int32_t` by the constructor: out of range gives the reference build's value.
    // @godot-symbol: Vector2i::snapped(const Vector2i &) const
    pub fn snapped(self, step: Vector2i) -> Vector2i {
        Vector2i::new(
            _cpp_trunc_to_i32(Math::snapped(self.x as f64, step.x as f64)),
            _cpp_trunc_to_i32(Math::snapped(self.y as f64, step.y as f64)),
        )
    }

    /// As [`Vector2i::snapped`] with the same step for both components.
    // @godot-symbol: Vector2i::snappedi(int32_t) const
    pub fn snappedi(self, step: i32) -> Vector2i {
        Vector2i::new(
            _cpp_trunc_to_i32(Math::snapped(self.x as f64, step as f64)),
            _cpp_trunc_to_i32(Math::snapped(self.y as f64, step as f64)),
        )
    }

    /// `hash_murmur3_one_32` of `x` (default seed) then `y`, finalized by `hash_fmix32`.
    // @godot-symbol: Vector2i::hash() const
    #[inline]
    pub fn hash(&self) -> u32 {
        let h = hash_murmur3_one_32(self.x as u32, HASH_MURMUR3_SEED);
        let h = hash_murmur3_one_32(self.y as u32, h);
        hash_fmix32(h)
    }
}

/// `Vector2i()`: `(0, 0)`.
impl Default for Vector2i {
    // @godot-symbol: Vector2i::Vector2i()
    #[inline(always)]
    fn default() -> Self {
        Vector2i { x: 0, y: 0 }
    }
}

/// `operator String() const`: `"(" + itos(x) + ", " + itos(y) + ")"` (covered symbols of
/// `core/string/ustring`, a unit that is not finished: ADR-0029).
impl From<Vector2i> for String {
    // @godot-symbol: Vector2i::operator String() const
    fn from(v: Vector2i) -> String {
        &(&(&(c"(" + &itos(v.x as i64)) + c", ") + &itos(v.y as i64)) + c")"
    }
}

/// `operator Vector2() const`: `Vector2((int32_t)x, (int32_t)y)` (`int32_t` → `real_t`,
/// rounded to nearest in single precision).
impl From<Vector2i> for Vector2 {
    // @godot-symbol: Vector2i::operator Vector2() const
    #[inline]
    fn from(v: Vector2i) -> Vector2 {
        Vector2::new(v.x as real_t, v.y as real_t)
    }
}

impl Index<i32> for Vector2i {
    type Output = i32;
    // @godot-symbol: Vector2i::operator[](int) const
    #[inline]
    fn index(&self, axis: i32) -> &i32 {
        dev_assert_axis(axis);
        match axis {
            0 => &self.x,
            1 => &self.y,
            _ => axis_out_of_bounds(axis),
        }
    }
}

impl IndexMut<i32> for Vector2i {
    // @godot-symbol: Vector2i::operator[](int)
    #[inline]
    fn index_mut(&mut self, axis: i32) -> &mut i32 {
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

/// `v[Vector2i::AXIS_Y]`: the C++ enum converts implicitly to the `int` parameter.
impl Index<Vector2i_Axis> for Vector2i {
    type Output = i32;
    #[inline]
    fn index(&self, axis: Vector2i_Axis) -> &i32 {
        &self[axis.0 as i32]
    }
}

impl IndexMut<Vector2i_Axis> for Vector2i {
    #[inline]
    fn index_mut(&mut self, axis: Vector2i_Axis) -> &mut i32 {
        &mut self[axis.0 as i32]
    }
}

impl Add for Vector2i {
    type Output = Vector2i;
    // @godot-symbol: Vector2i::operator+(const Vector2i &) const
    #[inline]
    fn add(self, v: Vector2i) -> Vector2i {
        Vector2i::new(self.x.wrapping_add(v.x), self.y.wrapping_add(v.y))
    }
}

impl AddAssign for Vector2i {
    // @godot-symbol: Vector2i::operator+=(const Vector2i &)
    #[inline]
    fn add_assign(&mut self, v: Vector2i) {
        self.x = self.x.wrapping_add(v.x);
        self.y = self.y.wrapping_add(v.y);
    }
}

impl Sub for Vector2i {
    type Output = Vector2i;
    // @godot-symbol: Vector2i::operator-(const Vector2i &) const
    #[inline]
    fn sub(self, v: Vector2i) -> Vector2i {
        Vector2i::new(self.x.wrapping_sub(v.x), self.y.wrapping_sub(v.y))
    }
}

impl SubAssign for Vector2i {
    // @godot-symbol: Vector2i::operator-=(const Vector2i &)
    #[inline]
    fn sub_assign(&mut self, v: Vector2i) {
        self.x = self.x.wrapping_sub(v.x);
        self.y = self.y.wrapping_sub(v.y);
    }
}

impl Mul for Vector2i {
    type Output = Vector2i;
    // @godot-symbol: Vector2i::operator*(const Vector2i &) const
    #[inline]
    fn mul(self, v1: Vector2i) -> Vector2i {
        Vector2i::new(self.x.wrapping_mul(v1.x), self.y.wrapping_mul(v1.y))
    }
}

impl Mul<i32> for Vector2i {
    type Output = Vector2i;
    // @godot-symbol: Vector2i::operator*(int32_t) const
    #[inline]
    fn mul(self, rvalue: i32) -> Vector2i {
        Vector2i::new(self.x.wrapping_mul(rvalue), self.y.wrapping_mul(rvalue))
    }
}

impl MulAssign<i32> for Vector2i {
    // @godot-symbol: Vector2i::operator*=(int32_t)
    #[inline]
    fn mul_assign(&mut self, rvalue: i32) {
        self.x = self.x.wrapping_mul(rvalue);
        self.y = self.y.wrapping_mul(rvalue);
    }
}

impl Div for Vector2i {
    type Output = Vector2i;
    // @godot-symbol: Vector2i::operator/(const Vector2i &) const
    #[inline]
    fn div(self, v1: Vector2i) -> Vector2i {
        Vector2i::new(
            Math::division_no_overflow(self.x, v1.x),
            Math::division_no_overflow(self.y, v1.y),
        )
    }
}

impl Div<i32> for Vector2i {
    type Output = Vector2i;
    // @godot-symbol: Vector2i::operator/(int32_t) const
    #[inline]
    fn div(self, rvalue: i32) -> Vector2i {
        Vector2i::new(
            Math::division_no_overflow(self.x, rvalue),
            Math::division_no_overflow(self.y, rvalue),
        )
    }
}

impl DivAssign<i32> for Vector2i {
    // @godot-symbol: Vector2i::operator/=(int32_t)
    #[inline]
    fn div_assign(&mut self, rvalue: i32) {
        self.x = Math::division_no_overflow(self.x, rvalue);
        self.y = Math::division_no_overflow(self.y, rvalue);
    }
}

impl Rem for Vector2i {
    type Output = Vector2i;
    // @godot-symbol: Vector2i::operator%(const Vector2i &) const
    #[inline]
    fn rem(self, v1: Vector2i) -> Vector2i {
        Vector2i::new(
            Math::modulo_no_overflow(self.x, v1.x),
            Math::modulo_no_overflow(self.y, v1.y),
        )
    }
}

impl Rem<i32> for Vector2i {
    type Output = Vector2i;
    // @godot-symbol: Vector2i::operator%(int32_t) const
    #[inline]
    fn rem(self, rvalue: i32) -> Vector2i {
        Vector2i::new(
            Math::modulo_no_overflow(self.x, rvalue),
            Math::modulo_no_overflow(self.y, rvalue),
        )
    }
}

impl RemAssign<i32> for Vector2i {
    // @godot-symbol: Vector2i::operator%=(int32_t)
    #[inline]
    fn rem_assign(&mut self, rvalue: i32) {
        self.x = Math::modulo_no_overflow(self.x, rvalue);
        self.y = Math::modulo_no_overflow(self.y, rvalue);
    }
}

impl Neg for Vector2i {
    type Output = Vector2i;
    // @godot-symbol: Vector2i::operator-() const
    #[inline]
    fn neg(self) -> Vector2i {
        Vector2i::new(self.x.wrapping_neg(), self.y.wrapping_neg())
    }
}

impl PartialEq for Vector2i {
    // @godot-symbol: Vector2i::operator==(const Vector2i &) const
    #[inline]
    fn eq(&self, vec2: &Vector2i) -> bool {
        self.x == vec2.x && self.y == vec2.y
    }
    // @godot-symbol: Vector2i::operator!=(const Vector2i &) const
    #[allow(clippy::partialeq_ne_impl)]
    #[inline]
    fn ne(&self, vec2: &Vector2i) -> bool {
        self.x != vec2.x || self.y != vec2.y
    }
}

/// Lexicographic order, `x` then `y` (the C++ relational operators).
impl Ord for Vector2i {
    #[inline]
    fn cmp(&self, other: &Vector2i) -> Ordering {
        if self.x == other.x {
            self.y.cmp(&other.y)
        } else {
            self.x.cmp(&other.x)
        }
    }
}

impl PartialOrd for Vector2i {
    #[inline]
    fn partial_cmp(&self, other: &Vector2i) -> Option<Ordering> {
        Some(self.cmp(other))
    }
    // @godot-symbol: Vector2i::operator<(const Vector2i &) const
    #[inline]
    fn lt(&self, vec2: &Vector2i) -> bool {
        if self.x == vec2.x {
            self.y < vec2.y
        } else {
            self.x < vec2.x
        }
    }
    // @godot-symbol: Vector2i::operator>(const Vector2i &) const
    #[inline]
    fn gt(&self, vec2: &Vector2i) -> bool {
        if self.x == vec2.x {
            self.y > vec2.y
        } else {
            self.x > vec2.x
        }
    }
    // @godot-symbol: Vector2i::operator<=(const Vector2i &) const
    #[inline]
    fn le(&self, vec2: &Vector2i) -> bool {
        if self.x == vec2.x {
            self.y <= vec2.y
        } else {
            self.x < vec2.x
        }
    }
    // @godot-symbol: Vector2i::operator>=(const Vector2i &) const
    #[inline]
    fn ge(&self, vec2: &Vector2i) -> bool {
        if self.x == vec2.x {
            self.y >= vec2.y
        } else {
            self.x > vec2.x
        }
    }
}

/// `operator*(int32_t p_scalar, const Vector2i &p_vector)`: `p_vector * p_scalar`.
impl Mul<Vector2i> for i32 {
    type Output = Vector2i;
    // @godot-symbol: operator*(int32_t, const Vector2i &)
    #[inline]
    fn mul(self, vector: Vector2i) -> Vector2i {
        vector * self
    }
}

/// `operator*(int64_t p_scalar, const Vector2i &p_vector)`: `p_vector * p_scalar` calls
/// `operator*(int32_t)`, the scalar narrowed modulo 2^32.
impl Mul<Vector2i> for i64 {
    type Output = Vector2i;
    // @godot-symbol: operator*(int64_t, const Vector2i &)
    #[inline]
    fn mul(self, vector: Vector2i) -> Vector2i {
        vector * (self as i32)
    }
}

/// `operator*(float p_scalar, const Vector2i &p_vector)`: `p_vector * p_scalar` calls
/// `operator*(int32_t)`, the scalar truncated to `int32_t` (out of range and NaN: the
/// reference build's value).
impl Mul<Vector2i> for f32 {
    type Output = Vector2i;
    // @godot-symbol: operator*(float, const Vector2i &)
    #[inline]
    fn mul(self, vector: Vector2i) -> Vector2i {
        vector * _cpp_trunc_to_i32(self as f64)
    }
}

/// `operator*(double p_scalar, const Vector2i &p_vector)`: as for `float`.
impl Mul<Vector2i> for f64 {
    type Output = Vector2i;
    // @godot-symbol: operator*(double, const Vector2i &)
    #[inline]
    fn mul(self, vector: Vector2i) -> Vector2i {
        vector * _cpp_trunc_to_i32(self)
    }
}

// SAFETY: all-zero bytes are `Vector2i(0, 0)`, the default value.
// @godot-symbol: is_zero_constructible<Vector2i>
unsafe impl is_zero_constructible for Vector2i {
    const VALUE: bool = true;
}

crate::hash_map_hasher_default_self!(Vector2i);
crate::hash_map_comparator_default_eq!(Vector2i);
