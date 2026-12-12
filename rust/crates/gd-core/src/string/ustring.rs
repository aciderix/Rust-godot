//! Port of `core/string/ustring.h` / `ustring.cpp`: `String` (UTF-32 text with copy-on-write
//! semantics), `CharStringT` (`CharString`, `Char16String`), `CharProxy` and the C string
//! utilities — IN PROGRESS, by families of symbols (port/JOURNAL.md, suite 13). Ported so
//! far: the base (constructors, size and access, comparisons, concatenation, hashing) and
//! the search functions (`substr`, `find*`, `begins_with`, `count*`, `match`, …).
//!
//! - **Representation** (ADR-0026): `String { _cowdata: CowData<char32_t> }` holds the
//!   characters then a terminating `0`; `size()` counts it, `length() = size() - 1`, an
//!   empty string has no buffer. Same memory, sizes and sharing as in C++.
//! - **C strings** (ADR-0026 §3): `const char *` is `&CStr` (`c"..."`); `const char32_t *`
//!   is `&[char32_t]` and `const wchar_t *` is `&[wchar_t]`, read up to the first `0` or the
//!   end of the slice. A pointer parameter that the C++ tests for null is an `Option`
//!   (`None` for `nullptr`); the others cannot be null in C++ either. A pointer and a length
//!   (`const char *p_cstr, int p_len`) is a slice, its length converted to `int` as at the
//!   C++ call sites. `char` is `c_char`: signed on x86, unsigned on ARM, as in C++, where
//!   it matters in the conversions to `char32_t` (`str_compare`).
//! - **Own buffer**: where the C++ walks `get_data()` up to its terminating `0`, the Rust
//!   reads the `size()` characters (or the static `_null` of an empty string) up to the
//!   first `0` or their end: the same rule as for a C string parameter (ADR-0026 §3). A
//!   correct string always ends with its `0`; only a caller that overwrites it (`set`,
//!   `ptrw`) can observe the difference, where the C++ reads past the buffer.
//! - **Unchecked resizes** (ADR-0024): the C++ writes after `resize_uninitialized` without
//!   checking its result. The resize fails only when the allocation fails (CowData prints
//!   its error first); the C++ then writes past the buffer (undefined behavior). The Rust
//!   writes through a bounds-checked slice (`_buffer_mut`) and panics instead.
//! - **Uninitialized characters**: `resize_uninitialized` initializes the new characters to
//!   `0` (ADR-0025), where the C++ leaves them indeterminate until the caller writes them.
//! - **Overloads** (ADR-0005): the operators are `std::ops` / `PartialEq` / `PartialOrd`
//!   implementations where they take a non-null argument; the overloads that accept
//!   `nullptr` are named methods with an `Option` (`add_assign_cstr`, …), and the operator
//!   traits call them with `Some`. The copy and move assignments are `assign` /
//!   `assign_move` (also `Clone::clone_from`), the move constructor is `take`.
//! - **Waiting functions** (ADR-0019): the functions whose error paths report through
//!   `print_unicode_error` (`vformat`, Variant; `print_error`, OS) wait, with their callers.
//!   A caller whose arguments cannot reach that path is ported (ADR-0027) and says why at
//!   the call.
// @godot-unit: core/string/ustring

use crate::error::Error;
use crate::os::memory::{is_trivially_constructible, is_trivially_copyable, memnew_result};
use crate::string::char_utils::is_unicode_upper_case;
use crate::string::ucaps::{_find_lower, _find_upper};
use crate::templates::cowdata::CowData;
use crate::templates::span::Span;
use crate::templates::vector::Vector;
use crate::typedefs::{Compare, char32_t, is_zero_constructible, unlikely};
use core::cmp::Ordering;
use core::ffi::{CStr, c_char};
use core::fmt;
use core::marker::PhantomData;
use core::ops::{Add, AddAssign, Index};

/// C++ `char16_t` (a builtin type): UTF-16 code units.
#[allow(non_camel_case_types)]
pub type char16_t = u16;

/// C++ `wchar_t`: 16 bits, read as UTF-16, under Windows (`WINDOWS_ENABLED`); 32 bits, read
/// as UTF-32, elsewhere.
#[cfg(windows)]
#[allow(non_camel_case_types)]
pub type wchar_t = u16;
/// C++ `wchar_t`: 16 bits, read as UTF-16, under Windows (`WINDOWS_ENABLED`); 32 bits, read
/// as UTF-32, elsewhere.
#[cfg(not(windows))]
#[allow(non_camel_case_types)]
pub type wchar_t = u32;

/// The C++ character types (`char`, `char16_t`, `char32_t`; `wchar_t` is one of the last
/// two): the element types of `CharStringT` and `CharProxy`, and the sides of
/// [`str_compare`].
pub trait StrChar:
    Copy
    + Eq
    + Default
    + is_trivially_copyable
    + is_trivially_constructible
    + is_zero_constructible
    + memnew_result
    + 'static
{
    /// `0`, the terminating character.
    const NUL: Self;
    /// The implicit C++ conversion to `char32_t`, modulo 2^32 (a negative `char` is
    /// sign-extended).
    fn to_char32(self) -> char32_t;
    /// A `0` that lives as long as the program: the `static constexpr T _null = 0` that the
    /// C++ returns for an empty string.
    fn null_ref() -> &'static Self;
}
macro_rules! str_char {
    ($($t:ty),*) => { $(
        impl StrChar for $t {
            const NUL: Self = 0;
            #[inline(always)]
            fn to_char32(self) -> char32_t {
                self as char32_t
            }
            #[inline(always)]
            fn null_ref() -> &'static Self {
                static NULL: $t = 0;
                &NULL
            }
        }
    )* };
}
str_char!(c_char, char16_t, char32_t);

/// The characters of a C string, its terminating `0` included, as `c_char`s (the C++
/// `const char *` seen by the functions that take a `const T *`).
#[inline]
pub fn cstr_chars(cstr: &CStr) -> &[c_char] {
    let bytes = cstr.to_bytes_with_nul();
    // SAFETY: `c_char` and `u8` have the same size and alignment, and every bit pattern is
    // valid for both.
    unsafe { core::slice::from_raw_parts(bytes.as_ptr().cast::<c_char>(), bytes.len()) }
}

/// The character at `index` of a bounded C string: `0` past its end (ADR-0026 §3).
#[inline(always)]
fn at<T: StrChar>(str: &[T], index: usize) -> T {
    match str.get(index) {
        Some(&c) => c,
        None => T::NUL,
    }
}

// ---------------------------------------------------------------------------------------
// Utility functions

/// `strlen(const char16_t *)`: the characters before the first `0`, or before the end of the
/// slice (ADR-0026 §3).
// @godot-symbol: strlen(const char16_t *)
pub const fn strlen_char16(str: &[char16_t]) -> usize {
    let mut ptr = 0;
    while ptr < str.len() && str[ptr] != 0 {
        ptr += 1;
    }
    ptr
}

/// `strlen(const char32_t *)`: the characters before the first `0`, or before the end of the
/// slice (ADR-0026 §3).
// @godot-symbol: strlen(const char32_t *)
pub const fn strlen_char32(str: &[char32_t]) -> usize {
    let mut ptr = 0;
    while ptr < str.len() && str[ptr] != 0 {
        ptr += 1;
    }
    ptr
}

/// `strlen(const wchar_t *)`; depends on the platform.
// @godot-symbol: strlen(const wchar_t *)
pub const fn strlen_wchar(str: &[wchar_t]) -> usize {
    #[cfg(windows)]
    {
        // wchar_t is 16-bit
        strlen_char16(str)
    }
    #[cfg(not(windows))]
    {
        // wchar_t is 32-bit
        strlen_char32(str)
    }
}

/// `strnlen(const char16_t *, size_t)`: at most `clip_to_len` characters before the first
/// `0` (or the end of the slice, ADR-0026 §3).
// @godot-symbol: strnlen(const char16_t *, size_t)
pub const fn strnlen_char16(str: &[char16_t], clip_to_len: usize) -> usize {
    let mut len = 0;
    while len < clip_to_len && len < str.len() && str[len] != 0 {
        len += 1;
    }
    len
}

/// `strnlen(const char32_t *, size_t)`: at most `clip_to_len` characters before the first
/// `0` (or the end of the slice, ADR-0026 §3).
// @godot-symbol: strnlen(const char32_t *, size_t)
pub const fn strnlen_char32(str: &[char32_t], clip_to_len: usize) -> usize {
    let mut len = 0;
    while len < clip_to_len && len < str.len() && str[len] != 0 {
        len += 1;
    }
    len
}

/// `strnlen(const wchar_t *, size_t)`; depends on the platform.
// @godot-symbol: strnlen(const wchar_t *, size_t)
pub const fn strnlen_wchar(str: &[wchar_t], clip_to_len: usize) -> usize {
    #[cfg(windows)]
    {
        // wchar_t is 16-bit
        strnlen_char16(str, clip_to_len)
    }
    #[cfg(not(windows))]
    {
        // wchar_t is 32-bit
        strnlen_char32(str, clip_to_len)
    }
}

/// `str_compare(const L *, const R *)`: `l - r` (as `int64_t`, after the conversion of both
/// characters to `char32_t`) at the first position where `l` is `0` or differs from `r`.
/// Each side is a bounded C string (ADR-0026 §3).
// @godot-symbol: str_compare(const L *, const R *)
pub fn str_compare<L: StrChar, R: StrChar>(left: &[L], right: &[R]) -> i64 {
    let mut i = 0;
    loop {
        let l = at(left, i).to_char32();
        let r = at(right, i).to_char32();

        if l == 0 || l != r {
            return l as i64 - r as i64;
        }

        i += 1;
    }
}

// ---------------------------------------------------------------------------------------
// CharProxy

/// `template <typename T> class CharProxy`: what the non-const `operator[]` of `String` and
/// `CharStringT` returns. Like the C++ reference, it designates the `CowData` through a
/// pointer, so that copies of a proxy can coexist; the lifetime keeps the string borrowed.
// @godot-symbol: CharProxy
pub struct CharProxy<'a, T> {
    // @godot-symbol: CharProxy::_index
    _index: i32,
    // @godot-symbol: CharProxy::_cowdata
    _cowdata: *mut CowData<T>,
    _marker: PhantomData<&'a mut CowData<T>>,
}

// `static constexpr T _null = 0;`: `StrChar::null_ref`.
// @godot-symbol: CharProxy::_null

impl<'a, T: StrChar> CharProxy<'a, T> {
    // @godot-symbol: CharProxy::CharProxy<T>(const int &, CowData<T> &)
    #[inline(always)]
    fn new(index: i32, cowdata: &'a mut CowData<T>) -> Self {
        CharProxy {
            _index: index,
            _cowdata: cowdata,
            _marker: PhantomData,
        }
    }

    /// `operator T() const`: the character, or `0` at `size()` (the terminating position of
    /// an empty string included); any other bad index crashes in `CowData::get`.
    // @godot-symbol: CharProxy::operator type-parameter-0-0() const
    #[inline(always)]
    pub fn get(&self) -> T {
        // SAFETY: the `CowData` outlives `'a`, and no reference to it is held across calls.
        let cowdata = unsafe { &*self._cowdata };
        if unlikely(self._index as i64 == cowdata.size()) {
            return *T::null_ref();
        }

        *cowdata.get(self._index as i64)
    }

    /// `operator&() const`: the address of the character (not checked, not forked).
    // @godot-symbol: CharProxy::operator&() const
    #[inline(always)]
    pub fn as_ptr(&self) -> *const T {
        // SAFETY: as in `get`.
        let cowdata = unsafe { &*self._cowdata };
        cowdata.ptr().wrapping_offset(self._index as isize)
    }

    /// `operator=(const T &) const`: `CowData::set` (checks the index, forks).
    // @godot-symbol: CharProxy::operator=(const T &) const
    #[inline(always)]
    pub fn set(&self, other: &T) {
        // SAFETY: as in `get`.
        let cowdata = unsafe { &mut *self._cowdata };
        cowdata.set(self._index as i64, other);
    }

    /// `operator=(const CharProxy<T> &) const`: sets the character that `other` reads.
    // @godot-symbol: CharProxy::operator=(const CharProxy<T> &) const
    #[inline(always)]
    pub fn assign(&self, other: &CharProxy<'_, T>) {
        let value = other.get();
        // SAFETY: as in `get`.
        let cowdata = unsafe { &mut *self._cowdata };
        cowdata.set(self._index as i64, &value);
    }
}

impl<T> Clone for CharProxy<'_, T> {
    // @godot-symbol: CharProxy::CharProxy<T>(const CharProxy<T> &)
    #[inline(always)]
    fn clone(&self) -> Self {
        CharProxy {
            _index: self._index,
            _cowdata: self._cowdata,
            _marker: PhantomData,
        }
    }
}

// ---------------------------------------------------------------------------------------
// CharStringT

/// `template <typename T> class CharStringT`: a generalized string with copy-on-write
/// semantics (characters, then a terminating `0`); most users use [`CharString`] or
/// [`Char16String`].
// @godot-symbol: CharStringT
pub struct CharStringT<T> {
    // @godot-symbol: CharStringT::_cowdata
    _cowdata: CowData<T>,
}

/// `using CharString = CharStringT<char>;`
// @godot-symbol: CharString
pub type CharString = CharStringT<c_char>;
/// `using Char16String = CharStringT<char16_t>;`
// @godot-symbol: Char16String
pub type Char16String = CharStringT<char16_t>;

// `static constexpr T _null = 0;`: `StrChar::null_ref`.
// @godot-symbol: CharStringT::_null

impl<T> CharStringT<T> {
    /// `CharStringT() = default`: empty, no buffer.
    // @godot-symbol: CharStringT::CharStringT<T>()
    #[inline(always)]
    pub const fn new() -> Self {
        CharStringT {
            _cowdata: CowData::new(),
        }
    }
}

impl<T: StrChar> CharStringT<T> {
    /// The `CowData` (for tests that check the buffer sharing).
    #[doc(hidden)]
    pub fn _cowdata(&self) -> &CowData<T> {
        &self._cowdata
    }

    // @godot-symbol: CharStringT::ptrw() [[clang::lifetimebound]]
    #[inline(always)]
    pub fn ptrw(&mut self) -> *mut T {
        self._cowdata.ptrw()
    }

    // @godot-symbol: CharStringT::ptr() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn ptr(&self) -> *const T {
        self._cowdata.ptr()
    }

    /// The characters, or a static `0` for an empty string.
    // @godot-symbol: CharStringT::get_data() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn get_data(&self) -> *const T {
        if self.size() != 0 {
            self.ptr()
        } else {
            T::null_ref()
        }
    }

    /// What `get_data()` points to, as a slice: the `size()` characters (the terminating `0`
    /// included), or the static `0` of an empty string.
    #[inline]
    pub fn get_data_slice(&self) -> &[T] {
        if self._cowdata.size() == 0 {
            core::slice::from_ref(T::null_ref())
        } else {
            self._cowdata.as_span().as_slice()
        }
    }

    /// The characters, writable (forks a shared buffer), as a bounds-checked slice: see the
    /// module notes on unchecked resizes (ADR-0024).
    #[inline]
    fn _buffer_mut(&mut self) -> &mut [T] {
        let size = self._cowdata.size() as usize;
        let ptr = self._cowdata.ptrw();
        if size == 0 {
            &mut []
        } else {
            // SAFETY: our sole buffer holds `size` initialized elements (ADR-0025).
            unsafe { core::slice::from_raw_parts_mut(ptr, size) }
        }
    }

    /// The number of characters in the buffer, including the terminating NUL character. In
    /// most cases, `length()` should be used instead.
    // @godot-symbol: CharStringT::size() const
    #[inline(always)]
    pub fn size(&self) -> i32 {
        self._cowdata.size() as i32
    }

    /// The number of characters in the string (excluding the terminating NUL character).
    // @godot-symbol: CharStringT::length() const
    #[inline(always)]
    pub fn length(&self) -> i32 {
        if self.size() != 0 { self.size() - 1 } else { 0 }
    }

    // @godot-symbol: CharStringT::is_empty() const
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.length() == 0
    }

    /// `operator Span<T>() const`: the `length()` characters.
    // @godot-symbol: CharStringT::operator Span<type-parameter-0-0>() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn as_span(&self) -> Span<'_, T> {
        // SAFETY: the buffer holds `length()` characters (null and 0 when empty).
        unsafe { Span::from_raw(self.ptr(), self.length() as u64) }
    }

    // @godot-symbol: CharStringT::span() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn span(&self) -> Span<'_, T> {
        // SAFETY: as in `as_span`.
        unsafe { Span::from_raw(self.ptr(), self.length() as u64) }
    }

    /// Resizes the string. The given size must include the null terminator. New characters
    /// are `0` (ADR-0025; uninitialized in C++), and should be set by the caller.
    // @godot-symbol: CharStringT::resize_uninitialized(int64_t)
    #[inline(always)]
    pub fn resize_uninitialized(&mut self, size: i64) -> Error {
        self._cowdata.resize::<false>(size)
    }

    // @godot-symbol: CharStringT::get(int) const
    #[inline(always)]
    pub fn get(&self, index: i32) -> T {
        *self._cowdata.get(index as i64)
    }

    // @godot-symbol: CharStringT::set(int, const T &)
    #[inline(always)]
    pub fn set(&mut self, index: i32, elem: &T) {
        self._cowdata.set(index as i64, elem);
    }

    /// The non-const `operator[]`: a [`CharProxy`] on the character.
    // @godot-symbol: CharStringT::operator[](int)
    #[inline(always)]
    pub fn proxy(&mut self, index: i32) -> CharProxy<'_, T> {
        CharProxy::new(index, &mut self._cowdata)
    }

    /// `CharStringT(CharStringT &&p_str)`: takes the buffer and leaves `from` empty.
    // @godot-symbol: CharStringT::CharStringT<T>(CharStringT<T> &&)
    #[inline(always)]
    pub fn take(from: &mut Self) -> Self {
        CharStringT {
            _cowdata: CowData::take(&mut from._cowdata),
        }
    }

    /// `operator=(const CharStringT &p_str)`: shares the buffer of `str`.
    // @godot-symbol: CharStringT::operator=(const CharStringT<T> &)
    #[inline(always)]
    pub fn assign(&mut self, str: &Self) {
        self._cowdata.assign(&str._cowdata);
    }

    /// `operator=(CharStringT &&p_str)`: takes the buffer of `str` and leaves it empty.
    // @godot-symbol: CharStringT::operator=(CharStringT<T> &&)
    #[inline(always)]
    pub fn assign_move(&mut self, str: &mut Self) {
        self._cowdata.assign_move(&mut str._cowdata);
    }

    /// `CharStringT(const T *p_cstr)`: a copy of the C string (`None` for `nullptr`).
    // @godot-symbol: CharStringT::CharStringT<T>(const T *)
    #[inline(always)]
    pub fn from_cstr(cstr: Option<&[T]>) -> Self {
        let mut s = Self::new();
        s.copy_from(cstr);
        s
    }

    /// `operator=(const T *p_cstr)`: a copy of the C string (`None` for `nullptr`, which
    /// empties the string).
    // @godot-symbol: CharStringT::operator=(const T *)
    #[inline(always)]
    pub fn assign_cstr(&mut self, cstr: Option<&[T]>) {
        self.copy_from(cstr);
    }

    // @godot-symbol: CharStringT::copy_from(const T *)
    fn copy_from(&mut self, cstr: Option<&[T]>) {
        let Some(cstr) = cstr else {
            let _ = self.resize_uninitialized(0);
            return;
        };

        let mut len = cstr.iter().position(|&c| c == T::NUL).unwrap_or(cstr.len());
        if len == 0 {
            let _ = self.resize_uninitialized(0);
            return;
        }

        len += 1;
        let err = self.resize_uninitialized(len as i64); // include terminating null char.

        crate::err_fail_cond_msg!(err != Error::Ok => "err != OK", "Failed to copy C-string.");

        // `memcpy(ptrw(), p_cstr, len * sizeof(T))`: the characters and their terminating
        // `0`, which a bounded C string may leave implicit (ADR-0026 §3).
        let dst = self._buffer_mut();
        dst[..len - 1].copy_from_slice(&cstr[..len - 1]);
        dst[len - 1] = T::NUL;
    }

    /// `operator<`: an empty string is less than any other; else `str_compare` of the data.
    #[inline]
    fn _lt(&self, other: &Self) -> bool {
        if self.length() == 0 {
            return other.length() != 0;
        }
        str_compare(self.get_data_slice(), other.get_data_slice()) < 0
    }
}

/// `uint32_t hash() const { return hash_djb2(get_data()); }`: only `CharString` has it (the
/// C++ member does not compile for another `T`, as no other `hash_djb2` overload exists).
impl CharStringT<c_char> {
    // @godot-symbol: CharStringT::hash() const
    pub fn hash(&self) -> u32 {
        let data = self.get_data_slice();
        // SAFETY: `c_char` and `u8` have the same size and alignment.
        let bytes = unsafe { core::slice::from_raw_parts(data.as_ptr().cast::<u8>(), data.len()) };
        match CStr::from_bytes_until_nul(bytes) {
            Ok(cstr) => crate::templates::hashfuncs::hash_djb2(cstr),
            Err(_) => {
                // No terminating `0` (overwritten by the caller): the end of the buffer ends
                // the C string (ADR-0026 §3).
                let mut terminated = bytes.to_vec();
                terminated.push(0);
                crate::templates::hashfuncs::hash_djb2(
                    CStr::from_bytes_with_nul(&terminated).unwrap(),
                )
            }
        }
    }
}

impl<T> Default for CharStringT<T> {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Clone for CharStringT<T> {
    // @godot-symbol: CharStringT::CharStringT<T>(const CharStringT<T> &)
    #[inline(always)]
    fn clone(&self) -> Self {
        CharStringT {
            _cowdata: self._cowdata.clone(),
        }
    }

    /// `operator=(const CharStringT &)`.
    #[inline(always)]
    fn clone_from(&mut self, source: &Self) {
        self._cowdata.assign(&source._cowdata);
    }
}

/// `const T &operator[](int p_index) const`: `0` at `size()`; any other bad index crashes in
/// `CowData::get`.
impl<T: StrChar> Index<i32> for CharStringT<T> {
    type Output = T;
    // @godot-symbol: CharStringT::operator[](int) const
    #[inline(always)]
    fn index(&self, index: i32) -> &T {
        if unlikely(index as i64 == self._cowdata.size()) {
            return T::null_ref();
        }
        self._cowdata.get(index as i64)
    }
}

/// `operator==`: the same characters (`span() == p_other.span()`); `!=` is its negation.
impl<T: StrChar> PartialEq for CharStringT<T> {
    // @godot-symbol: CharStringT::operator==(const CharStringT<T> &) const
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.span() == other.span()
    }
}
// @godot-symbol: CharStringT::operator!=(const CharStringT<T> &) const
// (`PartialEq::ne`: `!(*this == p_other)`.)
impl<T: StrChar> Eq for CharStringT<T> {}

/// `operator<` (the only ordering operator of the C++ class): `partial_cmp` derives the
/// order from it (`Less`, `Greater`, else `Equal`, as `Comparator` sees it).
impl<T: StrChar> PartialOrd for CharStringT<T> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(if self._lt(other) {
            Ordering::Less
        } else if other._lt(self) {
            Ordering::Greater
        } else {
            Ordering::Equal
        })
    }
    // @godot-symbol: CharStringT::operator<(const CharStringT<T> &) const
    #[inline(always)]
    fn lt(&self, other: &Self) -> bool {
        self._lt(other)
    }
}

/// `operator+=(T p_char)`: appends one character.
impl<T: StrChar> AddAssign<T> for CharStringT<T> {
    // @godot-symbol: CharStringT::operator+=(T)
    #[inline]
    fn add_assign(&mut self, char: T) {
        let lhs_len = self.length();
        let _ = self.resize_uninitialized(lhs_len as i64 + 2);

        let dst = self._buffer_mut();
        dst[lhs_len as usize] = char;
        dst[lhs_len as usize + 1] = T::NUL;
    }
}

impl From<&CStr> for CharString {
    /// `CharString(const char *)` of a non-null C string.
    #[inline]
    fn from(cstr: &CStr) -> Self {
        CharString::from_cstr(Some(cstr_chars(cstr)))
    }
}

impl<'a, T: StrChar> From<&'a CharStringT<T>> for Span<'a, T> {
    /// `operator Span<T>() const`.
    #[inline(always)]
    fn from(s: &'a CharStringT<T>) -> Span<'a, T> {
        s.as_span()
    }
}

// SAFETY: zero-constructing a CharStringT initializes its `CowData` pointer to null (empty).
// @godot-symbol: is_zero_constructible<CharStringT<T>>
unsafe impl<T> is_zero_constructible for CharStringT<T> {
    const VALUE: bool = true;
}
// SAFETY: not trivially copyable (a copy takes a reference to the buffer).
unsafe impl<T> is_trivially_copyable for CharStringT<T> {
    const VALUE: bool = false;
}
// SAFETY: not trivially constructible (it has drop glue).
unsafe impl<T> is_trivially_constructible for CharStringT<T> {
    const VALUE: bool = false;
}
crate::memnew_result_primary!(impl<T> CharStringT<T>);

// ---------------------------------------------------------------------------------------
// String

/// `class String`: UTF-32 Unicode text with copy-on-write semantics.
// @godot-symbol: String
pub struct String {
    // @godot-symbol: String::_cowdata
    _cowdata: CowData<char32_t>,
}

/// `static constexpr char32_t _null = 0;`
// @godot-symbol: String::_null
static _NULL: char32_t = 0;

impl String {
    /// `static constexpr char32_t _replacement_char = 0xfffd;` (private in C++; used by the
    /// functions that replace invalid characters).
    // @godot-symbol: String::_replacement_char
    #[doc(hidden)]
    #[allow(non_upper_case_globals)]
    pub const _replacement_char: char32_t = 0xfffd;

    /// `static const String EMPTY;`: an empty string (it has no buffer, so every copy is the
    /// same value).
    // @godot-symbol: String::EMPTY
    pub const EMPTY: String = String::new();

    /// `enum { npos = -1 }`: for "some" compatibility with `std::string`.
    // @godot-symbol: String::npos
    #[allow(non_upper_case_globals)]
    pub const npos: i32 = -1;

    /// `constexpr String()`: empty, no buffer.
    // @godot-symbol: String::String()
    #[inline(always)]
    pub const fn new() -> Self {
        String {
            _cowdata: CowData::new(),
        }
    }

    /// The `CowData` (for tests that check the buffer sharing).
    #[doc(hidden)]
    pub fn _cowdata(&self) -> &CowData<char32_t> {
        &self._cowdata
    }

    /// `String(String &&p_str)`: takes the buffer and leaves `from` empty.
    // @godot-symbol: String::String(String &&) noexcept(false)
    #[inline(always)]
    pub fn take(from: &mut String) -> Self {
        String {
            _cowdata: CowData::take(&mut from._cowdata),
        }
    }

    /// `operator=(const String &p_str)`: shares the buffer of `str`.
    // @godot-symbol: String::operator=(const String &)
    #[inline(always)]
    pub fn assign(&mut self, str: &String) {
        self._cowdata.assign(&str._cowdata);
    }

    /// `operator=(String &&p_str)`: takes the buffer of `str` and leaves it empty.
    // @godot-symbol: String::operator=(String &&)
    #[inline(always)]
    pub fn assign_move(&mut self, str: &mut String) {
        self._cowdata.assign_move(&mut str._cowdata);
    }

    // @godot-symbol: String::ptrw() [[clang::lifetimebound]]
    #[inline(always)]
    pub fn ptrw(&mut self) -> *mut char32_t {
        self._cowdata.ptrw()
    }

    // @godot-symbol: String::ptr() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn ptr(&self) -> *const char32_t {
        self._cowdata.ptr()
    }

    /// The characters, or the static `0` of an empty string.
    // @godot-symbol: String::get_data() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn get_data(&self) -> *const char32_t {
        if self.size() != 0 { self.ptr() } else { &_NULL }
    }

    /// What `get_data()` points to, as a slice: the `size()` characters (the terminating `0`
    /// included), or the static `0` of an empty string.
    #[inline]
    pub fn get_data_slice(&self) -> &[char32_t] {
        if self._cowdata.size() == 0 {
            core::slice::from_ref(&_NULL)
        } else {
            self._cowdata.as_span().as_slice()
        }
    }

    /// The characters, writable (`ptrw()` forks a shared buffer), as a bounds-checked slice
    /// of `size()` elements: see the module notes on unchecked resizes (ADR-0024).
    #[inline]
    fn _buffer_mut(&mut self) -> &mut [char32_t] {
        let size = self._cowdata.size() as usize;
        let ptr = self._cowdata.ptrw();
        if size == 0 {
            &mut []
        } else {
            // SAFETY: our sole buffer holds `size` initialized characters (ADR-0025).
            unsafe { core::slice::from_raw_parts_mut(ptr, size) }
        }
    }

    /// The number of characters in the buffer, including the terminating NUL character. In
    /// most cases, `length()` should be used instead.
    // @godot-symbol: String::size() const
    #[inline(always)]
    pub fn size(&self) -> i32 {
        self._cowdata.size() as i32
    }

    /// The number of characters in the string (excluding the terminating NUL character).
    // @godot-symbol: String::length() const
    #[inline(always)]
    pub fn length(&self) -> i32 {
        if self.size() != 0 { self.size() - 1 } else { 0 }
    }

    // @godot-symbol: String::is_empty() const
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.length() == 0
    }

    /// `operator Span<char32_t>() const`: the `length()` characters.
    // @godot-symbol: String::operator Span() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn as_span(&self) -> Span<'_, char32_t> {
        // SAFETY: the buffer holds `length()` characters (null and 0 when empty).
        unsafe { Span::from_raw(self.ptr(), self.length() as u64) }
    }

    // @godot-symbol: String::span() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn span(&self) -> Span<'_, char32_t> {
        // SAFETY: as in `as_span`.
        unsafe { Span::from_raw(self.ptr(), self.length() as u64) }
    }

    // @godot-symbol: String::remove_at(int)
    #[inline(always)]
    pub fn remove_at(&mut self, index: i32) {
        self._cowdata.remove_at(index as i64);
    }

    // @godot-symbol: String::clear()
    #[inline(always)]
    pub fn clear(&mut self) {
        let _ = self.resize_uninitialized(0);
    }

    // @godot-symbol: String::get(int) const
    #[inline(always)]
    pub fn get(&self, index: i32) -> char32_t {
        *self._cowdata.get(index as i64)
    }

    // @godot-symbol: String::set(int, const char32_t &)
    #[inline(always)]
    pub fn set(&mut self, index: i32, elem: &char32_t) {
        self._cowdata.set(index as i64, elem);
    }

    /// Resizes the string. The given size must include the null terminator. New characters
    /// are `0` (ADR-0025; uninitialized in C++), and should be set by the caller.
    // @godot-symbol: String::resize_uninitialized(int64_t)
    #[inline(always)]
    pub fn resize_uninitialized(&mut self, size: i64) -> Error {
        self._cowdata.resize::<false>(size)
    }

    /// The non-const `operator[]`: a [`CharProxy`] on the character.
    // @godot-symbol: String::operator[](int)
    #[inline(always)]
    pub fn proxy(&mut self, index: i32) -> CharProxy<'_, char32_t> {
        CharProxy::new(index, &mut self._cowdata)
    }

    /// The character at `idx`, or `0` with an error when `idx` is not in `[0, length())`.
    // @godot-symbol: String::unicode_at(int) const
    pub fn unicode_at(&self, idx: i32) -> char32_t {
        crate::err_fail_index_v!(idx => "p_idx", self.length() => "length()", 0);
        self[idx]
    }

    // --- C strings ---------------------------------------------------------------------

    /// `append_latin1(const Span<char> &)` without its NUL path, for callers whose
    /// characters cannot be `0` (ADR-0027; the full function waits for `print_unicode_error`).
    fn _append_latin1_without_nul(&mut self, cstr: &[u8]) {
        if cstr.is_empty() {
            return;
        }

        let prev_length = self.length();
        let _ = self.resize_uninitialized(
            (prev_length as u64)
                .wrapping_add(cstr.len() as u64)
                .wrapping_add(1) as i64,
        ); // include 0

        let dst = &mut self._buffer_mut()[prev_length as usize..];
        for (d, &s) in dst.iter_mut().zip(cstr) {
            *d = s as char32_t;
        }
        dst[cstr.len()] = 0;
    }

    /// NULL-terminated C string copy (`None` for `nullptr`).
    // @godot-symbol: String::append_latin1(const char *)
    #[inline]
    fn append_latin1_cstr(&mut self, cstr: Option<&CStr>) {
        // `append_latin1(Span(p_cstr, p_cstr ? strlen(p_cstr) : 0))`. ADR-0027: the span
        // stops before the terminating NUL, so the NUL path of `append_latin1` is
        // unreachable.
        self._append_latin1_without_nul(match cstr {
            Some(cstr) => cstr.to_bytes(),
            None => &[],
        });
    }

    /// `String(const char *p_cstr)`: the Latin-1 C string (`None` for `nullptr`, which gives
    /// an empty string).
    // @godot-symbol: String::String(const char *)
    #[inline]
    pub fn from_cstr(cstr: Option<&CStr>) -> Self {
        let mut s = String::new();
        s.append_latin1_cstr(cstr);
        s
    }

    /// `operator=(const char *p_cstr)`: `clear()`, then the Latin-1 C string.
    // @godot-symbol: String::operator=(const char *)
    #[inline]
    pub fn assign_cstr(&mut self, cstr: Option<&CStr>) {
        self.clear();
        self.append_latin1_cstr(cstr);
    }

    /// Like `append_utf32`, but does not check the string for string integrity (and is thus
    /// faster). Prefer this function for conversion from trusted UTF-32 strings.
    // @godot-symbol: String::append_utf32_unchecked(const Span<char32_t> &)
    pub fn append_utf32_unchecked(&mut self, span: Span<'_, char32_t>) {
        if unlikely(span.size() == 0) {
            // Nothing to do when empty. Otherwise, calling `memcpy` with a nullptr would be UB.
            return;
        }
        let prev_length = self.length();
        let _ = self.resize_uninitialized(
            (prev_length as u64)
                .wrapping_add(span.size())
                .wrapping_add(1) as i64,
        ); // + 1 for \0
        let dst = &mut self._buffer_mut()[prev_length as usize..];
        let len = span.size() as usize;
        dst[..len].copy_from_slice(span.as_slice());
        dst[len] = _NULL;
    }

    // @godot-symbol: String::utf32_unchecked(const Span<char32_t> &)
    #[inline]
    pub fn utf32_unchecked(string: Span<'_, char32_t>) -> String {
        let mut s = String::new();
        s.append_utf32_unchecked(string);
        s
    }

    // --- Compatibility operators -------------------------------------------------------

    /// `operator+=(const char *p_str)`: appends the Latin-1 C string (`None` for `nullptr`:
    /// nothing).
    // @godot-symbol: String::operator+=(const char *)
    #[inline]
    pub fn add_assign_cstr(&mut self, str: Option<&CStr>) -> &mut Self {
        self.append_latin1_cstr(str);
        self
    }

    /// `operator+(const char *p_str) const`: a copy with the Latin-1 C string appended.
    // @godot-symbol: String::operator+(const char *) const
    #[inline]
    pub fn add_cstr(&self, str: Option<&CStr>) -> String {
        let mut res = self.clone();
        res.add_assign_cstr(str);
        res
    }

    /// `operator==(const char32_t *p_str) const`: the same characters as the UTF-32 C string.
    // @godot-symbol: String::operator==(const char32_t *) const
    #[inline]
    pub fn eq_char32(&self, str: &[char32_t]) -> bool {
        // Compare UTF-32 encoded c-string.
        self.span() == Span::from_slice(&str[..strlen_char32(str)])
    }

    /// `operator!=(const char32_t *p_str) const`.
    // @godot-symbol: String::operator!=(const char32_t *) const
    #[inline]
    pub fn ne_char32(&self, str: &[char32_t]) -> bool {
        !self.eq_char32(str)
    }

    /// `operator<(const char *p_str) const`: `str_compare` of the data with the C string,
    /// whose `char`s convert to `char32_t` as in C++ (sign-extended where `char` is signed).
    // @godot-symbol: String::operator<(const char *) const
    pub fn lt_cstr(&self, str: &CStr) -> bool {
        let str = cstr_chars(str);
        if self.is_empty() && str[0] == 0 {
            return false;
        }
        if self.is_empty() {
            return true;
        }
        str_compare(self.get_data_slice(), str) < 0
    }

    /// `operator<(const char32_t *p_str) const`.
    // @godot-symbol: String::operator<(const char32_t *) const
    pub fn lt_char32(&self, str: &[char32_t]) -> bool {
        if self.is_empty() && at(str, 0) == 0 {
            return false;
        }
        if self.is_empty() {
            return true;
        }

        str_compare(self.get_data_slice(), str) < 0
    }

    /// `-1`, `0` or `1`: compares the characters (`char32_t` values); an empty string is less
    /// than any other.
    // @godot-symbol: String::casecmp_to(const String &) const
    pub fn casecmp_to(&self, str: &String) -> i8 {
        if self.is_empty() && str.is_empty() {
            return 0;
        }
        if self.is_empty() {
            return -1;
        }
        if str.is_empty() {
            return 1;
        }

        let that_str = str.get_data_slice();
        let this_str = self.get_data_slice();

        let mut i = 0;
        loop {
            let (this_c, that_c) = (at(this_str, i), at(that_str, i));
            if that_c == 0 && this_c == 0 {
                // If both strings are at the end, they are equal.
                return 0;
            } else if this_c == 0 {
                // If at the end of this, and not of other, we are less.
                return -1;
            } else if that_c == 0 {
                // If at end of other, and not of this, we are greater.
                return 1;
            } else if this_c < that_c {
                // If current character in this is less, we are less.
                return -1;
            } else if this_c > that_c {
                // If current character in this is greater, we are greater.
                return 1;
            }

            i += 1;
        }
    }

    /// Like [`String::casecmp_to`], on the characters converted by `_find_upper`.
    // @godot-symbol: String::nocasecmp_to(const String &) const
    pub fn nocasecmp_to(&self, str: &String) -> i8 {
        if self.is_empty() && str.is_empty() {
            return 0;
        }
        if self.is_empty() {
            return -1;
        }
        if str.is_empty() {
            return 1;
        }

        let that_str = str.get_data_slice();
        let this_str = self.get_data_slice();

        let mut i = 0;
        loop {
            let (this_c, that_c) = (at(this_str, i), at(that_str, i));
            if that_c == 0 && this_c == 0 {
                // If both strings are at the end, they are equal.
                return 0;
            } else if this_c == 0 {
                // If at the end of this, and not of other, we are less.
                return -1;
            } else if that_c == 0 {
                // If at end of other, and not of this, we are greater.
                return 1;
            } else if _find_upper(this_c as i32) < _find_upper(that_c as i32) {
                // If current character in this is less, we are less.
                return -1;
            } else if _find_upper(this_c as i32) > _find_upper(that_c as i32) {
                // If current character in this is greater, we are greater.
                return 1;
            }

            i += 1;
        }
    }

    /// Whether every character is a Unicode scalar value (no surrogate, at most 0x10ffff).
    // @godot-symbol: String::is_valid_string() const
    pub fn is_valid_string(&self) -> bool {
        let l = self.length();
        let src = self.get_data_slice();
        let mut valid = true;
        for &c in &src[..l as usize] {
            valid = valid && (c < 0xd800 || (c > 0xdfff && c <= 0x10ffff));
        }
        valid
    }

    // --- Hashing -----------------------------------------------------------------------

    /// djb2 (`hash * 33 + c`) of the bytes of a C string, read as unsigned.
    // @godot-symbol: String::hash(const char *)
    pub fn hash_cstr(cstr: &CStr) -> u32 {
        // static_cast: avoid negative values on platforms where char is signed.
        let mut hashv: u32 = 5381;
        for &c in cstr.to_bytes() {
            hashv = (hashv << 5).wrapping_add(hashv).wrapping_add(c as u32); /* hash * 33 + c */
        }

        hashv
    }

    /// djb2 of `p_len` bytes (NULs included), read as unsigned.
    // @godot-symbol: String::hash(const char *, int)
    pub fn hash_cstr_len(cstr: &[c_char]) -> u32 {
        let len = cstr.len() as i32;
        let mut hashv: u32 = 5381;
        for i in 0..len {
            // static_cast: avoid negative values on platforms where char is signed.
            hashv = (hashv << 5)
                .wrapping_add(hashv)
                .wrapping_add(cstr[i as usize] as u8 as u32); /* hash * 33 + c */
        }

        hashv
    }

    /// djb2 of `p_len` wide characters (NULs included), read as unsigned.
    // @godot-symbol: String::hash(const wchar_t *, int)
    #[allow(clippy::unnecessary_cast)] // wchar_t is u32 outside Windows
    pub fn hash_wchar_len(cstr: &[wchar_t]) -> u32 {
        // Avoid negative values on platforms where wchar_t is signed (`wchar_t` is unsigned in
        // Rust, of the size of the C++ type).
        let len = cstr.len() as i32;
        let mut hashv: u32 = 5381;
        for i in 0..len {
            hashv = (hashv << 5)
                .wrapping_add(hashv)
                .wrapping_add(cstr[i as usize] as u32); /* hash * 33 + c */
        }

        hashv
    }

    /// djb2 of a wide C string, read as unsigned.
    // @godot-symbol: String::hash(const wchar_t *)
    #[allow(clippy::unnecessary_cast)] // wchar_t is u32 outside Windows
    pub fn hash_wchar(cstr: &[wchar_t]) -> u32 {
        // Avoid negative values on platforms where wchar_t is signed (`wchar_t` is unsigned in
        // Rust, of the size of the C++ type).
        let mut hashv: u32 = 5381;
        let mut i = 0;
        let mut c = at(cstr, i) as u32;

        while c != 0 {
            hashv = (hashv << 5).wrapping_add(hashv).wrapping_add(c); /* hash * 33 + c */
            i += 1;
            c = at(cstr, i) as u32;
        }

        hashv
    }

    /// djb2 of `p_len` UTF-32 characters (NULs included).
    // @godot-symbol: String::hash(const char32_t *, int)
    pub fn hash_char32_len(cstr: &[char32_t]) -> u32 {
        let len = cstr.len() as i32;
        let mut hashv: u32 = 5381;
        for i in 0..len {
            hashv = (hashv << 5)
                .wrapping_add(hashv)
                .wrapping_add(cstr[i as usize]); /* hash * 33 + c */
        }

        hashv
    }

    /// djb2 of a UTF-32 C string.
    // @godot-symbol: String::hash(const char32_t *)
    pub fn hash_char32(cstr: &[char32_t]) -> u32 {
        let mut hashv: u32 = 5381;
        let mut i = 0;
        let mut c = at(cstr, i);

        while c != 0 {
            hashv = (hashv << 5).wrapping_add(hashv).wrapping_add(c); /* hash * 33 + c */
            i += 1;
            c = at(cstr, i);
        }

        hashv
    }

    /// djb2 of the characters (simple djb2 hashing).
    // @godot-symbol: String::hash() const
    pub fn hash(&self) -> u32 {
        /* simple djb2 hashing */

        let chr = self.get_data_slice();
        let mut hashv: u32 = 5381;
        let mut i = 0;
        let mut c = at(chr, i);

        while c != 0 {
            hashv = (hashv << 5).wrapping_add(hashv).wrapping_add(c); /* hash * 33 + c */
            i += 1;
            c = at(chr, i);
        }

        hashv
    }

    /// djb2 of the characters, on 64 bits.
    // @godot-symbol: String::hash64() const
    pub fn hash64(&self) -> u64 {
        /* simple djb2 hashing */

        let chr = self.get_data_slice();
        let mut hashv: u64 = 5381;
        let mut i = 0;
        let mut c = at(chr, i) as u64;

        while c != 0 {
            hashv = (hashv << 5).wrapping_add(hashv).wrapping_add(c); /* hash * 33 + c */
            i += 1;
            c = at(chr, i) as u64;
        }

        hashv
    }

    /// `operator<(const String &)`: `operator<(p_str.get_data())`.
    #[inline(always)]
    fn _lt(&self, str: &String) -> bool {
        self.lt_char32(str.get_data_slice())
    }
}

// --- Search ---------------------------------------------------------------------------------

/// Case-insensitive version of `are_spans_equal`: the first `len` characters of both sides,
/// compared after `_find_lower` (each converted to `int` as in C++).
// @godot-symbol: strings_equal_lower(const T1 *, const T2 *, size_t)
fn strings_equal_lower<T1: StrChar, T2: StrChar>(lhs: &[T1], rhs: &[T2], len: usize) -> bool {
    for i in 0..len {
        if _find_lower(lhs[i].to_char32() as i32) != _find_lower(rhs[i].to_char32() as i32) {
            return false;
        }
    }
    true
}

/// `_wildcard_match`: `*` matches any sequence, `?` any character but `.`; the other
/// characters match themselves (or their `_find_upper` when not case-sensitive).
// @godot-symbol: _wildcard_match(const char32_t *, const char32_t *, bool)
fn _wildcard_match(pattern: &[char32_t], string: &[char32_t], case_sensitive: bool) -> bool {
    let (p, c) = (at(pattern, 0), at(string, 0));
    fn rest(s: &[char32_t]) -> &[char32_t] {
        s.get(1..).unwrap_or(&[])
    }
    match p {
        0 => c == 0,
        0x2a /* '*' */ => {
            _wildcard_match(rest(pattern), string, case_sensitive)
                || (c != 0 && _wildcard_match(pattern, rest(string), case_sensitive))
        }
        0x3f /* '?' */ => {
            c != 0 && c != 0x2e /* '.' */ && _wildcard_match(rest(pattern), rest(string), case_sensitive)
        }
        _ => {
            (if case_sensitive {
                c == p
            } else {
                _find_upper(c as i32) == _find_upper(p as i32)
            }) && _wildcard_match(rest(pattern), rest(string), case_sensitive)
        }
    }
}

impl String {
    /// `p_chars` characters from `p_from` (`-1`: up to the end), or an empty string when the
    /// range is empty or starts outside the string.
    ///
    /// ADR-0016: `p_from + p_chars` wraps as in the C++ build. ADR-0024: when it wraps
    /// (`p_from > 0` and `p_chars` close to `INT_MAX`), the C++ keeps `p_chars` and copies
    /// that many characters from past the end of the buffer (measured: a crash); the Rust
    /// panics on the bounds of the slice instead.
    // @godot-symbol: String::substr(int, int) const
    pub fn substr(&self, from: i32, chars: i32) -> String {
        let mut chars = chars;
        if chars == -1 {
            chars = self.length().wrapping_sub(from);
        }

        if self.is_empty() || from < 0 || from >= self.length() || chars <= 0 {
            return String::from(c"");
        }

        if from.wrapping_add(chars) > self.length() {
            chars = self.length() - from;
        }

        if from == 0 && chars >= self.length() {
            return self.clone();
        }

        let mut s = String::new();
        let src = self.span().as_slice();
        s.append_utf32_unchecked(Span::from_slice(
            &src[from as usize..from as usize + chars as usize],
        ));
        s
    }

    /// The first position `>= p_from` of `str` (a negative `p_from` counts from the last
    /// position where `str` fits), or `-1`.
    // @godot-symbol: String::find(const String &, int) const
    pub fn find(&self, str: &String, from: i32) -> i32 {
        let str_len = str.length();
        let len = self.length();
        let mut from = from;

        if from < 0 {
            from = len.wrapping_sub(str_len).wrapping_add(from).wrapping_add(1);
        }
        if from < 0 || from > len - str_len || str.is_empty() {
            return -1; // Still out of bounds
        }

        if str.length() == 1 {
            // Optimize with single-char implementation.
            return self.span().find(&str[0], from as u64) as i32;
        }

        self.span().find_sequence(&str.span(), from as u64) as i32
    }

    /// `find(const char *)`: a single character is searched as a `char32_t` converted from
    /// `char` (sign-extended where `char` is signed), longer strings as unsigned bytes.
    // @godot-symbol: String::find(const char *, int) const
    pub fn find_cstr(&self, str: &CStr, from: i32) -> i32 {
        let bytes = str.to_bytes();
        let str_len = bytes.len() as i32;
        let len = self.length();
        let mut from = from;

        if from < 0 {
            from = len.wrapping_sub(str_len).wrapping_add(from).wrapping_add(1);
        }
        if from < 0 || from > len - str_len || str_len == 0 {
            return -1; // Still out of bounds
        }

        if str_len == 1 {
            // Optimize with single-char find.
            return self.find_char(cstr_chars(str)[0].to_char32(), from);
        }

        self.span()
            .find_sequence(&Span::from_slice(bytes), from as u64) as i32
    }

    /// The first position `>= p_from` of the character (a negative `p_from` counts from the
    /// end), or `-1`.
    // @godot-symbol: String::find_char(char32_t, int) const
    pub fn find_char(&self, char: char32_t, from: i32) -> i32 {
        let mut from = from;
        if from < 0 {
            from += self.length();
        }
        if from < 0 || from >= self.length() {
            return -1;
        }
        self.span().find(&char, from as u64) as i32
    }

    /// The first position `>= p_from` where one of the keys starts (the first key that
    /// matches there, given in `key`), or `-1`.
    // @godot-symbol: String::findmk(const Vector<String> &, int, int *) const
    pub fn findmk(&self, keys: &Vector<String>, from: i32, key: Option<&mut i32>) -> i32 {
        if from < 0 {
            return -1;
        }
        if keys.is_empty() {
            return -1;
        }

        //int str_len=p_str.length();
        let key_count = keys.size() as i32;
        let len = self.length();

        if len == 0 {
            return -1; // won't find anything!
        }

        let src = self.get_data_slice();

        for i in from..len {
            for k in 0..key_count {
                let key_str = &keys[k as i64];
                let str_len = key_str.length();

                if i.wrapping_add(str_len) > len {
                    continue; // Can't find this key here.
                }

                let str = key_str.get_data_slice();
                if src[i as usize..i as usize + str_len as usize] == str[..str_len as usize] {
                    if let Some(key) = key {
                        *key = k;
                    }
                    return i;
                }
            }
        }

        -1
    }

    /// Like [`String::find`], comparing the characters after `_find_lower`.
    // @godot-symbol: String::findn(const String &, int) const
    pub fn findn(&self, str: &String, from: i32) -> i32 {
        let str_len = str.length();
        let len = self.length();
        let mut from = from;

        if from < 0 {
            from = len.wrapping_sub(str_len).wrapping_add(from).wrapping_add(1);
        }
        if from < 0 || from > len - str_len || str.is_empty() {
            return -1; // Still out of bounds
        }

        let src = self.get_data_slice();
        let str = str.get_data_slice();

        for i in from..=(len - str_len) {
            if strings_equal_lower(&src[i as usize..], str, str_len as usize) {
                return i;
            }
        }

        -1
    }

    /// Like [`String::find_cstr`], comparing the characters after `_find_lower` (the `char`s
    /// converted to `int`: sign-extended where `char` is signed).
    // @godot-symbol: String::findn(const char *, int) const
    pub fn findn_cstr(&self, str: &CStr, from: i32) -> i32 {
        let str = cstr_chars(str);
        let str_len = (str.len() - 1) as i32;
        let len = self.length();
        let mut from = from;

        if from < 0 {
            from = len.wrapping_sub(str_len).wrapping_add(from).wrapping_add(1);
        }
        if from < 0 || from > len - str_len || str_len == 0 {
            return -1; // Still out of bounds
        }

        let src = self.get_data_slice();

        for i in from..=(len - str_len) {
            if strings_equal_lower(&src[i as usize..], str, str_len as usize) {
                return i;
            }
        }

        -1
    }

    /// The last position `<= p_from` of `str` (a negative `p_from` counts from the last
    /// position where `str` fits), or `-1`.
    // @godot-symbol: String::rfind(const String &, int) const
    pub fn rfind(&self, str: &String, from: i32) -> i32 {
        let str_len = str.length();
        let len = self.length();
        let mut from = from;

        if from < 0 {
            from = len.wrapping_sub(str_len).wrapping_add(from).wrapping_add(1);
        }
        if from < 0 || from > len - str_len || str.is_empty() {
            return -1; // Still out of bounds
        }

        if str.length() == 1 {
            // Optimize with single-char implementation.
            return self.span().rfind(&str[0], from as u64) as i32;
        }

        self.span().rfind_sequence(&str.span(), from as u64) as i32
    }

    /// `rfind(const char *)`: like [`String::find_cstr`], backwards.
    // @godot-symbol: String::rfind(const char *, int) const
    pub fn rfind_cstr(&self, str: &CStr, from: i32) -> i32 {
        let bytes = str.to_bytes();
        let str_len = bytes.len() as i32;
        let len = self.length();
        let mut from = from;

        if from < 0 {
            from = len.wrapping_sub(str_len).wrapping_add(from).wrapping_add(1);
        }
        if from < 0 || from > len - str_len || str_len == 0 {
            return -1; // Still out of bounds
        }

        if str_len == 1 {
            // Optimize with single-char implementation.
            return self
                .span()
                .rfind(&cstr_chars(str)[0].to_char32(), from as u64) as i32;
        }

        self.span()
            .rfind_sequence(&Span::from_slice(bytes), from as u64) as i32
    }

    /// The last position `<= p_from` of the character (a negative `p_from` counts from the
    /// end), or `-1`.
    // @godot-symbol: String::rfind_char(char32_t, int) const
    pub fn rfind_char(&self, char: char32_t, from: i32) -> i32 {
        let mut from = from;
        if from < 0 {
            from += self.length();
        }
        if from < 0 || from >= self.length() {
            return -1;
        }
        self.span().rfind(&char, from as u64) as i32
    }

    /// Like [`String::rfind`], comparing the characters after `_find_lower`.
    // @godot-symbol: String::rfindn(const String &, int) const
    pub fn rfindn(&self, str: &String, from: i32) -> i32 {
        let str_len = str.length();
        let len = self.length();
        let mut from = from;

        if from < 0 {
            from = len.wrapping_sub(str_len).wrapping_add(from).wrapping_add(1);
        }
        if from < 0 || from > len - str_len || str.is_empty() {
            return -1; // Still out of bounds
        }

        let src = self.get_data_slice();
        let str = str.get_data_slice();

        for i in (0..=from).rev() {
            if strings_equal_lower(&src[i as usize..], str, str_len as usize) {
                return i;
            }
        }

        -1
    }

    /// Like [`String::rfind_cstr`], comparing the characters after `_find_lower`.
    // @godot-symbol: String::rfindn(const char *, int) const
    pub fn rfindn_cstr(&self, str: &CStr, from: i32) -> i32 {
        let str = cstr_chars(str);
        let str_len = (str.len() - 1) as i32;
        let len = self.length();
        let mut from = from;

        if from < 0 {
            from = len.wrapping_sub(str_len).wrapping_add(from).wrapping_add(1);
        }
        if from < 0 || from > len - str_len || str_len == 0 {
            return -1; // Still out of bounds
        }

        let src = self.get_data_slice();

        for i in (0..=from).rev() {
            if strings_equal_lower(&src[i as usize..], str, str_len as usize) {
                return i;
            }
        }

        -1
    }

    // @godot-symbol: String::ends_with(const String &) const
    pub fn ends_with(&self, string: &String) -> bool {
        let l = string.length();
        if l > self.length() {
            return false;
        }
        if l == 0 {
            return true;
        }

        self.span().as_slice()[(self.length() - l) as usize..] == *string.span().as_slice()
    }

    /// `ends_with(const char *)` (`None` for `nullptr`: `false`): the `char`s compared as
    /// `char32_t`s (sign-extended where `char` is signed).
    // @godot-symbol: String::ends_with(const char *) const
    pub fn ends_with_cstr(&self, string: Option<&CStr>) -> bool {
        let Some(string) = string else {
            return false;
        };

        let string = cstr_chars(string);
        let l = (string.len() - 1) as i32;
        if l > self.length() {
            return false;
        }

        if l == 0 {
            return true;
        }

        let s = &self.get_data_slice()[(self.length() - l) as usize..];

        for i in 0..l as usize {
            if string[i].to_char32() != s[i] {
                return false;
            }
        }

        true
    }

    // @godot-symbol: String::begins_with(const String &) const
    pub fn begins_with(&self, string: &String) -> bool {
        let l = string.length();
        if l > self.length() {
            return false;
        }
        if l == 0 {
            return true;
        }

        self.span().as_slice()[..l as usize] == *string.span().as_slice()
    }

    /// `begins_with(const char *)` (`None` for `nullptr`: `false`): the `char`s compared as
    /// `char32_t`s (sign-extended where `char` is signed).
    // @godot-symbol: String::begins_with(const char *) const
    pub fn begins_with_cstr(&self, string: Option<&CStr>) -> bool {
        let Some(string) = string else {
            return false;
        };
        let string = cstr_chars(string);

        let l = self.length();
        if l == 0 {
            return string[0] == 0;
        }

        let str = self.get_data_slice();
        let mut i = 0;
        let mut p = 0;

        while string[p] != 0 && i < l {
            if string[p].to_char32() != str[i as usize] {
                return false;
            }
            i += 1;
            p += 1;
        }

        string[p] == 0
    }

    // @godot-symbol: String::is_enclosed_in(const String &) const
    pub fn is_enclosed_in(&self, string: &String) -> bool {
        self.begins_with(string) && self.ends_with(string)
    }

    // @godot-symbol: String::is_subsequence_of(const String &) const
    pub fn is_subsequence_of(&self, string: &String) -> bool {
        self._base_is_subsequence_of(string, false)
    }

    // @godot-symbol: String::is_subsequence_ofn(const String &) const
    pub fn is_subsequence_ofn(&self, string: &String) -> bool {
        self._base_is_subsequence_of(string, true)
    }

    /// Enclosed in `"` or in `'`.
    // @godot-symbol: String::is_quoted() const
    pub fn is_quoted(&self) -> bool {
        self.is_enclosed_in(&String::from(c"\"")) || self.is_enclosed_in(&String::from(c"'"))
    }

    /// No character is an uppercase letter (`is_unicode_upper_case`).
    // @godot-symbol: String::is_lowercase() const
    pub fn is_lowercase(&self) -> bool {
        let str = self.get_data_slice();
        let mut i = 0;
        while at(str, i) != 0 {
            if is_unicode_upper_case(str[i]) {
                return false;
            }
            i += 1;
        }
        true
    }

    // @godot-symbol: String::_count(const String &, int, int, bool) const
    fn _count(&self, string: &String, from: i32, to: i32, case_insensitive: bool) -> i32 {
        if string.is_empty() {
            return 0;
        }
        let len = self.length();
        let slen = string.length();
        if len < slen {
            return 0;
        }
        let mut to = to;
        let str: String;
        if from >= 0 && to >= 0 {
            if to == 0 {
                to = len;
            } else if from >= to {
                return 0;
            }
            if from == 0 && to == len {
                str = self.clone();
            } else {
                str = self.substr(from, to - from);
            }
        } else {
            return 0;
        }
        let mut c = 0;
        let mut idx = 0;
        loop {
            idx = if case_insensitive {
                str.findn(string, idx)
            } else {
                str.find(string, idx)
            };
            if idx == -1 {
                break;
            }
            // Skip the occurrence itself.
            idx += slen;
            c += 1;
        }
        c
    }

    // @godot-symbol: String::_count(const char *, int, int, bool) const
    fn _count_cstr(&self, string: &CStr, from: i32, to: i32, case_insensitive: bool) -> i32 {
        let substring_length = string.to_bytes().len() as i32;
        if substring_length == 0 {
            return 0;
        }
        let source_length = self.length();

        if source_length < substring_length {
            return 0;
        }
        let str: String;
        let mut search_limit = to;
        if from >= 0 && to >= 0 {
            if to == 0 {
                search_limit = source_length;
            } else if from >= to {
                return 0;
            }
            if from == 0 && search_limit == source_length {
                str = self.clone();
            } else {
                str = self.substr(from, search_limit - from);
            }
        } else {
            return 0;
        }
        let mut c = 0;
        let mut idx = 0;
        loop {
            idx = if case_insensitive {
                str.findn_cstr(string, idx)
            } else {
                str.find_cstr(string, idx)
            };
            if idx == -1 {
                break;
            }
            // Skip the occurrence itself.
            idx += substring_length;
            c += 1;
        }
        c
    }

    /// The occurrences of `string` that do not overlap, in `[p_from, p_to)` (`p_to == 0`: up
    /// to the end; a negative bound: 0).
    // @godot-symbol: String::count(const String &, int, int) const
    pub fn count(&self, string: &String, from: i32, to: i32) -> i32 {
        self._count(string, from, to, false)
    }

    // @godot-symbol: String::count(const char *, int, int) const
    pub fn count_cstr(&self, string: &CStr, from: i32, to: i32) -> i32 {
        self._count_cstr(string, from, to, false)
    }

    /// Like [`String::count`], case-insensitive.
    // @godot-symbol: String::countn(const String &, int, int) const
    pub fn countn(&self, string: &String, from: i32, to: i32) -> i32 {
        self._count(string, from, to, true)
    }

    // @godot-symbol: String::countn(const char *, int, int) const
    pub fn countn_cstr(&self, string: &CStr, from: i32, to: i32) -> i32 {
        self._count_cstr(string, from, to, true)
    }

    // @godot-symbol: String::_base_is_subsequence_of(const String &, bool) const
    fn _base_is_subsequence_of(&self, string: &String, case_insensitive: bool) -> bool {
        let len = self.length();
        if len == 0 {
            // Technically an empty string is subsequence of any string
            return true;
        }

        if len > string.length() {
            return false;
        }

        let src = self.get_data_slice();
        let tgt = string.get_data_slice();
        let (mut s, mut t) = (0, 0);

        while at(src, s) != 0 && at(tgt, t) != 0 {
            let matched = if case_insensitive {
                let srcc = _find_lower(src[s] as i32) as char32_t;
                let tgtc = _find_lower(tgt[t] as i32) as char32_t;
                srcc == tgtc
            } else {
                src[s] == tgt[t]
            };
            if matched {
                s += 1;
                if at(src, s) == 0 {
                    return true;
                }
            }
            t += 1;
        }

        false
    }

    /// The pairs of consecutive characters (`length() - 1` of them).
    // @godot-symbol: String::bigrams() const
    pub fn bigrams(&self) -> Vector<String> {
        let n_pairs = self.length() - 1;
        let mut b = Vector::<String>::new();
        if n_pairs <= 0 {
            return b;
        }
        let _ = b.resize_initialized(n_pairs as i64);
        {
            let mut b_ptrw = b.write();
            for i in 0..n_pairs {
                b_ptrw[i as i64] = self.substr(i, 2);
            }
        }
        b
    }

    /// Similarity according to the Sorensen-Dice coefficient: `1` for equal strings, `0`
    /// when one has no bigram, else `2 * shared bigrams / total bigrams` (in `float`).
    // @godot-symbol: String::similarity(const String &) const
    pub fn similarity(&self, string: &String) -> f32 {
        if self == string {
            // Equal strings are totally similar
            return 1.0;
        }
        if self.length() < 2 || string.length() < 2 {
            // No way to calculate similarity without a single bigram
            return 0.0;
        }

        let src_size = self.length() - 1;
        let tgt_size = string.length() - 1;

        let sum = src_size.wrapping_add(tgt_size);
        let mut inter = 0;
        for i in 0..src_size {
            let i0 = self.get(i);
            let i1 = self.get(i + 1);

            for j in 0..tgt_size {
                if i0 == string.get(j) && i1 == string.get(j + 1) {
                    inter += 1;
                    break;
                }
            }
        }

        (2.0f32 * inter as f32) / sum as f32
    }

    /// Whether the whole string matches the wildcard pattern (`*`, `?`); an empty string or
    /// pattern never matches.
    // @godot-symbol: String::match(const String &) const
    pub fn r#match(&self, wildcard: &String) -> bool {
        if wildcard.length() == 0 || self.length() == 0 {
            return false;
        }

        _wildcard_match(wildcard.get_data_slice(), self.get_data_slice(), true)
    }

    /// Like [`String::r#match`], case-insensitive.
    // @godot-symbol: String::matchn(const String &) const
    pub fn matchn(&self, wildcard: &String) -> bool {
        if wildcard.length() == 0 || self.length() == 0 {
            return false;
        }
        _wildcard_match(wildcard.get_data_slice(), self.get_data_slice(), false)
    }

    // @godot-symbol: String::contains(const char *) const
    #[inline]
    pub fn contains_cstr(&self, str: &CStr) -> bool {
        self.find_cstr(str, 0) != -1
    }

    // @godot-symbol: String::contains(const String &) const
    #[inline]
    pub fn contains(&self, str: &String) -> bool {
        self.find(str, 0) != -1
    }

    // @godot-symbol: String::contains_char(char32_t) const
    #[inline]
    pub fn contains_char(&self, chr: char32_t) -> bool {
        self.find_char(chr, 0) != -1
    }

    // @godot-symbol: String::containsn(const char *) const
    #[inline]
    pub fn containsn_cstr(&self, str: &CStr) -> bool {
        self.findn_cstr(str, 0) != -1
    }

    // @godot-symbol: String::containsn(const String &) const
    #[inline]
    pub fn containsn(&self, str: &String) -> bool {
        self.findn(str, 0) != -1
    }
}

// Functions that wait (ADR-0019): their error paths report through `print_unicode_error`, or
// they call such a function with arguments that can reach it (ADR-0027 §4).
// @godot-wait: String::print_unicode_error(const String &, bool) const -- core/variant/variant, core/string/print_string : print_error(vformat(...))
// @godot-wait: String::append_latin1(const Span<char> &) -- core/variant/variant, core/string/print_string : a NUL character is replaced with U+FFFD and reported by print_unicode_error
// @godot-wait: String::latin1(const Span<char> &) -- core/variant/variant, core/string/print_string : append_latin1(Span), whose span may hold a NUL character
// @godot-wait: String::append_utf32(const Span<char32_t> &) -- core/variant/variant, core/string/print_string : NUL, unpaired surrogates and invalid code points are reported by print_unicode_error(vformat(...))
// @godot-wait: String::append_utf32(const char32_t *) -- core/variant/variant, core/string/print_string : append_utf32(Span), whose characters may be surrogates or invalid code points
// @godot-wait: String::utf32(const Span<char32_t> &) -- core/variant/variant, core/string/print_string : append_utf32(Span)
// @godot-wait: String::append_wstring(const wchar_t *) -- core/variant/variant, core/string/print_string : append_utf32 (append_utf16 under Windows), which reports invalid characters through print_unicode_error
// @godot-wait: String::append_wstring(const Span<wchar_t> &) -- core/variant/variant, core/string/print_string : append_utf32 (append_utf16 under Windows)
// @godot-wait: String::wstring(const Span<wchar_t> &) -- core/variant/variant, core/string/print_string : append_wstring(Span)
// @godot-wait: String::String(const char32_t *) -- core/variant/variant, core/string/print_string : append_utf32(const char32_t *)
// @godot-wait: String::String(const wchar_t *) -- core/variant/variant, core/string/print_string : append_wstring(const wchar_t *)
// @godot-wait: String::operator=(const char32_t *) -- core/variant/variant, core/string/print_string : append_utf32(const char32_t *)
// @godot-wait: String::operator=(const wchar_t *) -- core/variant/variant, core/string/print_string : append_wstring(const wchar_t *)
// @godot-wait: String::chr(char32_t) -- core/variant/variant, core/string/print_string : append_utf32 of a character that may be NUL, a surrogate or invalid
// @godot-wait: String::operator+=(char32_t) -- core/variant/variant, core/string/print_string : append_utf32 of a character that may be NUL, a surrogate or invalid
// @godot-wait: String::operator+=(const char32_t *) -- core/variant/variant, core/string/print_string : append_utf32(Span(p_str, strlen(p_str)))
// @godot-wait: String::operator+=(const wchar_t *) -- core/variant/variant, core/string/print_string : String((const char32_t *)p_str) (String::utf16 under Windows)
// @godot-wait: String::operator+(char32_t) const -- core/variant/variant, core/string/print_string : res += p_char
// @godot-wait: String::operator+(const char32_t *) const -- core/variant/variant, core/string/print_string : res += p_str
// @godot-wait: String::operator+(const wchar_t *) const -- core/variant/variant, core/string/print_string : res += p_str
// @godot-wait: operator+(char32_t, const String &) -- core/variant/variant, core/string/print_string : String::chr(p_chr) + p_str
// @godot-wait: operator+(const wchar_t *, const String &) -- core/variant/variant, core/string/print_string : String((const char32_t *)p_chr) (String::utf16 under Windows)
// @godot-wait: String::operator==(const wchar_t *) const -- core/variant/variant, core/string/print_string : under Windows, compares with String::utf16(p_str), which reports invalid UTF-16
// @godot-wait: String::operator!=(const wchar_t *) const -- core/variant/variant, core/string/print_string : !(*this == p_str), the wchar_t operator==
// @godot-wait: String::operator<(const wchar_t *) const -- core/variant/variant, core/string/print_string : under Windows, compares with String::utf16(p_str)
// @godot-wait: operator==(const wchar_t *, const String &) -- core/variant/variant, core/string/print_string : under Windows, compares with String::utf16(p_chr)
// @godot-wait: operator!=(const wchar_t *, const String &) -- core/variant/variant, core/string/print_string : compares with String((const char32_t *)p_chr) (String::utf16 under Windows)
// @godot-wait: String::reserve(int64_t) -- core/templates/cowdata, core/error/error_macros, core/string/print_string, core/os/os : ERR_FAIL_COND_V(p_size < 0), then _cowdata.reserve(p_size)

/// `operator+(const char *p_chr, const String &p_str)`: the Latin-1 C string (`None` for
/// `nullptr`) followed by `str`.
// @godot-symbol: operator+(const char *, const String &)
pub fn add_cstr_string(chr: Option<&CStr>, str: &String) -> String {
    let mut tmp = String::from_cstr(chr);
    tmp += str;
    tmp
}

impl Default for String {
    #[inline(always)]
    fn default() -> Self {
        String::new()
    }
}

impl Clone for String {
    /// `String(const String &p_str)`: shares the buffer.
    // @godot-symbol: String::String(const String &) noexcept(false)
    #[inline(always)]
    fn clone(&self) -> Self {
        String {
            _cowdata: self._cowdata.clone(),
        }
    }

    /// `operator=(const String &)`.
    #[inline(always)]
    fn clone_from(&mut self, source: &Self) {
        self._cowdata.assign(&source._cowdata);
    }
}

/// `const char32_t &operator[](int p_index) const`: `0` at `size()`; any other bad index
/// crashes in `CowData::get`.
impl Index<i32> for String {
    type Output = char32_t;
    // @godot-symbol: String::operator[](int) const
    #[inline(always)]
    fn index(&self, index: i32) -> &char32_t {
        if unlikely(index as i64 == self._cowdata.size()) {
            return &_NULL;
        }

        self._cowdata.get(index as i64)
    }
}

impl<'a> From<&'a String> for Span<'a, char32_t> {
    /// `operator Span<char32_t>() const`.
    #[inline(always)]
    fn from(s: &'a String) -> Span<'a, char32_t> {
        s.as_span()
    }
}

/// `operator==(const String &)`: the same characters (`span() == p_str.span()`).
impl PartialEq for String {
    // @godot-symbol: String::operator==(const String &) const
    #[inline(always)]
    fn eq(&self, str: &String) -> bool {
        self.span() == str.span()
    }
    // @godot-symbol: String::operator!=(const String &) const
    #[inline(always)]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, str: &String) -> bool {
        !(self == str)
    }
}
impl Eq for String {}

/// `operator==(const Span<char32_t> &)`: the same characters as the span.
impl PartialEq<Span<'_, char32_t>> for String {
    // @godot-symbol: String::operator==(const Span<char32_t> &) const
    #[inline(always)]
    fn eq(&self, str_range: &Span<'_, char32_t>) -> bool {
        self.span() == *str_range
    }
}

/// `operator==(const char *p_str)`: the characters equal the bytes of the Latin-1 C string.
impl PartialEq<&CStr> for String {
    // @godot-symbol: String::operator==(const char *) const
    #[inline]
    fn eq(&self, str: &&CStr) -> bool {
        // Compare Latin-1 encoded c-string.
        self.span() == Span::from_slice(str.to_bytes())
    }
    // @godot-symbol: String::operator!=(const char *) const
    #[inline]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, str: &&CStr) -> bool {
        !(self == str)
    }
}

/// `operator==(const char *p_chr, const String &p_str)`: `p_str == p_chr`.
impl PartialEq<String> for &CStr {
    // @godot-symbol: operator==(const char *, const String &)
    #[inline]
    fn eq(&self, str: &String) -> bool {
        str == self
    }
    // @godot-symbol: operator!=(const char *, const String &)
    #[inline]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, str: &String) -> bool {
        !(str == self)
    }
}

/// `operator<` (`str_compare` of the data, an empty string being less than any other), and
/// `<=`, `>`, `>=` defined from it as in C++: `partial_cmp` gives `Less`, `Greater`, else
/// `Equal`. Two strings can be `Equal` for the order without being `==` only when they
/// differ after a `0` that a caller wrote into them, as in C++.
impl PartialOrd for String {
    #[inline]
    fn partial_cmp(&self, str: &String) -> Option<Ordering> {
        Some(if self._lt(str) {
            Ordering::Less
        } else if str._lt(self) {
            Ordering::Greater
        } else {
            Ordering::Equal
        })
    }
    // @godot-symbol: String::operator<(const String &) const
    #[inline(always)]
    fn lt(&self, str: &String) -> bool {
        self._lt(str)
    }
    // @godot-symbol: String::operator<=(const String &) const
    #[inline(always)]
    fn le(&self, str: &String) -> bool {
        !(str._lt(self))
    }
    // @godot-symbol: String::operator>(const String &) const
    #[inline(always)]
    fn gt(&self, str: &String) -> bool {
        str._lt(self)
    }
    // @godot-symbol: String::operator>=(const String &) const
    #[inline(always)]
    fn ge(&self, str: &String) -> bool {
        !(self._lt(str))
    }
}

/// `operator+=(const String &p_str)`: an empty string shares the buffer of `str`, another
/// appends its characters.
impl AddAssign<&String> for String {
    // @godot-symbol: String::operator+=(const String &)
    #[inline]
    fn add_assign(&mut self, str: &String) {
        if self.is_empty() {
            self.clone_from(str);
            return;
        }
        self.append_utf32_unchecked(str.as_span());
    }
}

/// `operator+=(const char *)` of a non-null C string.
impl AddAssign<&CStr> for String {
    #[inline]
    fn add_assign(&mut self, str: &CStr) {
        self.add_assign_cstr(Some(str));
    }
}

/// `operator+(const String &p_str) const`: a copy with `str` appended.
impl Add<&String> for &String {
    type Output = String;
    // @godot-symbol: String::operator+(const String &) const
    #[inline]
    fn add(self, str: &String) -> String {
        let mut res = self.clone();
        res += str;
        res
    }
}

/// `operator+(const char *) const` of a non-null C string.
impl Add<&CStr> for &String {
    type Output = String;
    #[inline]
    fn add(self, str: &CStr) -> String {
        self.add_cstr(Some(str))
    }
}

/// `operator+(const char *, const String &)` of a non-null C string.
impl Add<&String> for &CStr {
    type Output = String;
    #[inline]
    fn add(self, str: &String) -> String {
        add_cstr_string(Some(self), str)
    }
}

impl From<&CStr> for String {
    /// `String(const char *)` of a non-null C string.
    #[inline]
    fn from(cstr: &CStr) -> Self {
        String::from_cstr(Some(cstr))
    }
}

impl From<&str> for String {
    /// The UTF-8 text decoded to `char32_t`s (ADR-0026 §4): what a C++ `U"..."` literal
    /// holds. Panics if the text holds a NUL character, which a C++ string never stores.
    fn from(text: &str) -> Self {
        assert!(
            !text.contains('\0'),
            "a String cannot hold a NUL character: {text:?}"
        );
        let chars: Vec<char32_t> = text.chars().map(|c| c as char32_t).collect();
        let mut string = String::new();
        // ADR-0027: the error paths of `append_utf32` (NUL, unpaired surrogate, code point
        // above 0x10ffff) are unreachable: a Rust `char` is a Unicode scalar value, and NUL
        // was refused above. For such characters, `append_utf32` is `append_utf32_unchecked`.
        string.append_utf32_unchecked(Span::from_slice(&chars));
        string
    }
}

impl fmt::Display for String {
    /// The text as UTF-8 for Rust messages and tests (ADR-0026 §4): a character that is not
    /// a Unicode scalar value is written U+FFFD.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use fmt::Write;
        for &c in self.span().as_slice() {
            f.write_char(char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER))?;
        }
        Ok(())
    }
}

impl fmt::Debug for String {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.to_string(), f)
    }
}

// SAFETY: zero-constructing a String initializes `_cowdata.ptr()` to nullptr (and thus empty).
// @godot-symbol: is_zero_constructible<String>
unsafe impl is_zero_constructible for String {
    const VALUE: bool = true;
}
// SAFETY: not trivially copyable (a copy takes a reference to the buffer).
unsafe impl is_trivially_copyable for String {
    const VALUE: bool = false;
}
// SAFETY: not trivially constructible (it has drop glue).
unsafe impl is_trivially_constructible for String {
    const VALUE: bool = false;
}
crate::memnew_result_primary!(String);

/// `struct NoCaseComparator`: `p_a.nocasecmp_to(p_b) < 0`.
// @godot-symbol: NoCaseComparator
#[derive(Clone, Copy, Default, Debug)]
pub struct NoCaseComparator;

impl Compare<String> for NoCaseComparator {
    // @godot-symbol: NoCaseComparator::operator()(const String &, const String &) const
    #[inline]
    fn compare(&self, a: &String, b: &String) -> bool {
        a.nocasecmp_to(b) < 0
    }
}

// ---------------------------------------------------------------------------------------
// Macros

/// `#define TTRC(m_value) (m_value)` — marks a string for translation template
/// extraction without translating it. The extraction tooling must match
/// `ttrc!("...")` in Rust sources exactly as it matches `TTRC("...")` in C++.
// @godot-symbol: #define TTRC
#[macro_export]
macro_rules! ttrc {
    ($value:expr) => {
        $value
    };
}

/// `#define TPL(m_count, m_singular, m_plural)`: use for simple plural messages, i.e. with no
/// counter in the message.
// @godot-symbol: #define TPL
#[macro_export]
macro_rules! tpl {
    ($count:expr, $singular:expr, $plural:expr) => {
        if ($count) == 1 { $singular } else { $plural }
    };
}

/// `#define PNAME(m_value) (m_value)`: marks property names for editor translation, often
/// for dynamic properties defined in `_get_property_list()`.
// @godot-symbol: #define PNAME
#[macro_export]
macro_rules! pname {
    ($value:expr) => {
        $value
    };
}

/// `#define GNAME(m_value, m_prefix) (m_value)`: like `PNAME`, to mark groups. The arguments
/// are the same as `ADD_GROUP`; `m_prefix` is only used for extraction.
// @godot-symbol: #define GNAME
#[macro_export]
macro_rules! gname {
    ($value:expr, $prefix:expr) => {
        $value
    };
}
