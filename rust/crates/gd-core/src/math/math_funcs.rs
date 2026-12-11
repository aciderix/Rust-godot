//! Port of `core/math/math_funcs.h` / `math_funcs.cpp` (`namespace Math`, scalar part).
//!
//! C++ overload pairs `(double)` / `(float)` are ONE generic Rust function over
//! [`MathReal`] (implemented for `f64` and `f32`): the bodies are identical in C++ except
//! for literal casts (`(float)PI`, `2.0f`), which [`MathReal::_c`] reproduces exactly
//! (`(float)x` = `x as f32`, round-to-nearest, like the C++ conversion). Monomorphisation
//! gives the same IEEE operations, in the same order, as each C++ overload (ADR-0006).
//!
//! Transcendental functions call the platform libm through FFI, like `std::sin` & co. in
//! C++ — never Rust's own implementations (`f64::asinh`, `acosh`, `atanh` are NOT libm).
//! Correctly-rounded operations (`sqrt`, `floor`, `ceil`, `round`, `fmod`, `rint`) use the
//! Rust primitives, which are exact by definition.
//!
//! Integer arithmetic that is undefined behaviour in C++ (signed overflow, `MIN / -1`)
//! follows ADR-0016 (two's complement wrapping, as compiled C++ behaves).
// @godot-unit: core/math/math_funcs

use crate::math::math_defs::CMP_EPSILON;
use crate::math::math_defs::Math::{INF, PI, TAU};
use crate::math::random_pcg::RandomPCG;
use crate::typedefs::{CLAMP, SIGN, SignValue, likely, unlikely};
use core::fmt::Debug;
use core::ops::{Add, AddAssign, Div, Mul, Neg, Rem, Sub, SubAssign};

#[allow(non_camel_case_types)]
mod libm {
    // The C library math functions `std::sin` & co. resolve to (glibc libm on Linux,
    // the UCRT on Windows, libSystem on macOS) — same as the C++ engine.
    unsafe extern "C" {
        pub safe fn sin(x: f64) -> f64;
        pub safe fn sinf(x: f32) -> f32;
        pub safe fn cos(x: f64) -> f64;
        pub safe fn cosf(x: f32) -> f32;
        pub safe fn tan(x: f64) -> f64;
        pub safe fn tanf(x: f32) -> f32;
        pub safe fn sinh(x: f64) -> f64;
        pub safe fn sinhf(x: f32) -> f32;
        pub safe fn cosh(x: f64) -> f64;
        pub safe fn coshf(x: f32) -> f32;
        pub safe fn tanh(x: f64) -> f64;
        pub safe fn tanhf(x: f32) -> f32;
        pub safe fn asin(x: f64) -> f64;
        pub safe fn asinf(x: f32) -> f32;
        pub safe fn acos(x: f64) -> f64;
        pub safe fn acosf(x: f32) -> f32;
        pub safe fn atan(x: f64) -> f64;
        pub safe fn atanf(x: f32) -> f32;
        pub safe fn atan2(y: f64, x: f64) -> f64;
        pub safe fn atan2f(y: f32, x: f32) -> f32;
        pub safe fn asinh(x: f64) -> f64;
        pub safe fn asinhf(x: f32) -> f32;
        pub safe fn acosh(x: f64) -> f64;
        pub safe fn acoshf(x: f32) -> f32;
        pub safe fn atanh(x: f64) -> f64;
        pub safe fn atanhf(x: f32) -> f32;
        pub safe fn pow(x: f64, y: f64) -> f64;
        pub safe fn powf(x: f32, y: f32) -> f32;
        pub safe fn log(x: f64) -> f64;
        pub safe fn logf(x: f32) -> f32;
        pub safe fn log1p(x: f64) -> f64;
        pub safe fn log1pf(x: f32) -> f32;
        pub safe fn log2(x: f64) -> f64;
        pub safe fn log2f(x: f32) -> f32;
        pub safe fn exp(x: f64) -> f64;
        pub safe fn expf(x: f32) -> f32;
        pub fn modf(x: f64, iptr: *mut f64) -> f64;
        pub fn modff(x: f32, iptr: *mut f32) -> f32;
    }
}

/// `(int32_t)p_x` for an `x` of type `double`/`float`, as compiled on the target
/// (C++ UB outside the `int` range, ADR-0006/0016): x86/x86_64 `cvttsd2si`/`cvttss2si`
/// give the "integer indefinite" value `INT32_MIN` for NaN and out-of-range values;
/// AArch64 `fcvtzs` saturates and maps NaN to 0, which is Rust's `as`.
#[doc(hidden)]
#[inline(always)]
pub fn _cpp_trunc_to_i32(x: f64) -> i32 {
    if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
        // In range iff -2^31 - 1 < x < 2^31 (truncation toward zero).
        if x > -2147483649.0 && x < 2147483648.0 {
            x as i32
        } else {
            i32::MIN
        }
    } else {
        x as i32
    }
}

/// `abs` overloads (`double`, `float`, `int8_t` … `int64_t`).
pub trait MathAbs: Copy {
    #[doc(hidden)]
    fn _abs(self) -> Self;
}

macro_rules! impl_abs_float {
    ($($t:ty),*) => { $(
        impl MathAbs for $t {
            #[inline(always)]
            fn _abs(self) -> Self {
                // `p_value == 0 ? 0.0 : (p_value < 0 ? -p_value : p_value)`:
                // -0.0 -> +0.0; NaN keeps its sign bit.
                if self == 0.0 { 0.0 } else if self < 0.0 { -self } else { self }
            }
        }
    )* };
}
impl_abs_float!(f64, f32);

macro_rules! impl_abs_int {
    ($($t:ty),*) => { $(
        impl MathAbs for $t {
            #[inline(always)]
            fn _abs(self) -> Self {
                // `p_value > 0 ? p_value : -p_value`; -MIN wraps to MIN (int8/int16:
                // computed in int then narrowed; int32/int64: UB, wraps — ADR-0016).
                if self > 0 { self } else { self.wrapping_neg() }
            }
        }
    )* };
}
impl_abs_int!(i8, i16, i32, i64);

/// `double` / `float`: the scalar types of the C++ overload pairs.
pub trait MathReal:
    MathAbs
    + SignValue
    + Debug
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Rem<Output = Self>
    + Neg<Output = Self>
    + AddAssign
    + SubAssign
{
    /// `(T)v`: a `double` constant converted like the C++ literal/cast (`(float)PI`, `2.0f`).
    #[doc(hidden)]
    fn _c(v: f64) -> Self;
    #[doc(hidden)]
    fn _sin(self) -> Self;
    #[doc(hidden)]
    fn _cos(self) -> Self;
    #[doc(hidden)]
    fn _tan(self) -> Self;
    #[doc(hidden)]
    fn _sinh(self) -> Self;
    #[doc(hidden)]
    fn _cosh(self) -> Self;
    #[doc(hidden)]
    fn _tanh(self) -> Self;
    #[doc(hidden)]
    fn _asin(self) -> Self;
    #[doc(hidden)]
    fn _acos(self) -> Self;
    #[doc(hidden)]
    fn _atan(self) -> Self;
    #[doc(hidden)]
    fn _atan2(self, x: Self) -> Self;
    #[doc(hidden)]
    fn _asinh(self) -> Self;
    #[doc(hidden)]
    fn _acosh(self) -> Self;
    #[doc(hidden)]
    fn _atanh(self) -> Self;
    #[doc(hidden)]
    fn _sqrt(self) -> Self;
    #[doc(hidden)]
    fn _modf(self, y: &mut Self) -> Self;
    #[doc(hidden)]
    fn _floor(self) -> Self;
    #[doc(hidden)]
    fn _ceil(self) -> Self;
    #[doc(hidden)]
    fn _round(self) -> Self;
    #[doc(hidden)]
    fn _pow(self, y: Self) -> Self;
    #[doc(hidden)]
    fn _log(self) -> Self;
    #[doc(hidden)]
    fn _log1p(self) -> Self;
    #[doc(hidden)]
    fn _log2(self) -> Self;
    #[doc(hidden)]
    fn _exp(self) -> Self;
}

macro_rules! impl_math_real {
    ($t:ty, $sin:ident, $cos:ident, $tan:ident, $sinh:ident, $cosh:ident, $tanh:ident,
     $asin:ident, $acos:ident, $atan:ident, $atan2:ident, $asinh:ident, $acosh:ident,
     $atanh:ident, $modf:ident, $pow:ident, $log:ident, $log1p:ident, $log2:ident, $exp:ident) => {
        impl MathReal for $t {
            #[inline(always)]
            fn _c(v: f64) -> Self {
                v as $t
            }
            #[inline(always)]
            fn _sin(self) -> Self {
                libm::$sin(self)
            }
            #[inline(always)]
            fn _cos(self) -> Self {
                libm::$cos(self)
            }
            #[inline(always)]
            fn _tan(self) -> Self {
                libm::$tan(self)
            }
            #[inline(always)]
            fn _sinh(self) -> Self {
                libm::$sinh(self)
            }
            #[inline(always)]
            fn _cosh(self) -> Self {
                libm::$cosh(self)
            }
            #[inline(always)]
            fn _tanh(self) -> Self {
                libm::$tanh(self)
            }
            #[inline(always)]
            fn _asin(self) -> Self {
                libm::$asin(self)
            }
            #[inline(always)]
            fn _acos(self) -> Self {
                libm::$acos(self)
            }
            #[inline(always)]
            fn _atan(self) -> Self {
                libm::$atan(self)
            }
            #[inline(always)]
            fn _atan2(self, x: Self) -> Self {
                libm::$atan2(self, x)
            }
            #[inline(always)]
            fn _asinh(self) -> Self {
                libm::$asinh(self)
            }
            #[inline(always)]
            fn _acosh(self) -> Self {
                libm::$acosh(self)
            }
            #[inline(always)]
            fn _atanh(self) -> Self {
                libm::$atanh(self)
            }
            #[inline(always)]
            fn _sqrt(self) -> Self {
                self.sqrt() // IEEE correctly rounded (sqrtsd/sqrtss), as std::sqrt
            }
            #[inline(always)]
            fn _modf(self, y: &mut Self) -> Self {
                // SAFETY: `y` is a valid, exclusive pointer for the call.
                unsafe { libm::$modf(self, y) }
            }
            #[inline(always)]
            fn _floor(self) -> Self {
                self.floor()
            }
            #[inline(always)]
            fn _ceil(self) -> Self {
                self.ceil()
            }
            #[inline(always)]
            fn _round(self) -> Self {
                self.round() // half away from zero, as std::round
            }
            #[inline(always)]
            fn _pow(self, y: Self) -> Self {
                libm::$pow(self, y)
            }
            #[inline(always)]
            fn _log(self) -> Self {
                libm::$log(self)
            }
            #[inline(always)]
            fn _log1p(self) -> Self {
                libm::$log1p(self)
            }
            #[inline(always)]
            fn _log2(self) -> Self {
                libm::$log2(self)
            }
            #[inline(always)]
            fn _exp(self) -> Self {
                libm::$exp(self)
            }
        }
    };
}
impl_math_real!(
    f64, sin, cos, tan, sinh, cosh, tanh, asin, acos, atan, atan2, asinh, acosh, atanh, modf, pow,
    log, log1p, log2, exp
);
impl_math_real!(
    f32, sinf, cosf, tanf, sinhf, coshf, tanhf, asinf, acosf, atanf, atan2f, asinhf, acoshf,
    atanhf, modff, powf, logf, log1pf, log2f, expf
);

#[inline(always)]
fn c<T: MathReal>(v: f64) -> T {
    T::_c(v)
}

// --- libm wrappers ----------------------------------------------------------------

// @godot-symbol: Math::sin(double)
// @godot-symbol: Math::sin(float)
#[inline(always)]
pub fn sin<T: MathReal>(x: T) -> T {
    x._sin()
}
// @godot-symbol: Math::cos(double)
// @godot-symbol: Math::cos(float)
#[inline(always)]
pub fn cos<T: MathReal>(x: T) -> T {
    x._cos()
}
// @godot-symbol: Math::tan(double)
// @godot-symbol: Math::tan(float)
#[inline(always)]
pub fn tan<T: MathReal>(x: T) -> T {
    x._tan()
}
// @godot-symbol: Math::sinh(double)
// @godot-symbol: Math::sinh(float)
#[inline(always)]
pub fn sinh<T: MathReal>(x: T) -> T {
    x._sinh()
}
/// `p_x == 0 ? 1 : sin(p_x) / p_x`.
// @godot-symbol: Math::sinc(double)
// @godot-symbol: Math::sinc(float)
#[inline(always)]
pub fn sinc<T: MathReal>(x: T) -> T {
    if x == c(0.0) { c(1.0) } else { sin(x) / x }
}
/// `sinc(PI * p_x)` (`(float)PI` for float).
// @godot-symbol: Math::sincn(double)
// @godot-symbol: Math::sincn(float)
#[inline(always)]
pub fn sincn<T: MathReal>(x: T) -> T {
    sinc(c::<T>(PI) * x)
}
// @godot-symbol: Math::cosh(double)
// @godot-symbol: Math::cosh(float)
#[inline(always)]
pub fn cosh<T: MathReal>(x: T) -> T {
    x._cosh()
}
// @godot-symbol: Math::tanh(double)
// @godot-symbol: Math::tanh(float)
#[inline(always)]
pub fn tanh<T: MathReal>(x: T) -> T {
    x._tanh()
}
/// Always clamps: `p_x < -1 ? (-PI / 2) : (p_x > 1 ? (PI / 2) : std::asin(p_x))`.
// @godot-symbol: Math::asin(double)
// @godot-symbol: Math::asin(float)
#[inline(always)]
pub fn asin<T: MathReal>(x: T) -> T {
    if x < c(-1.0) {
        -c::<T>(PI) / c(2.0)
    } else if x > c(1.0) {
        c::<T>(PI) / c(2.0)
    } else {
        x._asin()
    }
}
/// Always clamps: `p_x < -1 ? PI : (p_x > 1 ? 0 : std::acos(p_x))`.
// @godot-symbol: Math::acos(double)
// @godot-symbol: Math::acos(float)
#[inline(always)]
pub fn acos<T: MathReal>(x: T) -> T {
    if x < c(-1.0) {
        c(PI)
    } else if x > c(1.0) {
        c(0.0)
    } else {
        x._acos()
    }
}
// @godot-symbol: Math::atan(double)
// @godot-symbol: Math::atan(float)
#[inline(always)]
pub fn atan<T: MathReal>(x: T) -> T {
    x._atan()
}
// @godot-symbol: Math::atan2(double, double)
// @godot-symbol: Math::atan2(float, float)
#[inline(always)]
pub fn atan2<T: MathReal>(y: T, x: T) -> T {
    y._atan2(x)
}
// @godot-symbol: Math::asinh(double)
// @godot-symbol: Math::asinh(float)
#[inline(always)]
pub fn asinh<T: MathReal>(x: T) -> T {
    x._asinh()
}
/// Always clamps: `p_x < 1 ? 0 : std::acosh(p_x)`.
// @godot-symbol: Math::acosh(double)
// @godot-symbol: Math::acosh(float)
#[inline(always)]
pub fn acosh<T: MathReal>(x: T) -> T {
    if x < c(1.0) { c(0.0) } else { x._acosh() }
}
/// Always clamps: `p_x <= -1 ? -INF : (p_x >= 1 ? INF : std::atanh(p_x))`.
// @godot-symbol: Math::atanh(double)
// @godot-symbol: Math::atanh(float)
#[inline(always)]
pub fn atanh<T: MathReal>(x: T) -> T {
    if x <= c(-1.0) {
        c(-INF)
    } else if x >= c(1.0) {
        c(INF)
    } else {
        x._atanh()
    }
}
// @godot-symbol: Math::sqrt(double)
// @godot-symbol: Math::sqrt(float)
#[inline(always)]
pub fn sqrt<T: MathReal>(x: T) -> T {
    x._sqrt()
}
/// `std::fmod` (Rust `%` on floats is exactly C `fmod`).
// @godot-symbol: Math::fmod(double, double)
// @godot-symbol: Math::fmod(float, float)
#[inline(always)]
pub fn fmod<T: MathReal>(x: T, y: T) -> T {
    x % y
}
/// `std::modf(p_x, r_y)`: returns the fractional part, stores the integral part in `y`.
// @godot-symbol: Math::modf(double, double *)
// @godot-symbol: Math::modf(float, float *)
#[inline(always)]
pub fn modf<T: MathReal>(x: T, y: &mut T) -> T {
    x._modf(y)
}
// @godot-symbol: Math::floor(double)
// @godot-symbol: Math::floor(float)
#[inline(always)]
pub fn floor<T: MathReal>(x: T) -> T {
    x._floor()
}
// @godot-symbol: Math::ceil(double)
// @godot-symbol: Math::ceil(float)
#[inline(always)]
pub fn ceil<T: MathReal>(x: T) -> T {
    x._ceil()
}
// @godot-symbol: Math::pow(double, double)
// @godot-symbol: Math::pow(float, float)
#[inline(always)]
pub fn pow<T: MathReal>(x: T, y: T) -> T {
    x._pow(y)
}
// @godot-symbol: Math::log(double)
// @godot-symbol: Math::log(float)
#[inline(always)]
pub fn log<T: MathReal>(x: T) -> T {
    x._log()
}
// @godot-symbol: Math::log1p(double)
// @godot-symbol: Math::log1p(float)
#[inline(always)]
pub fn log1p<T: MathReal>(x: T) -> T {
    x._log1p()
}
// @godot-symbol: Math::log2(double)
// @godot-symbol: Math::log2(float)
#[inline(always)]
pub fn log2<T: MathReal>(x: T) -> T {
    x._log2()
}
// @godot-symbol: Math::exp(double)
// @godot-symbol: Math::exp(float)
#[inline(always)]
pub fn exp<T: MathReal>(x: T) -> T {
    x._exp()
}

// --- classification ----------------------------------------------------------------

/// `abs` for `double`, `float` (`-0.0 → +0.0`) and `int8_t` … `int64_t` (`-MIN == MIN`).
// @godot-symbol: Math::abs(double)
// @godot-symbol: Math::abs(float)
// @godot-symbol: Math::abs(int8_t)
// @godot-symbol: Math::abs(int16_t)
// @godot-symbol: Math::abs(int32_t)
// @godot-symbol: Math::abs(int64_t)
#[inline(always)]
pub fn abs<T: MathAbs>(value: T) -> T {
    value._abs()
}
/// `p_val != p_val`.
// @godot-symbol: Math::is_nan(double)
// @godot-symbol: Math::is_nan(float)
#[inline(always)]
#[allow(clippy::eq_op)]
pub fn is_nan<T: MathReal>(val: T) -> bool {
    val != val
}
/// `abs(p_val) == INF`.
// @godot-symbol: Math::is_inf(double)
// @godot-symbol: Math::is_inf(float)
#[inline(always)]
pub fn is_inf<T: MathReal>(val: T) -> bool {
    abs(val) == c(INF)
}
/// `!is_nan(p_val) && !is_inf(p_val)`.
// @godot-symbol: Math::is_finite(double)
// @godot-symbol: Math::is_finite(float)
#[inline(always)]
pub fn is_finite<T: MathReal>(val: T) -> bool {
    !is_nan(val) && !is_inf(val)
}

// --- integer division helpers --------------------------------------------------------

/// Overloads of `division_round_up`, `division_no_overflow`, `modulo_no_overflow`.
pub trait DivisionInt: Copy {
    #[doc(hidden)]
    fn _division_round_up(num: Self, den: Self) -> Self;
}

macro_rules! impl_division_signed {
    ($($t:ty),*) => { $(
        impl DivisionInt for $t {
            #[inline(always)]
            fn _division_round_up(num: Self, den: Self) -> Self {
                // `int32_t offset = (p_num < 0 && p_den < 0) ? 1 : -1;
                //  return (p_num + p_den + offset) / p_den;` — "assumes (p_num + p_den)
                // doesn't overflow": overflow and MIN / -1 wrap (ADR-0016); a zero
                // denominator is a caller bug (SIGFPE in C++, panic here).
                let offset: $t = if num < 0 && den < 0 { 1 } else { -1 };
                num.wrapping_add(den).wrapping_add(offset).wrapping_div(den)
            }
        }
    )* };
}
impl_division_signed!(i32, i64);

macro_rules! impl_division_unsigned {
    ($($t:ty),*) => { $(
        impl DivisionInt for $t {
            #[inline(always)]
            fn _division_round_up(num: Self, den: Self) -> Self {
                // `(p_num + p_den - 1) / p_den` in unsigned (modular) arithmetic.
                num.wrapping_add(den).wrapping_sub(1) / den
            }
        }
    )* };
}
impl_division_unsigned!(u32, u64);

/// Rounds the quotient up (toward +infinity for same-sign operands).
// @godot-symbol: Math::division_round_up(int32_t, int32_t)
// @godot-symbol: Math::division_round_up(uint32_t, uint32_t)
// @godot-symbol: Math::division_round_up(int64_t, int64_t)
// @godot-symbol: Math::division_round_up(uint64_t, uint64_t)
#[inline(always)]
pub fn division_round_up<T: DivisionInt>(num: T, den: T) -> T {
    T::_division_round_up(num, den)
}

/// Signed integers with `division_no_overflow` / `modulo_no_overflow` overloads.
pub trait NoOverflowInt: Copy {
    #[doc(hidden)]
    fn _division_no_overflow(num: Self, den: Self) -> Self;
    #[doc(hidden)]
    fn _modulo_no_overflow(num: Self, den: Self) -> Self;
}

macro_rules! impl_no_overflow {
    ($($t:ty => $u:ty),*) => { $(
        impl NoOverflowInt for $t {
            #[inline(always)]
            fn _division_no_overflow(num: Self, den: Self) -> Self {
                if unlikely(den == -1) {
                    // `int32_t(-uint32_t(p_num))`
                    return (num as $u).wrapping_neg() as $t;
                }
                num / den
            }
            #[inline(always)]
            fn _modulo_no_overflow(num: Self, den: Self) -> Self {
                if unlikely(den == -1) {
                    return 0;
                }
                num % den
            }
        }
    )* };
}
impl_no_overflow!(i32 => u32, i64 => u64);

/// `p_num / p_den` without the `MIN / -1` overflow (`-MIN` wraps to `MIN`).
// @godot-symbol: Math::division_no_overflow(int32_t, int32_t)
// @godot-symbol: Math::division_no_overflow(int64_t, int64_t)
#[inline(always)]
pub fn division_no_overflow<T: NoOverflowInt>(num: T, den: T) -> T {
    T::_division_no_overflow(num, den)
}
/// `p_num % p_den` without the `MIN % -1` overflow (gives 0).
// @godot-symbol: Math::modulo_no_overflow(int32_t, int32_t)
// @godot-symbol: Math::modulo_no_overflow(int64_t, int64_t)
#[inline(always)]
pub fn modulo_no_overflow<T: NoOverflowInt>(num: T, den: T) -> T {
    T::_modulo_no_overflow(num, den)
}

// --- modulo / angles / interpolation -------------------------------------------------

/// Positive modulo (sign of `p_y`); `+= 0.0` turns `-0.0` into `+0.0`.
// @godot-symbol: Math::fposmod(double, double)
// @godot-symbol: Math::fposmod(float, float)
#[inline(always)]
pub fn fposmod<T: MathReal>(x: T, y: T) -> T {
    let mut value = fmod(x, y);
    if ((value < c(0.0)) && (y > c(0.0))) || ((value > c(0.0)) && (y < c(0.0))) {
        value += y;
    }
    value += c(0.0);
    value
}
/// Positive modulo assuming a positive `p_y`.
// @godot-symbol: Math::fposmodp(double, double)
// @godot-symbol: Math::fposmodp(float, float)
#[inline(always)]
pub fn fposmodp<T: MathReal>(x: T, y: T) -> T {
    let mut value = fmod(x, y);
    if value < c(0.0) {
        value += y;
    }
    value += c(0.0);
    value
}
/// Integer positive modulo. `y == 0` is an error returning 0. `posmod(INT64_MIN, -1)`
/// crashes the C++ engine (SIGFPE); here it returns 0 (ADR-0016 §2).
// @godot-symbol: Math::posmod(int64_t, int64_t)
#[inline]
pub fn posmod(x: i64, y: i64) -> i64 {
    crate::err_fail_cond_v_msg!(
        y == 0 => "p_y == 0",
        0,
        "Division by zero in posmod is undefined. Returning 0 as fallback."
    );
    let mut value = x.wrapping_rem(y);
    if ((value < 0) && (y > 0)) || ((value > 0) && (y < 0)) {
        value += y;
    }
    value
}

/// `p_y * (PI / 180.0)` (`(float)PI / 180.0f` for float).
// @godot-symbol: Math::deg_to_rad(double)
// @godot-symbol: Math::deg_to_rad(float)
#[inline(always)]
pub fn deg_to_rad<T: MathReal>(y: T) -> T {
    y * (c::<T>(PI) / c(180.0))
}
/// `p_y * (180.0 / PI)`.
// @godot-symbol: Math::rad_to_deg(double)
// @godot-symbol: Math::rad_to_deg(float)
#[inline(always)]
pub fn rad_to_deg<T: MathReal>(y: T) -> T {
    y * (c::<T>(180.0) / c(PI))
}

/// `p_from + (p_to - p_from) * p_weight`.
// @godot-symbol: Math::lerp(double, double, double)
// @godot-symbol: Math::lerp(float, float, float)
#[inline(always)]
pub fn lerp<T: MathReal>(from: T, to: T, weight: T) -> T {
    from + (to - from) * weight
}

// @godot-symbol: Math::cubic_interpolate(double, double, double, double, double)
// @godot-symbol: Math::cubic_interpolate(float, float, float, float, float)
#[inline(always)]
pub fn cubic_interpolate<T: MathReal>(from: T, to: T, pre: T, post: T, weight: T) -> T {
    c::<T>(0.5)
        * ((from * c(2.0))
            + (-pre + to) * weight
            + (c::<T>(2.0) * pre - c::<T>(5.0) * from + c::<T>(4.0) * to - post)
                * (weight * weight)
            + (-pre + c::<T>(3.0) * from - c::<T>(3.0) * to + post) * (weight * weight * weight))
}

/// The rotations of `cubic_interpolate_angle[_in_time]` (shortest-path unwrapping).
#[inline(always)]
fn angle_rots<T: MathReal>(from: T, to: T, pre: T, post: T) -> (T, T, T, T) {
    let tau = c::<T>(TAU);
    let from_rot = fmod(from, tau);

    let pre_diff = fmod(pre - from_rot, tau);
    let pre_rot = from_rot + fmod(c::<T>(2.0) * pre_diff, tau) - pre_diff;

    let to_diff = fmod(to - from_rot, tau);
    let to_rot = from_rot + fmod(c::<T>(2.0) * to_diff, tau) - to_diff;

    let post_diff = fmod(post - to_rot, tau);
    let post_rot = to_rot + fmod(c::<T>(2.0) * post_diff, tau) - post_diff;
    (from_rot, to_rot, pre_rot, post_rot)
}

// @godot-symbol: Math::cubic_interpolate_angle(double, double, double, double, double)
// @godot-symbol: Math::cubic_interpolate_angle(float, float, float, float, float)
#[inline(always)]
pub fn cubic_interpolate_angle<T: MathReal>(from: T, to: T, pre: T, post: T, weight: T) -> T {
    let (from_rot, to_rot, pre_rot, post_rot) = angle_rots(from, to, pre, post);
    cubic_interpolate(from_rot, to_rot, pre_rot, post_rot, weight)
}

/// Barry-Goldman method.
// @godot-symbol: Math::cubic_interpolate_in_time(double, double, double, double, double, double, double, double)
// @godot-symbol: Math::cubic_interpolate_in_time(float, float, float, float, float, float, float, float)
#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub fn cubic_interpolate_in_time<T: MathReal>(
    from: T,
    to: T,
    pre: T,
    post: T,
    weight: T,
    to_t: T,
    pre_t: T,
    post_t: T,
) -> T {
    let z = c::<T>(0.0);
    let t = lerp(z, to_t, weight);
    let a1 = lerp(pre, from, if pre_t == z { z } else { (t - pre_t) / -pre_t });
    let a2 = lerp(from, to, if to_t == z { c(0.5) } else { t / to_t });
    let a3 = lerp(
        to,
        post,
        if post_t - to_t == z {
            c(1.0)
        } else {
            (t - to_t) / (post_t - to_t)
        },
    );
    let b1 = lerp(
        a1,
        a2,
        if to_t - pre_t == z {
            z
        } else {
            (t - pre_t) / (to_t - pre_t)
        },
    );
    let b2 = lerp(a2, a3, if post_t == z { c(1.0) } else { t / post_t });
    lerp(b1, b2, if to_t == z { c(0.5) } else { t / to_t })
}

// @godot-symbol: Math::cubic_interpolate_angle_in_time(double, double, double, double, double, double, double, double)
// @godot-symbol: Math::cubic_interpolate_angle_in_time(float, float, float, float, float, float, float, float)
#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub fn cubic_interpolate_angle_in_time<T: MathReal>(
    from: T,
    to: T,
    pre: T,
    post: T,
    weight: T,
    to_t: T,
    pre_t: T,
    post_t: T,
) -> T {
    let (from_rot, to_rot, pre_rot, post_rot) = angle_rots(from, to, pre, post);
    cubic_interpolate_in_time(
        from_rot, to_rot, pre_rot, post_rot, weight, to_t, pre_t, post_t,
    )
}

/// Formula from Wikipedia article on Bezier curves.
// @godot-symbol: Math::bezier_interpolate(double, double, double, double, double)
// @godot-symbol: Math::bezier_interpolate(float, float, float, float, float)
#[inline(always)]
pub fn bezier_interpolate<T: MathReal>(start: T, control_1: T, control_2: T, end: T, t: T) -> T {
    let omt = c::<T>(1.0) - t;
    let omt2 = omt * omt;
    let omt3 = omt2 * omt;
    let t2 = t * t;
    let t3 = t2 * t;

    start * omt3 + control_1 * omt2 * t * c(3.0) + control_2 * omt * t2 * c(3.0) + end * t3
}

/// Formula from Wikipedia article on Bezier curves.
// @godot-symbol: Math::bezier_derivative(double, double, double, double, double)
// @godot-symbol: Math::bezier_derivative(float, float, float, float, float)
#[inline(always)]
pub fn bezier_derivative<T: MathReal>(start: T, control_1: T, control_2: T, end: T, t: T) -> T {
    let omt = c::<T>(1.0) - t;
    let omt2 = omt * omt;
    let t2 = t * t;

    (control_1 - start) * c(3.0) * omt2
        + (control_2 - control_1) * c(6.0) * omt * t
        + (end - control_2) * c(3.0) * t2
}

/// Shortest signed angle from `p_from` to `p_to`.
// @godot-symbol: Math::angle_difference(double, double)
// @godot-symbol: Math::angle_difference(float, float)
#[inline(always)]
pub fn angle_difference<T: MathReal>(from: T, to: T) -> T {
    let tau = c::<T>(TAU);
    let difference = fmod(to - from, tau);
    fmod(c::<T>(2.0) * difference, tau) - difference
}
// @godot-symbol: Math::lerp_angle(double, double, double)
// @godot-symbol: Math::lerp_angle(float, float, float)
#[inline(always)]
pub fn lerp_angle<T: MathReal>(from: T, to: T, weight: T) -> T {
    from + angle_difference(from, to) * weight
}
/// `(p_value - p_from) / (p_to - p_from)`.
// @godot-symbol: Math::inverse_lerp(double, double, double)
// @godot-symbol: Math::inverse_lerp(float, float, float)
#[inline(always)]
pub fn inverse_lerp<T: MathReal>(from: T, to: T, value: T) -> T {
    (value - from) / (to - from)
}
// @godot-symbol: Math::remap(double, double, double, double, double)
// @godot-symbol: Math::remap(float, float, float, float, float)
#[inline(always)]
pub fn remap<T: MathReal>(value: T, istart: T, istop: T, ostart: T, ostop: T) -> T {
    lerp(ostart, ostop, inverse_lerp(istart, istop, value))
}

// --- approximate comparisons ---------------------------------------------------------

/// Exact equality first (handles infinities), then `abs(l - r) < p_tolerance`.
// @godot-symbol: Math::is_equal_approx(double, double, double)
// @godot-symbol: Math::is_equal_approx(float, float, float)
#[inline(always)]
pub fn is_equal_approx_tol<T: MathReal>(left: T, right: T, tolerance: T) -> bool {
    if left == right {
        return true;
    }
    abs(left - right) < tolerance
}
/// Exact equality first, then relative tolerance `CMP_EPSILON * abs(left)` (at least
/// `CMP_EPSILON`).
// @godot-symbol: Math::is_equal_approx(double, double)
// @godot-symbol: Math::is_equal_approx(float, float)
#[inline(always)]
pub fn is_equal_approx<T: MathReal>(left: T, right: T) -> bool {
    if left == right {
        return true;
    }
    let mut tolerance = c::<T>(CMP_EPSILON) * abs(left);
    if tolerance < c(CMP_EPSILON) {
        tolerance = c(CMP_EPSILON);
    }
    abs(left - right) < tolerance
}
/// `abs(p_value) < CMP_EPSILON`.
// @godot-symbol: Math::is_zero_approx(double)
// @godot-symbol: Math::is_zero_approx(float)
#[inline(always)]
pub fn is_zero_approx<T: MathReal>(value: T) -> bool {
    abs(value) < c(CMP_EPSILON)
}
/// Equal, or both NaN.
// @godot-symbol: Math::is_same(double, double)
// @godot-symbol: Math::is_same(float, float)
#[inline(always)]
pub fn is_same<T: MathReal>(left: T, right: T) -> bool {
    (left == right) || (is_nan(left) && is_nan(right))
}

// @godot-symbol: Math::smoothstep(double, double, double)
// @godot-symbol: Math::smoothstep(float, float, float)
#[inline(always)]
pub fn smoothstep<T: MathReal>(from: T, to: T, s: T) -> T {
    if is_equal_approx(from, to) {
        if likely(from <= to) {
            return if s <= from { c(0.0) } else { c(1.0) };
        } else {
            return if s <= to { c(1.0) } else { c(0.0) };
        }
    }
    let s = CLAMP((s - from) / (to - from), c(0.0), c(1.0));
    s * s * (c::<T>(3.0) - c::<T>(2.0) * s)
}
/// `abs(p_to - p_from) <= p_delta ? p_to : p_from + SIGN(p_to - p_from) * p_delta`.
// @godot-symbol: Math::move_toward(double, double, double)
// @godot-symbol: Math::move_toward(float, float, float)
#[inline(always)]
pub fn move_toward<T: MathReal>(from: T, to: T, delta: T) -> T {
    if abs(to - from) <= delta {
        to
    } else {
        from + SIGN(to - from) * delta
    }
}
/// When `p_delta < 0`, moves no further than PI radians away from `p_to`.
// @godot-symbol: Math::rotate_toward(double, double, double)
// @godot-symbol: Math::rotate_toward(float, float, float)
#[inline(always)]
pub fn rotate_toward<T: MathReal>(from: T, to: T, delta: T) -> T {
    let difference = angle_difference(from, to);
    let abs_difference = abs(difference);
    from + CLAMP(delta, abs_difference - c(PI), abs_difference)
        * (if difference >= c(0.0) {
            c(1.0)
        } else {
            c(-1.0)
        })
}

/// `log(p_linear) * 8.6858896380650365530225783783321`.
// @godot-symbol: Math::linear_to_db(double)
// @godot-symbol: Math::linear_to_db(float)
#[inline(always)]
pub fn linear_to_db<T: MathReal>(linear: T) -> T {
    #[allow(clippy::excessive_precision)]
    let k = c::<T>(8.6858896380650365530225783783321);
    log(linear) * k
}
/// `exp(p_db * 0.11512925464970228420089957273422)`.
// @godot-symbol: Math::db_to_linear(double)
// @godot-symbol: Math::db_to_linear(float)
#[inline(always)]
pub fn db_to_linear<T: MathReal>(db: T) -> T {
    #[allow(clippy::excessive_precision)]
    let k = c::<T>(0.11512925464970228420089957273422);
    exp(db * k)
}
/// `std::round`: half away from zero.
// @godot-symbol: Math::round(double)
// @godot-symbol: Math::round(float)
#[inline(always)]
pub fn round<T: MathReal>(val: T) -> T {
    val._round()
}

// @godot-symbol: Math::wrapf(double, double, double)
// @godot-symbol: Math::wrapf(float, float, float)
#[inline(always)]
pub fn wrapf<T: MathReal>(value: T, min: T, max: T) -> T {
    let range = max - min;
    if is_zero_approx(range) {
        return min;
    }
    let result = value - (range * floor((value - min) / range));
    if is_equal_approx(result, max) {
        return min;
    }
    result
}
/// `range == 0 ? p_min : p_min + ((((p_value - p_min) % range) + range) % range)` —
/// signed overflow wraps and `MIN % -1` gives 0 (C++ UB / SIGFPE, ADR-0016).
// @godot-symbol: Math::wrapi(int64_t, int64_t, int64_t)
#[inline(always)]
pub const fn wrapi(value: i64, min: i64, max: i64) -> i64 {
    let range = max.wrapping_sub(min);
    if range == 0 {
        min
    } else {
        min.wrapping_add(
            value
                .wrapping_sub(min)
                .wrapping_rem(range)
                .wrapping_add(range)
                .wrapping_rem(range),
        )
    }
}
/// `p_value - floor(p_value)`.
// @godot-symbol: Math::fract(double)
// @godot-symbol: Math::fract(float)
#[inline(always)]
pub fn fract<T: MathReal>(value: T) -> T {
    value - floor(value)
}
// @godot-symbol: Math::pingpong(double, double)
// @godot-symbol: Math::pingpong(float, float)
#[inline(always)]
pub fn pingpong<T: MathReal>(value: T, length: T) -> T {
    if length != c(0.0) {
        abs(fract((value - length) / (length * c(2.0))) * length * c(2.0) - length)
    } else {
        c(0.0)
    }
}

// --- math_funcs.cpp (double only) ----------------------------------------------------

/// Easing curve: `p_c > 0` ease-in/out by power, `< 0` in-out, `0` constant 0.
// @godot-symbol: Math::ease(double, double)
#[allow(clippy::manual_clamp)] // same comparisons as the C++ (NaN passes through)
pub fn ease(mut x: f64, c: f64) -> f64 {
    if x < 0.0 {
        x = 0.0;
    } else if x > 1.0 {
        x = 1.0;
    }
    if c > 0.0 {
        if c < 1.0 {
            1.0 - pow(1.0 - x, 1.0 / c)
        } else {
            pow(x, c)
        }
    } else if c < 0.0 {
        //inout ease
        if x < 0.5 {
            pow(x * 2.0, -c) * 0.5
        } else {
            (1.0 - pow(1.0 - (x - 0.5) * 2.0, -c)) * 0.5 + 0.5
        }
    } else {
        0.0 // no ease (raw)
    }
}

/// Number of decimals of a step (0 … 9).
// @godot-symbol: Math::step_decimals(double)
pub fn step_decimals(step: f64) -> i32 {
    const MAXN: usize = 10;
    #[allow(clippy::excessive_precision)]
    const SD: [f64; MAXN] = [
        0.9999, // somehow compensate for floating point error
        0.09999,
        0.009999,
        0.0009999,
        0.00009999,
        0.000009999,
        0.0000009999,
        0.00000009999,
        0.000000009999,
        0.0000000009999,
    ];

    let abs = abs(step);
    let decs = abs - _cpp_trunc_to_i32(abs) as f64; // Strip away integer part
    for (i, sd) in SD.iter().enumerate() {
        if decs >= *sd {
            return i as i32;
        }
    }
    0
}

/// Only meant for editor usage in float ranges, where a step of 0 means that decimal
/// digits should not be limited in `String::num`.
// @godot-symbol: Math::range_step_decimals(double)
pub fn range_step_decimals(step: f64) -> i32 {
    if step < 0.0000000000001 {
        return 16; // Max value hardcoded in String::num
    }
    step_decimals(step)
}

/// `p_step != 0 ? floor(p_value / p_step + 0.5) * p_step : p_value`.
// @godot-symbol: Math::snapped(double, double)
pub fn snapped(mut value: f64, step: f64) -> f64 {
    if step != 0.0 {
        value = floor(value / step + 0.5) * step;
    }
    value
}

/// Smallest prime of the hash-table size list greater than `p_val` (error and 0 past
/// the end of the list).
// @godot-symbol: Math::larger_prime(uint32_t)
pub fn larger_prime(val: u32) -> u32 {
    const PRIMES: [u32; 30] = [
        5, 13, 23, 47, 97, 193, 389, 769, 1543, 3079, 6151, 12289, 24593, 49157, 98317, 196613,
        393241, 786433, 1572869, 3145739, 6291469, 12582917, 25165843, 50331653, 100663319,
        201326611, 402653189, 805306457, 1610612741, 0,
    ];

    let mut idx = 0;
    loop {
        crate::err_fail_cond_v!(PRIMES[idx] == 0 => "primes[idx] == 0", 0);
        if PRIMES[idx] > val {
            return PRIMES[idx];
        }
        idx += 1;
    }
}

// --- conversions ---------------------------------------------------------------------

/// `std::rint(p_value)` converted to `int` ("rounding mode should not matter": the
/// engine never changes it from round-to-nearest-even). Out of `int` range / NaN: as
/// the C++ conversion compiles on the target ([`_cpp_trunc_to_i32`]).
// @godot-symbol: Math::fast_ftoi(float)
#[inline(always)]
pub fn fast_ftoi(value: f32) -> i32 {
    _cpp_trunc_to_i32(value.round_ties_even() as f64)
}

/// IEEE half → float bit pattern (subnormals normalised, NaN payload kept).
// @godot-symbol: Math::halfbits_to_floatbits(uint16_t)
pub const fn halfbits_to_floatbits(half: u16) -> u32 {
    let mut h_exp: u16 = half & 0x7c00;
    let f_sgn: u32 = ((half as u32) & 0x8000) << 16;
    match h_exp {
        0x0000 => {
            /* 0 or subnormal */
            let mut h_sig: u16 = half & 0x03ff;
            /* Signed zero */
            if h_sig == 0 {
                return f_sgn;
            }
            /* Subnormal */
            h_sig <<= 1;
            while (h_sig & 0x0400) == 0 {
                h_sig <<= 1;
                h_exp += 1;
            }
            let f_exp: u32 = ((127 - 15 - h_exp as i32) as u32) << 23;
            let f_sig: u32 = ((h_sig & 0x03ff) as u32) << 13;
            f_sgn + f_exp + f_sig
        }
        0x7c00 => {
            /* inf or NaN */
            /* All-ones exponent and a copy of the significand */
            f_sgn + 0x7f800000 + (((half & 0x03ff) as u32) << 13)
        }
        _ => {
            /* normalized */
            /* Just need to adjust the exponent and shift */
            f_sgn + ((((half & 0x7fff) as u32) + 0x1c000) << 13)
        }
    }
}

// @godot-symbol: Math::halfptr_to_float(const uint16_t *)
#[inline(always)]
pub fn halfptr_to_float(half: &u16) -> f32 {
    f32::from_bits(halfbits_to_floatbits(*half))
}

// @godot-symbol: Math::half_to_float(const uint16_t)
#[inline(always)]
pub fn half_to_float(half: u16) -> f32 {
    halfptr_to_float(&half)
}

/// Float → IEEE half bits. Values with exponent <= -15 (half denormals) become 0
/// ("denormals do not work for 3D"); overflow → Inf; NaN → NaN with all mantissa bits.
// @godot-symbol: Math::make_half_float(float)
pub fn make_half_float(value: f32) -> u16 {
    let x: u32 = value.to_bits();
    let sign: u32 = (x >> 31) as u16 as u32;
    let mut mantissa: u32;
    let hf: u16;

    // get mantissa
    mantissa = x & ((1 << 23) - 1);
    // get exponent bits
    let exponent: u32 = x & (0xFF << 23);
    if exponent >= 0x47800000 {
        // check if the original single precision float number is a NaN
        if mantissa != 0 && (exponent == (0xFF << 23)) {
            // we have a single precision NaN
            mantissa = (1 << 23) - 1;
        } else {
            // 16-bit half-float representation stores number as Inf
            mantissa = 0;
        }
        hf = (((sign as u16) as u32) << 15) as u16 | (0x1F << 10) as u16 | (mantissa >> 13) as u16;
    }
    // check if exponent is <= -15
    else if exponent <= 0x38000000 {
        hf = 0; //denormals do not work for 3D, convert to zero
    } else {
        hf = (((sign as u16) as u32) << 15) as u16
            | ((exponent - 0x38000000) >> 13) as u16
            | (mantissa >> 13) as u16;
    }

    hf
}

/// `p_step != 0 ? snapped(p_target - p_offset, p_step) + p_offset : p_target`
/// (`snapped` is the `double` function: float arguments are promoted, the result is
/// converted back to float).
// @godot-symbol: Math::snap_scalar(float, float, float)
#[inline(always)]
pub fn snap_scalar(offset: f32, step: f32, target: f32) -> f32 {
    if step != 0.0 {
        (snapped((target - offset) as f64, step as f64) + offset as f64) as f32
    } else {
        target
    }
}

// @godot-symbol: Math::snap_scalar_separation(float, float, float, float)
#[inline(always)]
pub fn snap_scalar_separation(offset: f32, step: f32, target: f32, separation: f32) -> f32 {
    if step != 0.0 {
        let a: f32 =
            (snapped((target - offset) as f64, (step + separation) as f64) + offset as f64) as f32;
        let mut b = a;
        if target >= 0.0 {
            b -= separation;
        } else {
            b += step;
        }
        return if abs(target - a) < abs(target - b) {
            a
        } else {
            b
        };
    }
    target
}

// --- random numbers (math_funcs.cpp:36-58 and 172-182, math_funcs.h:705-719) ---

/// `static RandomPCG default_rand;`: the generator of the `Math::rand*` functions,
/// constant-initialized (`DEFAULT_SEED`, `DEFAULT_INC`). The C++ object is used without
/// synchronization (concurrent calls race on it); a lock serializes them here, which gives
/// the same values for any sequential use and no data race (RULES §2, « ou mieux »).
// @godot-symbol: default_rand
static default_rand: parking_lot::Mutex<RandomPCG> = parking_lot::const_mutex(RandomPCG::new(
    RandomPCG::DEFAULT_SEED,
    RandomPCG::DEFAULT_INC,
));

/// `uint32_t rand_from_seed(uint64_t *p_seed)`: one `rand()` of a generator seeded with
/// `*seed`, then `*seed = rng.get_seed()` — the seed it started from, so `*seed` keeps its
/// value, as in C++.
// @godot-symbol: Math::rand_from_seed(uint64_t *)
pub fn rand_from_seed(seed: &mut u64) -> u32 {
    let mut rng = RandomPCG::new(*seed, RandomPCG::DEFAULT_INC);
    let r = rng.rand();
    *seed = rng.get_seed();
    r
}

// @godot-symbol: Math::seed(uint64_t)
pub fn seed(value: u64) {
    default_rand.lock().seed(value);
}

// `default_rand.randomize()`: RandomPCG::randomize waits for core/os/os.
// @godot-wait: Math::randomize() -- core/math/random_pcg

// @godot-symbol: Math::rand()
pub fn rand() -> u32 {
    default_rand.lock().rand()
}

/// `(double)rand() / (double)UINT32_MAX`.
// @godot-symbol: Math::randd()
#[inline(always)]
pub fn randd() -> f64 {
    rand() as f64 / u32::MAX as f64
}

/// `(float)rand() / (float)UINT32_MAX` (`(float)UINT32_MAX` rounds to 2^32).
// @godot-symbol: Math::randf()
#[inline(always)]
pub fn randf() -> f32 {
    rand() as f32 / u32::MAX as f32
}

// @godot-symbol: Math::randfn(double, double)
pub fn randfn(mean: f64, deviation: f64) -> f64 {
    default_rand.lock().randfn(mean, deviation)
}

/// `random(double, double)`; the `float` and `int` overloads are `random_f` and
/// `random_i` (ADR-0005).
// @godot-symbol: Math::random(double, double)
pub fn random(from: f64, to: f64) -> f64 {
    default_rand.lock().random(from, to)
}

// @godot-symbol: Math::random(float, float)
pub fn random_f(from: f32, to: f32) -> f32 {
    default_rand.lock().random_f(from, to)
}

// @godot-symbol: Math::random(int, int)
pub fn random_i(from: i32, to: i32) -> i32 {
    default_rand.lock().random_i(from, to)
}
