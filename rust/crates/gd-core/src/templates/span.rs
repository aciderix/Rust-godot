//! Port of `core/templates/span.h`: `Span<T>`, the equivalent of `std::span`, a view into a
//! contiguous memory space.
//!
//! DISCLAIMER: This data type does not own the underlying buffer. DO NOT STORE IT.
//! Additionally, for the lifetime of the Span, do not resize the buffer, and do not insert
//! or remove elements from it. (In Rust, the lifetime `'a` ties a span built from a slice
//! or an array to it; the raw constructor is `unsafe`.)
//!
//! The algorithms index through [`Span::as_slice`]: where the C++ reads out of bounds
//! (undefined behavior, only when a precondition is violated: never by the engine, whose
//! callers check the bounds first), the Rust panics (ADR-0016 §3).
//!
//! C++ overloads (ADR-0005): `rfind(const T &, uint64_t)` keeps the name [`Span::rfind`]
//! (its `DEV_ASSERT` names the function `rfind`, ADR-0012) and `rfind(const T &)` is
//! [`Span::rfind_from_end`]; likewise `rfind_sequence`. Default arguments are explicit.
// @godot-unit: core/templates/span

use crate::error::error_macros::{_cpp_lt, _err_print_error, ErrorHandlerType};
use crate::typedefs::{Comparator, Compare, is_zero_constructible};
use core::marker::PhantomData;

/// `p_lhs[j] != p_rhs[j]` of [`are_spans_equal`]: the C++ template compares any two types
/// with an `operator!=`. Here: the same type (its `PartialEq`), two integer types after the
/// C++ usual arithmetic conversions (`Span<char32_t>` against `Span<unsigned char>` in
/// `String::find`; `int` -1 equals `unsigned` `UINT_MAX`), or `float` against `double`
/// (widened). Other pairs get an implementation when a ported caller compares them.
pub trait SpanEq<RHS> {
    fn span_ne(&self, rhs: &RHS) -> bool;
}
impl<T: PartialEq> SpanEq<T> for T {
    #[inline(always)]
    fn span_ne(&self, rhs: &T) -> bool {
        self != rhs
    }
}
macro_rules! span_eq_int {
    ($a:ty => $($b:ty),*) => { $(
        impl SpanEq<$b> for $a {
            #[inline(always)]
            fn span_ne(&self, rhs: &$b) -> bool {
                _cpp_lt(*self, *rhs) || _cpp_lt(*rhs, *self)
            }
        }
    )* };
}
span_eq_int!(u8 => i8, u16, i16, u32, i32, u64, i64, usize, isize);
span_eq_int!(i8 => u8, u16, i16, u32, i32, u64, i64, usize, isize);
span_eq_int!(u16 => u8, i8, i16, u32, i32, u64, i64, usize, isize);
span_eq_int!(i16 => u8, i8, u16, u32, i32, u64, i64, usize, isize);
span_eq_int!(u32 => u8, i8, u16, i16, i32, u64, i64, usize, isize);
span_eq_int!(i32 => u8, i8, u16, i16, u32, u64, i64, usize, isize);
span_eq_int!(u64 => u8, i8, u16, i16, u32, i32, i64, usize, isize);
span_eq_int!(i64 => u8, i8, u16, i16, u32, i32, u64, usize, isize);
span_eq_int!(usize => u8, i8, u16, i16, u32, i32, u64, i64, isize);
span_eq_int!(isize => u8, i8, u16, i16, u32, i32, u64, i64, usize);
impl SpanEq<f64> for f32 {
    #[inline(always)]
    fn span_ne(&self, rhs: &f64) -> bool {
        *self as f64 != *rhs
    }
}
impl SpanEq<f32> for f64 {
    #[inline(always)]
    fn span_ne(&self, rhs: &f32) -> bool {
        *self != *rhs as f64
    }
}

/// Whether two arrays of `size` elements are equal (`p_lhs[j] != p_rhs[j]` for none). The
/// C++ compares with `memcmp` when both are the same integral type with unique object
/// representations, which gives the same result as this element-wise loop.
///
/// # Safety
/// `lhs` and `rhs` are valid for reads of `size` elements (any pointer when `size` is 0).
// @godot-symbol: are_spans_equal(const LHS *, const RHS *, size_t)
pub unsafe fn are_spans_equal<LHS: SpanEq<RHS>, RHS>(
    lhs: *const LHS,
    rhs: *const RHS,
    size: usize,
) -> bool {
    // Normal case: Need to iterate the array manually.
    for j in 0..size {
        // SAFETY: element `j < size` of both arrays (caller's contract).
        if unsafe { (*lhs.add(j)).span_ne(&*rhs.add(j)) } {
            return false;
        }
    }

    true
}

/// The element types of a C++ `Span` built from a string literal (`char`, `char16_t`,
/// `char32_t`, `wchar_t`): see [`Span::from_string_literal`].
pub trait SpanStringChar: Copy + PartialEq {
    /// `'\0'`.
    const NUL: Self;
}
macro_rules! span_string_char {
    ($($t:ty),*) => { $(impl SpanStringChar for $t { const NUL: Self = 0; })* };
}
span_string_char!(u8, i8, u16, u32);

/// `template <typename T> class Span`.
// @godot-symbol: Span
pub struct Span<'a, T> {
    // @godot-symbol: Span::_ptr
    _ptr: *const T,
    // @godot-symbol: Span::_len
    _len: u64,
    _buffer: PhantomData<&'a [T]>,
}

impl<T> Clone for Span<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Span<'_, T> {}

impl<T> core::fmt::Debug for Span<'_, T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Span")
            .field("_ptr", &self._ptr)
            .field("_len", &self._len)
            .finish()
    }
}

impl<T> Default for Span<'_, T> {
    fn default() -> Self {
        Self::new()
    }
}

// Zero-constructing Span initializes _ptr and _len to 0 (and thus empty).
// SAFETY: a null pointer and a zero length are the default value.
// @godot-symbol: is_zero_constructible<Span<T>>
unsafe impl<T> is_zero_constructible for Span<'_, T> {
    const VALUE: bool = true;
}

impl<'a, T> Span<'a, T> {
    /// `constexpr Span() = default`: null, empty.
    // @godot-symbol: Span::Span<T>()
    #[inline]
    pub const fn new() -> Self {
        Span {
            _ptr: core::ptr::null(),
            _len: 0,
            _buffer: PhantomData,
        }
    }

    /// `Span(const T *p_ptr, uint64_t p_len)`. With `debug-features` (`DEBUG_ENABLED`), a null
    /// pointer with a non-zero length prints an error and gives an empty span.
    ///
    /// # Safety
    /// `ptr` is valid for reads of `len` elements for `'a` (or null), as in C++.
    // @godot-symbol: Span::Span<T>(const T *, uint64_t)
    #[inline]
    pub unsafe fn from_raw(ptr: *const T, len: u64) -> Self {
        let mut s = Span {
            _ptr: ptr,
            _len: len,
            _buffer: PhantomData,
        };
        if cfg!(feature = "debug-features") && s._ptr.is_null() && s._len > 0 {
            // `ERR_PRINT` in the constructor: `FUNCTION_STR` is "Span".
            _err_print_error(
                "Span",
                file!(),
                line!() as i32,
                "Internal bug, please report: Span was created from nullptr with size > 0. Recovering by using size = 0.",
                "",
                false,
                ErrorHandlerType::ErrHandlerError,
            );
            s._len = 0;
        }
        s
    }

    /// A span over a slice (`Span(slice.ptr(), slice.size())`; a slice is never null).
    #[inline]
    pub const fn from_slice(slice: &'a [T]) -> Self {
        Span {
            _ptr: slice.as_ptr(),
            _len: slice.len() as u64,
            _buffer: PhantomData,
        }
    }

    /// `Span(const T (&p_array)[N])` for a `T` that is not a C++ character type: all `N`
    /// elements.
    // @godot-symbol: Span::Span<T>(const T (&)[N])
    #[inline]
    pub const fn from_array<const N: usize>(array: &'a [T; N]) -> Self {
        Span {
            _ptr: array.as_ptr(),
            _len: N as u64,
            _buffer: PhantomData,
        }
    }

    // @godot-symbol: Span::size() const
    #[inline]
    pub const fn size(&self) -> u64 {
        self._len
    }

    // @godot-symbol: Span::is_empty() const
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self._len == 0
    }

    // @godot-symbol: Span::ptr() const
    #[inline]
    pub const fn ptr(&self) -> *const T {
        self._ptr
    }

    // @godot-symbol: Span::begin() const
    #[inline]
    pub const fn begin(&self) -> *const T {
        self._ptr
    }

    // @godot-symbol: Span::end() const
    #[inline]
    pub const fn end(&self) -> *const T {
        self._ptr.wrapping_add(self._len as usize)
    }

    /// The viewed elements.
    #[inline]
    pub fn as_slice(&self) -> &'a [T] {
        if self._len == 0 {
            &[]
        } else {
            // SAFETY: a non-empty span points to `_len` readable elements for `'a` (the
            // constructors' contract; a null pointer always has `_len` 0).
            unsafe { core::slice::from_raw_parts(self._ptr, self._len as usize) }
        }
    }

    /// `reinterpret<T1>()`: the same bytes as `T1`s, `_len * sizeof(T) / sizeof(T1)` of them
    /// (through the raw constructor, as in C++).
    ///
    /// # Safety
    /// The bytes are valid `T1`s, aligned for `T1`.
    // @godot-symbol: Span::reinterpret() const
    #[inline]
    pub unsafe fn reinterpret<T1>(&self) -> Span<'a, T1> {
        let len = self._len.wrapping_mul(size_of::<T>() as u64) / size_of::<T1>() as u64;
        // SAFETY: caller's contract.
        unsafe { Span::from_raw(self._ptr.cast::<T1>(), len) }
    }

    // Algorithms.

    /// The first index `>= from` holding `val`, or -1.
    // @godot-symbol: Span::find(const T &, uint64_t) const
    pub fn find(&self, val: &T, from: u64) -> i64
    where
        T: PartialEq,
    {
        let s = self.as_slice();
        let mut i = from;
        while i < self.size() {
            if s[i as usize] == *val {
                return i as i64;
            }
            i += 1;
        }
        -1
    }

    /// The first index `>= from` where `span` occurs, or -1 (the C++ bound
    /// `size() - p_span.size()` wraps when `span` is longer: then it panics here).
    // @godot-symbol: Span::find_sequence(const Span<T1> &, uint64_t) const
    pub fn find_sequence<T1>(&self, span: &Span<'_, T1>, from: u64) -> i64
    where
        T: SpanEq<T1>,
    {
        let s = self.as_slice();
        let mut i = from;
        while i <= self.size().wrapping_sub(span.size()) {
            let window = &s[i as usize..][..span.size() as usize];
            // SAFETY: both hold `span.size()` elements.
            if unsafe { are_spans_equal(window.as_ptr(), span.ptr(), span.size() as usize) } {
                return i as i64;
            }
            i += 1;
        }

        -1
    }

    /// The last index `<= from` holding `val`, or -1. `DEV_ASSERT(p_from < size())`.
    // @godot-symbol: Span::rfind(const T &, uint64_t) const
    pub fn rfind(&self, val: &T, from: u64) -> i64
    where
        T: PartialEq,
    {
        crate::dev_assert!(from < self.size() => "p_from < size()");
        let s = self.as_slice();
        let mut i = from as i64;
        while i >= 0 {
            // ADR-0024: without DEV_ENABLED the check above does nothing, and for
            // `size() <= p_from < 2^63` the C++ reads `ptr()[p_from]` outside the span (UB);
            // the Rust slice index panics instead. (`p_from >= 2^63` makes `i` negative: no
            // access in either language, -1.)
            if s[i as usize] == *val {
                return i;
            }
            i -= 1;
        }
        -1
    }

    /// `rfind(p_val, size() - 1)`.
    // @godot-symbol: Span::rfind(const T &) const
    #[inline]
    pub fn rfind_from_end(&self, val: &T) -> i64
    where
        T: PartialEq,
    {
        self.rfind(val, self.size().wrapping_sub(1))
    }

    /// The last index `<= from` where `span` occurs, or -1.
    /// `DEV_ASSERT(p_from + p_span.size() <= size())`.
    // @godot-symbol: Span::rfind_sequence(const Span<T1> &, uint64_t) const
    pub fn rfind_sequence<T1>(&self, span: &Span<'_, T1>, from: u64) -> i64
    where
        T: SpanEq<T1>,
    {
        crate::dev_assert!(from.wrapping_add(span.size()) <= self.size() => "p_from + p_span.size() <= size()");
        let s = self.as_slice();
        let mut i = from as i64;
        while i >= 0 {
            // ADR-0024: without DEV_ENABLED the check above does nothing, and when
            // `p_from + p_span.size() > size()` the C++ compares memory past the end of the
            // span (UB); the Rust slice range panics instead.
            let window = &s[i as usize..][..span.size() as usize];
            // SAFETY: both hold `span.size()` elements.
            if unsafe { are_spans_equal(window.as_ptr(), span.ptr(), span.size() as usize) } {
                return i;
            }
            i -= 1;
        }

        -1
    }

    /// `rfind_sequence(p_span, size() - p_span.size())`.
    // @godot-symbol: Span::rfind_sequence(const Span<T1> &) const
    #[inline]
    pub fn rfind_sequence_from_end<T1>(&self, span: &Span<'_, T1>) -> i64
    where
        T: SpanEq<T1>,
    {
        self.rfind_sequence(span, self.size().wrapping_sub(span.size()))
    }

    // @godot-symbol: Span::count(const T &) const
    pub fn count(&self, val: &T) -> u64
    where
        T: PartialEq,
    {
        let mut amount = 0;
        for x in self.as_slice() {
            if *x == *val {
                amount += 1;
            }
        }
        amount
    }

    /// Find the index of the given value using binary search.
    /// Note: Assumes that elements in the span are sorted. Otherwise, use find() instead.
    /// (`Comparator = Comparator<T>` by default: [`Comparator::new()`].)
    // @godot-symbol: Span::bisect(const T &, bool, Comparator) const
    pub fn bisect<C: Compare<T>>(&self, value: &T, before: bool, compare: C) -> u64 {
        let s = self.as_slice();
        let mut lo: u64 = 0;
        let mut hi: u64 = self.size();
        if before {
            while lo < hi {
                let mid = (lo + hi) / 2;
                if compare.compare(&s[mid as usize], value) {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
        } else {
            while lo < hi {
                let mid = (lo + hi) / 2;
                if compare.compare(value, &s[mid as usize]) {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
        }
        lo
    }

    /// `bisect` with the default comparator (`p_a < p_b`).
    #[inline]
    pub fn bisect_default(&self, value: &T, before: bool) -> u64
    where
        T: PartialOrd,
    {
        self.bisect(value, before, Comparator::<T>::new())
    }

    /// The caller is responsible to ensure size() > 0 (`DEV_ASSERT`).
    // @godot-symbol: Span::max() const
    pub fn max(&self) -> T
    where
        T: Clone + PartialOrd,
    {
        crate::dev_assert!(self.size() > 0 => "size() > 0");
        let s = self.as_slice();
        // ADR-0024: on an empty span, without DEV_ENABLED, the C++ reads `_ptr[0]` (UB: a
        // null pointer or past the end); the Rust slice index panics instead.
        let mut max_val = s[0].clone();
        for x in &s[1..] {
            if *x > max_val {
                max_val = x.clone();
            }
        }
        max_val
    }
}

impl<'a, T: SpanStringChar> Span<'a, T> {
    /// `Span(const T (&p_array)[N])` when `T` is a C++ character type
    /// (`Span::is_string`: `char`, `char16_t`, `char32_t`, `wchar_t`): cuts off the `\0`
    /// terminator implicitly added to string literals (any final `\0`). Rust cannot read
    /// this from `T` (`char32_t` is `u32`, like `uint32_t`): the caller picks this
    /// constructor for a C++ character type and [`Span::from_array`] otherwise.
    // @godot-symbol: Span::is_string
    #[inline]
    pub fn from_string_literal<const N: usize>(array: &'a [T; N]) -> Self {
        let mut s = Self::from_array(array);
        if N > 0 && array[N - 1] == T::NUL {
            s._len -= 1;
        }
        s
    }
}

/// `operator[]`: `CRASH_COND(p_idx >= _len)` (Span subscripts sanity check the bounds to
/// avoid undefined behavior). The `CRASH_COND` is written out to name the function
/// `operator[]`, as the C++ `FUNCTION_STR` does (ADR-0012).
impl<T> core::ops::Index<u64> for Span<'_, T> {
    type Output = T;
    // @godot-symbol: Span::operator[](uint64_t) const
    #[inline]
    fn index(&self, idx: u64) -> &T {
        if crate::typedefs::unlikely(idx >= self._len) {
            _err_print_error(
                "operator[]",
                file!(),
                line!() as i32,
                "FATAL: Condition \"p_idx >= _len\" is true.",
                "",
                false,
                ErrorHandlerType::ErrHandlerError,
            );
            crate::error::error_macros::_err_flush_stdout();
            crate::error::error_macros::GENERATE_TRAP();
        }
        &self.as_slice()[idx as usize]
    }
}

impl<'a, T> IntoIterator for Span<'a, T> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;
    /// The range of `begin()` and `end()`.
    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

/// `p_lhs.size() == p_rhs.size() && are_spans_equal(...)`; `!=` is its negation.
impl<LHS: SpanEq<RHS>, RHS> PartialEq<Span<'_, RHS>> for Span<'_, LHS> {
    // @godot-symbol: operator==(const Span<LHS> &, const Span<RHS> &)
    fn eq(&self, rhs: &Span<'_, RHS>) -> bool {
        // SAFETY: both spans hold `size()` readable elements.
        self.size() == rhs.size()
            && unsafe { are_spans_equal(self.ptr(), rhs.ptr(), self.size() as usize) }
    }
}
// @godot-symbol: operator!=(const Span<LHS> &, const Span<RHS> &)
// (`PartialEq::ne`: `!(p_lhs == p_rhs)`.)
