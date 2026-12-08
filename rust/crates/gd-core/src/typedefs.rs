//! Port of `core/typedefs.h` — basic definitions and simple functions used everywhere.
//!
//! Compiler plumbing macros and C++ type metaprogramming have no runtime behaviour
//! and are mapped to Rust constructs (ADR-0014); everything with behaviour is
//! ported with the exact C++ semantics, NaN handling included (see the C++
//! oracle goldens in port/golden/core__typedefs/).
// @godot-unit: core/typedefs

use core::marker::PhantomData;

// ---------------------------------------------------------------------------
// Compiler plumbing (ADR-0014 §2: no runtime behaviour, Rust equivalent cited)
// @godot-na: #define GD_HAS_FEATURE -- compiler feature probe, Rust uses cfg!() (ADR-0014)
// @godot-na: #define GD_HAS_CPP_ATTRIBUTE -- compiler attribute probe, Rust uses cfg!() (ADR-0014)
// @godot-na: #define _STR -- preprocessor stringification, Rust stringify!() (ADR-0014)
// @godot-na: #define _MKSTR -- preprocessor stringification, Rust stringify!()/concat!() (ADR-0014)
// @godot-na: #define _ALWAYS_INLINE_ -- inlining hint, Rust #[inline(always)] (ADR-0014)
// @godot-na: #define _FORCE_INLINE_ -- inlining hint, Rust #[inline] (ADR-0014)
// @godot-na: #define _NO_INLINE_ -- inlining hint, Rust #[inline(never)] (ADR-0014)
// @godot-na: #define _ALLOW_DISCARD_ -- [[nodiscard]] suppression, Rust `let _ =` (ADR-0014)
// @godot-na: #define _LIFETIME_BOUND_ -- lifetime attribute, enforced by Rust lifetimes (ADR-0014)
// @godot-na: #define _PRINTF_FORMAT_ATTRIBUTE_2_0 -- printf format checking, Rust format_args! (ADR-0014)
// @godot-na: #define _PRINTF_FORMAT_ATTRIBUTE_2_3 -- printf format checking, Rust format_args! (ADR-0014)
// @godot-na: #define _WARN_UNUSED_ -- warning attribute, Rust #[must_use] (ADR-0014)
// @godot-na: #define GODOT_CLANG_PRAGMA -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_CLANG_WARNING_PUSH -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_CLANG_WARNING_IGNORE -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_CLANG_WARNING_POP -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_CLANG_WARNING_PUSH_AND_IGNORE -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_GCC_PRAGMA -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_GCC_WARNING_PUSH -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_GCC_WARNING_IGNORE -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_GCC_WARNING_POP -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_GCC_WARNING_PUSH_AND_IGNORE -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_MSVC_PRAGMA -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_MSVC_WARNING_PUSH -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_MSVC_WARNING_IGNORE -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_MSVC_WARNING_POP -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_MSVC_WARNING_PUSH_AND_IGNORE -- warning pragma, Rust #[allow] (ADR-0014)
// @godot-na: #define GODOT_PUSH_IGNORE_DEPRECATION -- warning pragma, Rust #[allow(deprecated)] (ADR-0014)
// @godot-na: #define GODOT_POP_IGNORE_DEPRECATION -- warning pragma, Rust #[allow(deprecated)] (ADR-0014)
// @godot-na: #define GD_IS_DEFINED -- preprocessor definedness test, Rust cfg!() (ADR-0014)
// @godot-na: #define __GDARG_PLACEHOLDER_1 -- helper of GD_IS_DEFINED, Rust cfg!() (ADR-0014)
// @godot-na: #define __gd_take_second_arg -- helper of GD_IS_DEFINED, Rust cfg!() (ADR-0014)
// @godot-na: #define ____gd_is_defined -- helper of GD_IS_DEFINED, Rust cfg!() (ADR-0014)
// @godot-na: #define ___gd_is_defined -- helper of GD_IS_DEFINED, Rust cfg!() (ADR-0014)
// @godot-na: #define STATIC_ASSERT_INCOMPLETE_TYPE -- include-hygiene check, Rust has no incomplete types (ADR-0014)
// @godot-na: #define GD_UNIQUE_NAME -- unique identifier generation, Rust macro hygiene (ADR-0014)
// @godot-na: #define _GD_VARNAME_CONCAT_ -- helper of GD_UNIQUE_NAME, Rust macro hygiene (ADR-0014)
// @godot-na: #define _GD_VARNAME_CONCAT_A_ -- helper of GD_UNIQUE_NAME, Rust macro hygiene (ADR-0014)
// @godot-na: #define _GD_VARNAME_CONCAT_B_ -- helper of GD_UNIQUE_NAME, Rust macro hygiene (ADR-0014)
// @godot-na: #define SWAP -- std::swap wrapper, Rust core::mem::swap (ADR-0014)
//
// Type metaprogramming without runtime behaviour (ADR-0013 cat. 2, ADR-0014 §3)
// @godot-na: std_size(const T (&)[SIZE]) -- array length, Rust `[T; N]::len()` (ADR-0014)
// @godot-na: IndexSequence -- variadic index trick, Rust generics/macros (ADR-0014)
// @godot-na: BuildIndexSequence -- variadic index trick, Rust generics/macros (ADR-0014)
// @godot-na: BuildIndexSequence<0, Is...> -- variadic index trick, Rust generics/macros (ADR-0014)
// @godot-na: is_fully_defined -- completeness test, Rust has no incomplete types (ADR-0014)
// @godot-na: is_fully_defined<T, std::void_t<decltype(sizeof(T))>> -- completeness test, Rust has no incomplete types (ADR-0014)
// @godot-na: is_fully_defined_v -- completeness test, Rust has no incomplete types (ADR-0014)
// @godot-na: is_zero_constructible<const T> -- cv-qualified specialization, Rust has no cv qualifiers (ADR-0014)
// @godot-na: is_zero_constructible<volatile T> -- cv-qualified specialization, Rust has no cv qualifiers (ADR-0014)
// @godot-na: is_zero_constructible<const volatile T> -- cv-qualified specialization, Rust has no cv qualifiers (ADR-0014)

// ---------------------------------------------------------------------------
// SIGN / MIN / MAX / CLAMP — exact C++ ternary semantics. Do NOT replace with
// f64::min/max/clamp: those treat NaN differently (MIN(0.0, NaN) is NaN here).
// C++ also allows mixed argument types (`auto` return = usual arithmetic
// conversions); in Rust the conversion is written explicitly at the call site.

/// Numeric types usable with [`SIGN`]: provides the constants the C++ template
/// gets from the literals `+1.0f`, `-1.0f`, `0.0f` converted to `T`.
pub trait SignValue: Copy + PartialOrd {
    const ZERO: Self;
    const ONE: Self;
    /// `(T)-1.0f`; for unsigned types this value is never produced (`p_value < 0` is false).
    const NEG_ONE: Self;
}

macro_rules! impl_sign_value {
    (signed: $($t:ty),*) => { $(impl SignValue for $t { const ZERO: Self = 0; const ONE: Self = 1; const NEG_ONE: Self = -1; })* };
    (unsigned: $($t:ty),*) => { $(impl SignValue for $t { const ZERO: Self = 0; const ONE: Self = 1; const NEG_ONE: Self = 0; })* };
    (float: $($t:ty),*) => { $(impl SignValue for $t { const ZERO: Self = 0.0; const ONE: Self = 1.0; const NEG_ONE: Self = -1.0; })* };
}
impl_sign_value!(signed: i8, i16, i32, i64, i128, isize);
impl_sign_value!(unsigned: u8, u16, u32, u64, u128, usize);
impl_sign_value!(float: f32, f64);

/// `p_value > 0 ? +1 : (p_value < 0 ? -1 : 0)` — NaN and -0.0 give +0.
// @godot-symbol: SIGN(const T)
#[inline(always)]
pub fn SIGN<T: SignValue>(value: T) -> T {
    if value > T::ZERO {
        T::ONE
    } else if value < T::ZERO {
        T::NEG_ONE
    } else {
        T::ZERO
    }
}

/// `p_left < p_right ? p_left : p_right`.
// @godot-symbol: MIN(const T, const T2)
#[inline(always)]
pub fn MIN<T: PartialOrd>(left: T, right: T) -> T {
    if left < right { left } else { right }
}

/// `p_left > p_right ? p_left : p_right`.
// @godot-symbol: MAX(const T, const T2)
#[inline(always)]
pub fn MAX<T: PartialOrd>(left: T, right: T) -> T {
    if left > right { left } else { right }
}

/// `p_value < p_min ? p_min : (p_value > p_max ? p_max : p_value)`.
// @godot-symbol: CLAMP(const T, const T2, const T3)
#[inline(always)]
pub fn CLAMP<T: PartialOrd>(value: T, min: T, max: T) -> T {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

// ---------------------------------------------------------------------------
// Byte swapping (`__builtin_bswap*` / `_byteswap_*` / portable fallback: all identical).

// @godot-symbol: #define BSWAP16
#[inline(always)]
pub const fn BSWAP16(x: u16) -> u16 {
    x.swap_bytes()
}

// @godot-symbol: #define BSWAP32
#[inline(always)]
pub const fn BSWAP32(x: u32) -> u32 {
    x.swap_bytes()
}

// @godot-symbol: #define BSWAP64
#[inline(always)]
pub const fn BSWAP64(x: u64) -> u64 {
    x.swap_bytes()
}

// ---------------------------------------------------------------------------
// Comparator

/// A strict weak ordering used by sorted containers (`Map`, `List::sort`, …).
/// C++ passes comparator *types* as template parameters; Rust uses this trait.
pub trait Compare<T: ?Sized> {
    fn compare(&self, a: &T, b: &T) -> bool;
}

/// `template <typename T> struct Comparator` — the default comparator, `p_a < p_b`.
// @godot-symbol: Comparator
pub struct Comparator<T: ?Sized>(PhantomData<fn(&T)>);

impl<T: ?Sized> Comparator<T> {
    pub const fn new() -> Self {
        Comparator(PhantomData)
    }
}

impl<T: ?Sized> Default for Comparator<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: ?Sized> Clone for Comparator<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: ?Sized> Copy for Comparator<T> {}

impl<T: PartialOrd + ?Sized> Compare<T> for Comparator<T> {
    // @godot-symbol: Comparator::operator()(const T &, const T &) const
    #[inline(always)]
    fn compare(&self, a: &T, b: &T) -> bool {
        a < b
    }
}

// ---------------------------------------------------------------------------
// Global lock (`Mutex::_global_mutex`, defined in core/os/mutex).

/// `void _global_lock();`
// @godot-symbol: _global_lock()
pub fn _global_lock() {
    crate::os::mutex::_global_mutex.lock();
}

/// `void _global_unlock();`
// @godot-symbol: _global_unlock()
pub fn _global_unlock() {
    crate::os::mutex::_global_mutex.unlock();
}

/// RAII holder of the global lock.
// @godot-symbol: _GlobalLock
#[must_use]
pub struct _GlobalLock(());

impl _GlobalLock {
    // @godot-symbol: _GlobalLock::_GlobalLock()
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        _global_lock();
        _GlobalLock(())
    }
}

impl Drop for _GlobalLock {
    // @godot-symbol: _GlobalLock::~_GlobalLock() noexcept
    fn drop(&mut self) {
        _global_unlock();
    }
}

/// `#define GLOBAL_LOCK_FUNCTION _GlobalLock _global_lock_;` — holds the global
/// lock until the end of the enclosing block.
// @godot-symbol: #define GLOBAL_LOCK_FUNCTION
#[macro_export]
macro_rules! global_lock_function {
    () => {
        let _global_lock_ = $crate::typedefs::_GlobalLock::new();
    };
}

// ---------------------------------------------------------------------------
// Branch prediction hints: identity on the value (no behaviour), kept as
// functions so call sites port mechanically: `if likely(x) { … }`.

// @godot-symbol: #define likely
#[inline(always)]
pub const fn likely(x: bool) -> bool {
    x
}

// @godot-symbol: #define unlikely
#[inline(always)]
pub const fn unlikely(x: bool) -> bool {
    x
}

/// `((uint8_t *)(uintptr_t)(ptr))` — an integer offset passed where an API wants a
/// pointer (OpenGL buffer offsets).
// @godot-symbol: #define CAST_INT_TO_UCHAR_PTR
#[inline(always)]
pub const fn CAST_INT_TO_UCHAR_PTR(ptr: usize) -> *mut u8 {
    core::ptr::without_provenance_mut(ptr)
}

/// C++ `char32_t` (a builtin type, not a typedefs.h symbol): Godot strings are
/// arrays of arbitrary 32-bit values, so this is `u32`, not Rust `char`.
pub type char32_t = u32;

/// Limit the depth of recursive algorithms when dealing with Array/Dictionary.
// @godot-symbol: #define MAX_RECURSION
pub const MAX_RECURSION: i32 = 100;

// ---------------------------------------------------------------------------
// is_zero_constructible

/// `template <typename T> struct is_zero_constructible` — whether the default
/// value of a type is all-zero bytes (containers may then zero memory instead of
/// running constructors). C++ derives the default from
/// `std::is_trivially_constructible`; Rust has no specialization, so every type
/// states it explicitly (primitives below, others next to their definition).
///
/// # Safety
/// `VALUE == true` promises that the all-zero bit pattern is a valid value equal
/// to the type's default.
// @godot-symbol: is_zero_constructible
pub unsafe trait is_zero_constructible {
    const VALUE: bool;
}

/// `is_zero_constructible_v<T>`.
// @godot-symbol: is_zero_constructible_v
pub const fn is_zero_constructible_v<T: is_zero_constructible + ?Sized>() -> bool {
    T::VALUE
}

macro_rules! trivially_constructible {
    ($($t:ty),*) => { $(
        // SAFETY: zero is the default value of this primitive (trivially constructible in C++).
        unsafe impl is_zero_constructible for $t { const VALUE: bool = true; }
    )* };
}
trivially_constructible!(
    bool, char, i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64
);

// SAFETY: a null pointer is all-zero and raw pointers are trivially constructible in C++.
unsafe impl<T: ?Sized> is_zero_constructible for *const T {
    const VALUE: bool = true;
}
// SAFETY: as above.
unsafe impl<T: ?Sized> is_zero_constructible for *mut T {
    const VALUE: bool = true;
}
// SAFETY: arrays of zero-constructible elements are zero-constructible (trivial in C++).
unsafe impl<T: is_zero_constructible, const N: usize> is_zero_constructible for [T; N] {
    const VALUE: bool = T::VALUE;
}
