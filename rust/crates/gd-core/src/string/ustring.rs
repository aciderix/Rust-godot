//! Port of `core/string/ustring.h` / `ustring.cpp`: `String` (UTF-32 text with copy-on-write
//! semantics), `CharStringT` (`CharString`, `Char16String`), `CharProxy` and the C string
//! utilities — IN PROGRESS, by families of symbols (port/JOURNAL.md, suite 13). Ported so
//! far: the base (constructors, size and access, comparisons, concatenation, hashing), the
//! search functions (`substr`, `find*`, `begins_with`, `count*`, `match`, …) and the
//! edition functions (`insert`, `remove_char(s)`, `replace_first`, `replace_char(s)`,
//! `repeat`, `left` / `right`, `strip_edges`, `l/rpad`, `indent` / `dedent`, …) and the
//! slices (`get_slice*`, `split`, `rsplit`, `split_spaces`, `join`).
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
use crate::templates::local_vector::LocalVector;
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

// --- Edition ---------------------------------------------------------------------------------

/// Whether `c` is one of `chars` (each converted to `char32_t` as in C++: a `char` is
/// sign-extended where it is signed).
// @godot-symbol: _contains_char(char32_t, const T *, int)
fn _contains_char<T: StrChar>(c: char32_t, chars: &[T]) -> bool {
    for &ch in chars {
        if c == ch.to_char32() {
            return true;
        }
    }

    false
}

/// `remove_chars` of `p_chars_len` characters (a slice of them).
// @godot-symbol: _remove_chars_common(const String &, const T *, int)
fn _remove_chars_common<T: StrChar>(this: &String, chars: &[T]) -> String {
    // Delegate if p_chars has a single element.
    if chars.len() == 1 {
        return this.remove_char(chars[0].to_char32());
    } else if chars.is_empty() {
        return this.clone();
    }

    let len = this.length() as usize;

    if len == 0 {
        return this.clone();
    }

    let old_ptr = this.span().as_slice();
    let mut index = 0;
    while index < len {
        if _contains_char(old_ptr[index], chars) {
            break;
        }
        index += 1;
    }

    // If no occurrence of `chars` was found, return this.
    if index == len {
        return this.clone();
    }

    // If we found at least one occurrence of `chars`, create new string, allocating enough
    // space for the current length minus one.
    let mut new_string = String::new();
    let _ = new_string.resize_uninitialized(len as i64);
    let new_size = {
        let new_ptr = new_string._buffer_mut();

        // Copy part of input before `char`.
        new_ptr[..index].copy_from_slice(&old_ptr[..index]);

        let mut new_size = index;

        // Copy rest, skipping `chars`.
        index += 1;
        while index < len {
            let old_char = old_ptr[index];
            if !_contains_char(old_char, chars) {
                new_ptr[new_size] = old_char;
                new_size += 1;
            }
            index += 1;
        }

        new_ptr[new_size] = 0;
        new_size
    };

    // Shrink new string to fit.
    let _ = new_string.resize_uninitialized(new_size as i64 + 1);

    new_string
}

/// `replace_chars` of `p_keys_len` keys (a slice of them).
// @godot-symbol: _replace_chars_common(const String &, const T *, int, char32_t)
fn _replace_chars_common<T: StrChar>(this: &String, keys: &[T], with: char32_t) -> String {
    crate::err_fail_cond_v_msg!(with == 0 => "p_with == 0", this.clone() => "p_this", "`with` must not be the NUL character.");

    // Delegate if p_keys is a single element.
    if keys.len() == 1 {
        return this.replace_char(keys[0].to_char32(), with);
    } else if keys.is_empty() {
        return this.clone();
    }

    let len = this.length() as usize;
    if len == 0 {
        return this.clone();
    }

    let old_ptr = this.span().as_slice();
    let mut index = 0;
    while index < len {
        if _contains_char(old_ptr[index], keys) {
            break;
        }
        index += 1;
    }

    // If no occurrence of `keys` was found, return this.
    if index == len {
        return this.clone();
    }

    // If we found at least one occurrence of `keys`, create new string.
    let mut new_string = String::new();
    let _ = new_string.resize_uninitialized(len as i64 + 1);
    {
        let new_ptr = new_string._buffer_mut();

        // Copy part of input before `key`.
        new_ptr[..index].copy_from_slice(&old_ptr[..index]);

        new_ptr[index] = with;

        // Copy or replace rest of input.
        index += 1;
        while index < len {
            let old_char = old_ptr[index];
            if _contains_char(old_char, keys) {
                new_ptr[index] = with;
            } else {
                new_ptr[index] = old_char;
            }
            index += 1;
        }

        new_ptr[index] = 0;
    }

    new_string
}

impl String {
    /// A copy with `p_string` inserted at `p_at_pos` (clamped to the length); unchanged for a
    /// negative position or an empty `p_string`.
    // @godot-symbol: String::insert(int, const String &) const
    pub fn insert(&self, at_pos: i32, string: &String) -> String {
        if string.is_empty() || at_pos < 0 {
            return self.clone();
        }

        let mut at_pos = at_pos;
        if at_pos > self.length() {
            at_pos = self.length();
        }

        let mut ret = String::new();
        let _ = ret.resize_uninitialized(
            self.length().wrapping_add(string.length()).wrapping_add(1) as i64,
        );
        {
            let ret_ptrw = ret._buffer_mut();
            let this_ptr = self.span().as_slice();
            let (at, slen, len) = (
                at_pos as usize,
                string.length() as usize,
                self.length() as usize,
            );
            let mut w = 0;

            if at > 0 {
                ret_ptrw[..at].copy_from_slice(&this_ptr[..at]);
                w += at;
            }

            ret_ptrw[w..w + slen].copy_from_slice(string.span().as_slice());
            w += slen;

            if at < len {
                ret_ptrw[w..w + (len - at)].copy_from_slice(&this_ptr[at..]);
                w += len - at;
            }

            ret_ptrw[w] = 0;
        }

        ret
    }

    /// A copy without the character (unchanged for `0`). When at least one is removed, the
    /// buffer keeps its terminating `0` even if no character is left (`size() == 1`).
    // @godot-symbol: String::remove_char(char32_t) const
    pub fn remove_char(&self, char: char32_t) -> String {
        if char == 0 {
            return self.clone();
        }

        let len = self.length() as usize;
        if len == 0 {
            return self.clone();
        }

        let old_ptr = self.span().as_slice();
        let mut index = 0;
        while index < len {
            if old_ptr[index] == char {
                break;
            }
            index += 1;
        }

        // If no occurrence of `char` was found, return this.
        if index == len {
            return self.clone();
        }

        // If we found at least one occurrence of `char`, create new string, allocating enough
        // space for the current length minus one.
        let mut new_string = String::new();
        let _ = new_string.resize_uninitialized(len as i64);
        let new_size = {
            let new_ptr = new_string._buffer_mut();

            // Copy part of input before `char`.
            new_ptr[..index].copy_from_slice(&old_ptr[..index]);

            let mut new_size = index;

            // Copy rest, skipping `char`.
            index += 1;
            while index < len {
                let old_char = old_ptr[index];
                if old_char != char {
                    new_ptr[new_size] = old_char;
                    new_size += 1;
                }
                index += 1;
            }

            new_ptr[new_size] = _NULL;
            new_size
        };

        // Shrink new string to fit.
        let _ = new_string.resize_uninitialized(new_size as i64 + 1);

        new_string
    }

    /// A copy without any of the characters of `p_chars` (its `length()` characters, NULs
    /// included).
    // @godot-symbol: String::remove_chars(const String &) const
    pub fn remove_chars(&self, chars: &String) -> String {
        _remove_chars_common(self, chars.span().as_slice())
    }

    /// `remove_chars(const char *)`: the `char`s compared as `char32_t`s (sign-extended where
    /// `char` is signed).
    // @godot-symbol: String::remove_chars(const char *) const
    pub fn remove_chars_cstr(&self, chars: &CStr) -> String {
        let chars = cstr_chars(chars);
        _remove_chars_common(self, &chars[..chars.len() - 1])
    }

    /// A copy where the first occurrence of `p_key` is replaced with `p_with`.
    // @godot-symbol: String::replace_first(const String &, const String &) const
    pub fn replace_first(&self, key: &String, with: &String) -> String {
        let mut pos = self.find(key, 0);
        if pos >= 0 {
            let old_length = self.length();
            let key_length = key.length();
            let with_length = with.length();

            let mut new_string = String::new();
            let _ = new_string.resize_uninitialized(
                old_length
                    .wrapping_add(with_length.wrapping_sub(key_length))
                    .wrapping_add(1) as i64,
            );
            {
                let new_ptrw = new_string._buffer_mut();
                let old_ptr = self.span().as_slice();
                let with_ptr = with.span().as_slice();
                let mut w = 0;

                if pos > 0 {
                    new_ptrw[..pos as usize].copy_from_slice(&old_ptr[..pos as usize]);
                    w += pos as usize;
                }

                if with_length != 0 {
                    new_ptrw[w..w + with_length as usize].copy_from_slice(with_ptr);
                    w += with_length as usize;
                }
                pos += key_length;

                if pos != old_length {
                    let rest = (old_length - pos) as usize;
                    new_ptrw[w..w + rest].copy_from_slice(&old_ptr[pos as usize..]);
                    w += rest;
                }

                new_ptrw[w] = 0;
            }

            return new_string;
        }

        self.clone()
    }

    /// `replace_first(const char *, const char *)`: the key is searched as by
    /// [`String::find_cstr`], and the `char`s of `p_with` are written as `char32_t`s
    /// (sign-extended where `char` is signed).
    // @godot-symbol: String::replace_first(const char *, const char *) const
    pub fn replace_first_cstr(&self, key: &CStr, with: &CStr) -> String {
        let mut pos = self.find_cstr(key, 0);
        if pos >= 0 {
            let old_length = self.length();
            let key_length = key.to_bytes().len() as i32;
            let with = cstr_chars(with);
            let with_length = (with.len() - 1) as i32;

            let mut new_string = String::new();
            let _ = new_string.resize_uninitialized(
                old_length
                    .wrapping_add(with_length.wrapping_sub(key_length))
                    .wrapping_add(1) as i64,
            );
            {
                let new_ptrw = new_string._buffer_mut();
                let old_ptr = self.span().as_slice();
                let mut w = 0;

                if pos > 0 {
                    new_ptrw[..pos as usize].copy_from_slice(&old_ptr[..pos as usize]);
                    w += pos as usize;
                }

                for &c in &with[..with_length as usize] {
                    new_ptrw[w] = c.to_char32();
                    w += 1;
                }
                pos += key_length;

                if pos != old_length {
                    let rest = (old_length - pos) as usize;
                    new_ptrw[w..w + rest].copy_from_slice(&old_ptr[pos as usize..]);
                    w += rest;
                }

                new_ptrw[w] = 0;
            }

            return new_string;
        }

        self.clone()
    }

    /// A copy where every `p_key` character is replaced with `p_with` (an error for a NUL
    /// `p_with`; unchanged for a NUL `p_key`).
    // @godot-symbol: String::replace_char(char32_t, char32_t) const
    pub fn replace_char(&self, key: char32_t, with: char32_t) -> String {
        crate::err_fail_cond_v_msg!(with == 0 => "p_with == 0", self.clone() => "*this", "`with` must not be the NUL character.");

        if key == 0 {
            return self.clone();
        }

        let len = self.length() as usize;
        if len == 0 {
            return self.clone();
        }

        let old_ptr = self.span().as_slice();
        let mut index = 0;
        while index < len {
            if old_ptr[index] == key {
                break;
            }
            index += 1;
        }

        // If no occurrence of `key` was found, return this.
        if index == len {
            return self.clone();
        }

        // If we found at least one occurrence of `key`, create new string.
        let mut new_string = String::new();
        let _ = new_string.resize_uninitialized(len as i64 + 1);
        {
            let new_ptr = new_string._buffer_mut();

            // Copy part of input before `key`.
            new_ptr[..index].copy_from_slice(&old_ptr[..index]);

            new_ptr[index] = with;

            // Copy or replace rest of input.
            index += 1;
            while index < len {
                if old_ptr[index] == key {
                    new_ptr[index] = with;
                } else {
                    new_ptr[index] = old_ptr[index];
                }
                index += 1;
            }

            new_ptr[index] = _NULL;
        }

        new_string
    }

    /// A copy where every character of `p_keys` (its `length()` characters) is replaced with
    /// `p_with`.
    // @godot-symbol: String::replace_chars(const String &, char32_t) const
    pub fn replace_chars(&self, keys: &String, with: char32_t) -> String {
        _replace_chars_common(self, keys.span().as_slice(), with)
    }

    /// `replace_chars(const char *, char32_t)`: the `char`s compared as `char32_t`s
    /// (sign-extended where `char` is signed).
    // @godot-symbol: String::replace_chars(const char *, char32_t) const
    pub fn replace_chars_cstr(&self, keys: &CStr, with: char32_t) -> String {
        let keys = cstr_chars(keys);
        _replace_chars_common(self, &keys[..keys.len() - 1], with)
    }

    /// The string repeated `p_count` times (an error for a negative count).
    ///
    /// ADR-0016: the sizes and offsets wrap as in the C++ build. ADR-0024: when
    /// `p_count * length() + 1` wraps (a result above `INT_MAX` characters), the resize fails
    /// with CowData's error and the C++ copies past the buffer (measured: a crash); the Rust
    /// panics on the bounds of the slice.
    // @godot-symbol: String::repeat(int) const
    pub fn repeat(&self, count: i32) -> String {
        crate::err_fail_cond_v_msg!(count < 0 => "p_count < 0", String::from(c"") => "\"\"", "Parameter count should be a positive number.");

        if count == 0 {
            return String::from(c"");
        }

        if count == 1 {
            return self.clone();
        }

        let len = self.length();
        let mut new_string = self.clone();
        let _ = new_string.resize_uninitialized(count.wrapping_mul(len).wrapping_add(1) as i64);

        {
            let dst = new_string._buffer_mut();
            let mut offset: i32 = 1;
            let mut stride: i32 = 1;
            while offset < count {
                dst.copy_within(
                    ..stride.wrapping_mul(len) as usize,
                    offset.wrapping_mul(len) as usize,
                );
                offset = offset.wrapping_add(stride);
                stride = stride.wrapping_mul(2).min(count.wrapping_sub(offset));
            }
            dst[count.wrapping_mul(len) as usize] = _NULL;
        }
        new_string
    }

    /// The characters in reverse order.
    // @godot-symbol: String::reverse() const
    pub fn reverse(&self) -> String {
        let len = self.length() as usize;
        if len <= 1 {
            return self.clone();
        }
        let mut new_string = String::new();
        let _ = new_string.resize_uninitialized(len as i64 + 1);
        {
            let src = self.span().as_slice();
            let dst = new_string._buffer_mut();
            for i in 0..len {
                dst[i] = src[len - i - 1];
            }
            dst[len] = _NULL;
        }
        new_string
    }

    /// The first `p_len` characters (a negative `p_len` counts from the end).
    // @godot-symbol: String::left(int) const
    pub fn left(&self, len: i32) -> String {
        let mut len = len;
        if len < 0 {
            len += self.length();
        }

        if len <= 0 {
            return String::from(c"");
        }

        if len >= self.length() {
            return self.clone();
        }

        let mut s = String::new();
        s.append_utf32_unchecked(Span::from_slice(&self.span().as_slice()[..len as usize]));
        s
    }

    /// The last `p_len` characters (a negative `p_len` counts from the start).
    // @godot-symbol: String::right(int) const
    pub fn right(&self, len: i32) -> String {
        let mut len = len;
        if len < 0 {
            len += self.length();
        }

        if len <= 0 {
            return String::from(c"");
        }

        if len >= self.length() {
            return self.clone();
        }

        let mut s = String::new();
        s.append_utf32_unchecked(Span::from_slice(
            &self.span().as_slice()[(self.length() - len) as usize..],
        ));
        s
    }

    /// Every line that is not empty prefixed with `p_prefix`.
    // @godot-symbol: String::indent(const String &) const
    pub fn indent(&self, prefix: &String) -> String {
        let mut new_string = String::new();
        let mut line_start = 0;

        for i in 0..self.length() {
            let c = self[i];
            if c == '\n' as char32_t {
                if i == line_start {
                    // `new_string += c;` (leave empty lines empty). ADR-0027: `c` is '\n', not
                    // NUL, a surrogate or above 0x10ffff, so `append_utf32` copies it as
                    // `append_utf32_unchecked` does.
                    new_string.append_utf32_unchecked(Span::from_slice(&[c]));
                } else {
                    new_string += &(prefix + &self.substr(line_start, i - line_start + 1));
                }
                line_start = i + 1;
            }
        }
        if line_start != self.length() {
            new_string += &(prefix + &self.substr(line_start, -1));
        }
        new_string
    }

    /// The lines without the indentation of the first line that has text, where the other
    /// lines share it.
    // @godot-symbol: String::dedent() const
    pub fn dedent(&self) -> String {
        let mut new_string = String::new();
        let mut indent = String::new();
        let mut has_indent = false;
        let mut has_text = false;
        let mut line_start = 0;
        let mut indent_stop = -1;

        for i in 0..self.length() {
            let c = self[i];
            if c == '\n' as char32_t {
                if has_text {
                    new_string += &self.substr(indent_stop, i - indent_stop);
                }
                new_string += c"\n";
                has_text = false;
                line_start = i + 1;
                indent_stop = -1;
            } else if !has_text {
                if c > 32 {
                    has_text = true;
                    if !has_indent {
                        has_indent = true;
                        indent = self.substr(line_start, i - line_start);
                        indent_stop = i;
                    }
                }
                if has_indent && indent_stop < 0 {
                    let j = i - line_start;
                    if j >= indent.length() || c != indent[j] {
                        indent_stop = i;
                    }
                }
            }
        }

        if has_text {
            new_string += &self.substr(indent_stop, self.length() - indent_stop);
        }

        new_string
    }

    /// Without the characters `<= 32` at the start (`p_left`) and the end (`p_right`).
    // @godot-symbol: String::strip_edges(bool, bool) const
    pub fn strip_edges(&self, left: bool, right: bool) -> String {
        let len = self.length();
        let (mut beg, mut end) = (0, len);

        if left {
            for i in 0..len {
                if self[i] <= 32 {
                    beg += 1;
                } else {
                    break;
                }
            }
        }

        if right {
            for i in (0..len).rev() {
                if self[i] <= 32 {
                    end -= 1;
                } else {
                    break;
                }
            }
        }

        if beg == 0 && end == len {
            return self.clone();
        }

        self.substr(beg, end - beg)
    }

    /// Without the leading characters that are in `p_chars`.
    // @godot-symbol: String::lstrip(const String &) const
    pub fn lstrip(&self, chars: &String) -> String {
        let len = self.length();
        let mut beg = 0;

        while beg < len {
            if chars.find_char(self.get(beg), 0) == -1 {
                break;
            }
            beg += 1;
        }

        if beg == 0 {
            return self.clone();
        }

        self.substr(beg, len - beg)
    }

    /// Without the trailing characters that are in `p_chars`.
    // @godot-symbol: String::rstrip(const String &) const
    pub fn rstrip(&self, chars: &String) -> String {
        let len = self.length();
        let mut end = len - 1;

        while end >= 0 {
            if chars.find_char(self.get(end), 0) == -1 {
                break;
            }
            end -= 1;
        }

        if end == len - 1 {
            return self.clone();
        }

        self.substr(0, end + 1)
    }

    // @godot-symbol: String::trim_prefix(const String &) const
    pub fn trim_prefix(&self, prefix: &String) -> String {
        let s = self.clone();
        if s.begins_with(prefix) {
            return s.substr(prefix.length(), -1);
        }
        s
    }

    /// `trim_prefix(const char *)` (`None` for `nullptr`: unchanged, as `begins_with` is
    /// false).
    // @godot-symbol: String::trim_prefix(const char *) const
    pub fn trim_prefix_cstr(&self, prefix: Option<&CStr>) -> String {
        let s = self.clone();
        if s.begins_with_cstr(prefix) {
            let prefix_length = prefix.map_or(0, |p| p.to_bytes().len()) as i32;
            return s.substr(prefix_length, -1);
        }
        s
    }

    // @godot-symbol: String::trim_suffix(const String &) const
    pub fn trim_suffix(&self, suffix: &String) -> String {
        let s = self.clone();
        if s.ends_with(suffix) {
            return s.substr(0, s.length() - suffix.length());
        }
        s
    }

    /// `trim_suffix(const char *)` (`None` for `nullptr`: unchanged, as `ends_with` is
    /// false).
    // @godot-symbol: String::trim_suffix(const char *) const
    pub fn trim_suffix_cstr(&self, suffix: Option<&CStr>) -> String {
        let s = self.clone();
        if s.ends_with_cstr(suffix) {
            let suffix_length = suffix.map_or(0, |p| p.to_bytes().len());
            return s.substr(0, (s.length() as usize).wrapping_sub(suffix_length) as i32);
        }
        s
    }

    /// Right-padded with `p_character` repeated up to `p_min_length` characters.
    /// ADR-0016: `p_min_length - length()` wraps as in the C++ build (a `p_min_length` near
    /// `INT_MIN` then asks for a huge padding, as in C++).
    // @godot-symbol: String::rpad(int, const String &) const
    pub fn rpad(&self, min_length: i32, character: &String) -> String {
        let mut s = self.clone();
        let padding = min_length.wrapping_sub(s.length());
        if padding > 0 {
            s += &character.repeat(padding);
        }
        s
    }

    /// Left-pad with a character (see [`String::rpad`]).
    // @godot-symbol: String::lpad(int, const String &) const
    pub fn lpad(&self, min_length: i32, character: &String) -> String {
        let mut s = self.clone();
        let padding = min_length.wrapping_sub(s.length());
        if padding > 0 {
            s = &character.repeat(padding) + &s;
        }
        s
    }

    /// `p_quotechar + *this + p_quotechar`.
    // @godot-symbol: String::quote(const String &) const
    pub fn quote(&self, quotechar: &String) -> String {
        &(quotechar + self) + quotechar
    }

    /// Without the enclosing quotes, if [`String::is_quoted`].
    // @godot-symbol: String::unquote() const
    pub fn unquote(&self) -> String {
        if !self.is_quoted() {
            return self.clone();
        }

        self.substr(1, self.length() - 2)
    }
}

// --- Replace ------------------------------------------------------------------------------------

/// Every occurrence of `p_key` from `p_from` replaced with `p_with` (case-insensitive with
/// `p_case_insensitive`); the positions are collected in a `LocalVector<int>` first. The
/// sizes mix `int` and `size_t` as in C++ (modular arithmetic, ADR-0016).
// @godot-symbol: _replace_common(const String &, const String &, const String &, bool, int)
fn _replace_common(
    this: &String,
    key: &String,
    with: &String,
    case_insensitive: bool,
    from: i32,
) -> String {
    if key.is_empty() || this.is_empty() {
        return this.clone();
    }

    let key_length = key.length() as u64;

    let mut search_from = from;
    let mut found = LocalVector::<i32>::new();

    loop {
        let result = if case_insensitive {
            this.findn(key, search_from)
        } else {
            this.find(key, search_from)
        };
        if result < 0 {
            break;
        }
        found.push_back(result);
        crate::err_fail_cond_v_msg!((result as u64).wrapping_add(key_length) > i32::MAX as u64 => "(result + key_length) > INT32_MAX", this.clone() => "p_this", "Key length too long");
        search_from = (result as u64).wrapping_add(key_length) as i32;
    }

    if found.is_empty() {
        return this.clone();
    }

    let with_length = with.length();
    let old_length = this.length();
    _replace_found(
        this,
        &found,
        key_length,
        with.span().as_slice(),
        with_length,
        old_length,
    )
}

/// The end of both `_replace_common`: the new string from the positions found.
fn _replace_found(
    this: &String,
    found: &LocalVector<i32>,
    key_length: u64,
    with_ptr: &[char32_t],
    with_length: i32,
    old_length: i32,
) -> String {
    let mut new_string = String::new();
    // `old_length + int(found.size()) * (with_length - key_length) + 1`: `size_t` arithmetic.
    let new_size = (old_length as u64)
        .wrapping_add(
            (found.size() as i32 as u64)
                .wrapping_mul((with_length as u64).wrapping_sub(key_length)),
        )
        .wrapping_add(1);
    let _ = new_string.resize_uninitialized(new_size as i64);

    {
        let new_ptrw = new_string._buffer_mut();
        let old_ptr = this.span().as_slice();
        let mut w = 0;

        let mut last_pos: i32 = 0;

        for &pos in found.as_slice() {
            if last_pos != pos {
                let n = (pos - last_pos) as usize;
                new_ptrw[w..w + n].copy_from_slice(&old_ptr[last_pos as usize..pos as usize]);
                w += n;
            }
            if with_length != 0 {
                new_ptrw[w..w + with_length as usize].copy_from_slice(with_ptr);
                w += with_length as usize;
            }
            last_pos = (pos as u64).wrapping_add(key_length) as i32;
        }

        if last_pos != old_length {
            let n = (old_length - last_pos) as usize;
            new_ptrw[w..w + n].copy_from_slice(&old_ptr[last_pos as usize..]);
            w += n;
        }

        new_ptrw[w] = 0;
    }

    new_string
}

/// `_replace_common` of C strings: the key is searched as by [`String::find_cstr`]; the
/// replacement is the Latin-1 `String(p_with)` (`None` for `nullptr`: an empty string).
// @godot-symbol: _replace_common(const String &, const char *, const char *, bool, int)
fn _replace_common_cstr(
    this: &String,
    key: &CStr,
    with: Option<&CStr>,
    case_insensitive: bool,
    from: i32,
) -> String {
    let key_length = key.to_bytes().len() as u64;

    if key_length == 0 || this.is_empty() {
        return this.clone();
    }

    let mut search_from = from;
    let mut found = LocalVector::<i32>::new();

    loop {
        let result = if case_insensitive {
            this.findn_cstr(key, search_from)
        } else {
            this.find_cstr(key, search_from)
        };
        if result < 0 {
            break;
        }
        found.push_back(result);
        crate::err_fail_cond_v_msg!((result as u64).wrapping_add(key_length) > i32::MAX as u64 => "(result + key_length) > INT32_MAX", this.clone() => "p_this", "Key length too long");
        search_from = (result as u64).wrapping_add(key_length) as i32;
    }

    if found.is_empty() {
        return this.clone();
    }

    // Create string to speed up copying as we can't do `memcopy` between `char32_t` and `char`.
    let with_string = String::from_cstr(with);
    let with_length = with_string.length();
    let old_length = this.length();
    _replace_found(
        this,
        &found,
        key_length,
        with_string.span().as_slice(),
        with_length,
        old_length,
    )
}

impl String {
    /// Every occurrence of `p_key` replaced with `p_with`.
    // @godot-symbol: String::replace(const String &, const String &) const
    pub fn replace(&self, key: &String, with: &String) -> String {
        _replace_common(self, key, with, false, 0)
    }

    /// `replace(const char *, const char *)` (`None` for a `nullptr` `p_with`: removes the
    /// key).
    // @godot-symbol: String::replace(const char *, const char *) const
    pub fn replace_cstr(&self, key: &CStr, with: Option<&CStr>) -> String {
        _replace_common_cstr(self, key, with, false, 0)
    }

    /// Like [`String::replace`], case-insensitive.
    // @godot-symbol: String::replacen(const String &, const String &) const
    pub fn replacen(&self, key: &String, with: &String) -> String {
        _replace_common(self, key, with, true, 0)
    }

    /// Like [`String::replace_cstr`], case-insensitive.
    // @godot-symbol: String::replacen(const char *, const char *) const
    pub fn replacen_cstr(&self, key: &CStr, with: Option<&CStr>) -> String {
        _replace_common_cstr(self, key, with, true, 0)
    }
}

// --- Slices ------------------------------------------------------------------------------------

impl String {
    /// The number of slices that `p_splitter` separates (0 for an empty string or splitter).
    // @godot-symbol: String::get_slice_count(const String &) const
    pub fn get_slice_count(&self, splitter: &String) -> i32 {
        if self.is_empty() {
            return 0;
        }
        if splitter.is_empty() {
            return 0;
        }

        let mut pos = 0;
        let mut slices = 1;

        loop {
            pos = self.find(splitter, pos);
            if pos < 0 {
                break;
            }
            slices += 1;
            pos += splitter.length();
        }

        slices
    }

    /// `get_slice_count(const char *)` (`None` for `nullptr`: 0).
    // @godot-symbol: String::get_slice_count(const char *) const
    pub fn get_slice_count_cstr(&self, splitter: Option<&CStr>) -> i32 {
        if self.is_empty() {
            return 0;
        }
        let Some(splitter) = splitter.filter(|s| !s.is_empty()) else {
            return 0;
        };

        let mut pos = 0;
        let mut slices = 1;
        let splitter_length = splitter.to_bytes().len() as i32;

        loop {
            pos = self.find_cstr(splitter, pos);
            if pos < 0 {
                break;
            }
            slices += 1;
            pos += splitter_length;
        }

        slices
    }

    /// The slice `p_slice` of those that `p_splitter` separates (empty when there is none).
    // @godot-symbol: String::get_slice(const String &, int) const
    pub fn get_slice(&self, splitter: &String, slice: i32) -> String {
        if self.is_empty() || splitter.is_empty() {
            return String::from(c"");
        }

        let mut pos = 0;
        let mut prev_pos = 0;
        //int slices=1;
        if slice < 0 {
            return String::from(c"");
        }
        if self.find(splitter, 0) == -1 {
            return self.clone();
        }

        let mut i = 0;
        loop {
            pos = self.find(splitter, pos);
            if pos == -1 {
                pos = self.length(); //reached end
            }

            let from = prev_pos;
            //int to=pos;

            if slice == i {
                return self.substr(from, pos - from);
            }

            if pos == self.length() {
                //reached end and no find
                break;
            }
            pos += splitter.length();
            prev_pos = pos;
            i += 1;
        }

        String::from(c"") //no find!
    }

    /// `get_slice(const char *, int)` (`None` for `nullptr`: an empty string).
    // @godot-symbol: String::get_slice(const char *, int) const
    pub fn get_slice_cstr(&self, splitter: Option<&CStr>, slice: i32) -> String {
        let splitter = match splitter {
            Some(s) if !self.is_empty() && !s.is_empty() => s,
            _ => return String::from(c""),
        };

        let mut pos = 0;
        let mut prev_pos = 0;
        //int slices=1;
        if slice < 0 {
            return String::from(c"");
        }
        if self.find_cstr(splitter, 0) == -1 {
            return self.clone();
        }

        let mut i = 0;
        let splitter_length = splitter.to_bytes().len() as i32;
        loop {
            pos = self.find_cstr(splitter, pos);
            if pos == -1 {
                pos = self.length(); //reached end
            }

            let from = prev_pos;
            //int to=pos;

            if slice == i {
                return self.substr(from, pos - from);
            }

            if pos == self.length() {
                //reached end and no find
                break;
            }
            pos += splitter_length;
            prev_pos = pos;
            i += 1;
        }

        String::from(c"") //no find!
    }

    /// The slice `p_slice` of those that the character separates; the string ends at its
    /// first NUL character.
    // @godot-symbol: String::get_slicec(char32_t, int) const
    pub fn get_slicec(&self, splitter: char32_t, slice: i32) -> String {
        if self.is_empty() {
            return String::new();
        }

        if slice < 0 {
            return String::new();
        }

        let c = self.get_data_slice();
        let mut i = 0;
        let mut prev = 0;
        let mut count = 0;
        loop {
            let ci = at(c, i as usize);
            if ci == 0 || ci == splitter {
                if slice == count {
                    return self.substr(prev, i - prev);
                } else if ci == 0 {
                    return String::new();
                } else {
                    count += 1;
                    prev = i + 1;
                }
            }

            i += 1;
        }
    }

    /// The words separated by characters `< 33` (`p_maxsplit > 0`: at most that many
    /// splits, the rest of the string last).
    // @godot-symbol: String::split_spaces(int) const
    pub fn split_spaces(&self, maxsplit: i32) -> Vector<String> {
        let mut ret = Vector::<String>::new();
        let mut from = 0;
        let mut i = 0;
        let len = self.length();
        if len == 0 {
            return ret;
        }

        let mut inside = false;

        loop {
            let empty = self[i] < 33;

            if i == 0 {
                inside = !empty;
            }

            if !empty && !inside {
                inside = true;
                from = i;
            }

            if empty && inside {
                if maxsplit > 0 && maxsplit as i64 == ret.size() {
                    // Put rest of the string and leave cycle.
                    ret.push_back(self.substr(from, -1));
                    break;
                }
                ret.push_back(self.substr(from, i - from));
                inside = false;
            }

            if i == len {
                break;
            }
            i += 1;
        }

        ret
    }

    /// The parts that `p_splitter` separates (an empty splitter: every character), empty
    /// parts only with `p_allow_empty`; `p_maxsplit > 0`: at most that many splits, the rest
    /// of the string last.
    // @godot-symbol: String::split(const String &, bool, int) const
    pub fn split(&self, splitter: &String, allow_empty: bool, maxsplit: i32) -> Vector<String> {
        let mut ret = Vector::<String>::new();

        if self.is_empty() {
            if allow_empty {
                ret.push_back(String::from(c""));
            }
            return ret;
        }

        let mut from = 0;
        let len = self.length();

        loop {
            let mut end;
            if splitter.is_empty() {
                end = from + 1;
            } else {
                end = self.find(splitter, from);
                if end < 0 {
                    end = len;
                }
            }
            if allow_empty || (end > from) {
                if maxsplit <= 0 {
                    ret.push_back(self.substr(from, end - from));
                } else {
                    // Put rest of the string and leave cycle.
                    if maxsplit as i64 == ret.size() {
                        ret.push_back(self.substr(from, len));
                        break;
                    }

                    // Otherwise, push items until positive limit is reached.
                    ret.push_back(self.substr(from, end - from));
                }
            }

            if end == len {
                break;
            }

            from = end + splitter.length();
        }

        ret
    }

    /// `split(const char *, bool, int)`. The C++ takes `strlen(p_splitter)` before its
    /// `nullptr` test, so it accepts `nullptr` only for an empty string, where the result is
    /// that of `""`: a `&CStr` covers every call that does not crash.
    // @godot-symbol: String::split(const char *, bool, int) const
    pub fn split_cstr(&self, splitter: &CStr, allow_empty: bool, maxsplit: i32) -> Vector<String> {
        let mut ret = Vector::<String>::new();

        if self.is_empty() {
            if allow_empty {
                ret.push_back(String::from(c""));
            }
            return ret;
        }

        let mut from = 0;
        let len = self.length();
        let splitter_length = splitter.to_bytes().len() as i32;

        loop {
            let mut end;
            if splitter.is_empty() {
                end = from + 1;
            } else {
                end = self.find_cstr(splitter, from);
                if end < 0 {
                    end = len;
                }
            }
            if allow_empty || (end > from) {
                if maxsplit <= 0 {
                    ret.push_back(self.substr(from, end - from));
                } else {
                    // Put rest of the string and leave cycle.
                    if maxsplit as i64 == ret.size() {
                        ret.push_back(self.substr(from, len));
                        break;
                    }

                    // Otherwise, push items until positive limit is reached.
                    ret.push_back(self.substr(from, end - from));
                }
            }

            if end == len {
                break;
            }

            from = end + splitter_length;
        }

        ret
    }

    /// Like [`String::split`], from the end (`p_maxsplit` counts the last splits); the parts
    /// keep their order.
    // @godot-symbol: String::rsplit(const String &, bool, int) const
    pub fn rsplit(&self, splitter: &String, allow_empty: bool, maxsplit: i32) -> Vector<String> {
        let mut ret = Vector::<String>::new();
        let len = self.length();
        let mut remaining_len = len;

        loop {
            if remaining_len < splitter.length() || (maxsplit > 0 && maxsplit as i64 == ret.size())
            {
                // no room for another splitter or hit max splits, push what's left and we're done
                if allow_empty || remaining_len > 0 {
                    ret.push_back(self.substr(0, remaining_len));
                }
                break;
            }

            let mut left_edge;
            if splitter.is_empty() {
                left_edge = remaining_len - 1;
                if left_edge == 0 {
                    left_edge -= 1; // Skip to the < 0 condition.
                }
            } else {
                left_edge = self.rfind(splitter, remaining_len - splitter.length());
            }

            if left_edge < 0 {
                // no more splitters, we're done
                ret.push_back(self.substr(0, remaining_len));
                break;
            }

            let substr_start = left_edge + splitter.length();
            if allow_empty || substr_start < remaining_len {
                ret.push_back(self.substr(substr_start, remaining_len - substr_start));
            }

            remaining_len = left_edge;
        }

        ret.reverse();
        ret
    }

    /// `rsplit(const char *, bool, int)` (the C++ takes `strlen(p_splitter)` first: never
    /// `nullptr`).
    // @godot-symbol: String::rsplit(const char *, bool, int) const
    pub fn rsplit_cstr(&self, splitter: &CStr, allow_empty: bool, maxsplit: i32) -> Vector<String> {
        let mut ret = Vector::<String>::new();
        let len = self.length();
        let splitter_length = splitter.to_bytes().len() as i32;
        let mut remaining_len = len;

        loop {
            if remaining_len < splitter_length || (maxsplit > 0 && maxsplit as i64 == ret.size()) {
                // no room for another splitter or hit max splits, push what's left and we're done
                if allow_empty || remaining_len > 0 {
                    ret.push_back(self.substr(0, remaining_len));
                }
                break;
            }

            let mut left_edge;
            if splitter.is_empty() {
                left_edge = remaining_len - 1;
                if left_edge == 0 {
                    left_edge -= 1; // Skip to the < 0 condition.
                }
            } else {
                left_edge = self.rfind_cstr(splitter, remaining_len - splitter_length);
            }

            if left_edge < 0 {
                // no more splitters, we're done
                ret.push_back(self.substr(0, remaining_len));
                break;
            }

            let substr_start = left_edge + splitter_length;
            if allow_empty || substr_start < remaining_len {
                ret.push_back(self.substr(substr_start, remaining_len - substr_start));
            }

            remaining_len = left_edge;
        }

        ret.reverse();
        ret
    }

    /// The parts with this string between them.
    // @godot-symbol: String::join(const Vector<String> &) const
    pub fn join(&self, parts: &Vector<String>) -> String {
        if parts.is_empty() {
            return String::new();
        } else if parts.size() == 1 {
            return parts[0].clone();
        }

        let this_length = self.length();

        // `(p_parts.size() - 1) * this_length` is an int64_t product stored in an int.
        let mut new_size = ((parts.size() - 1).wrapping_mul(this_length as i64)) as i32;
        for part in parts {
            new_size = new_size.wrapping_add(part.length());
        }
        new_size = new_size.wrapping_add(1);

        let mut ret = String::new();
        let _ = ret.resize_uninitialized(new_size as i64);
        {
            let ret_ptrw = ret._buffer_mut();
            let this_ptr = self.span().as_slice();
            let mut w = 0;

            let mut first = true;
            for part in parts {
                if first {
                    first = false;
                } else if this_length != 0 {
                    ret_ptrw[w..w + this_length as usize].copy_from_slice(this_ptr);
                    w += this_length as usize;
                }

                let part_length = part.length() as usize;
                if part_length != 0 {
                    ret_ptrw[w..w + part_length].copy_from_slice(part.span().as_slice());
                    w += part_length;
                }
            }

            ret_ptrw[w] = 0;
        }

        ret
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
// @godot-wait: String::erase(int, int) const -- core/variant/variant : vformat in the messages of its ERR_FAIL_COND_V_MSG
// @godot-wait: String::strip_escapes() const -- core/variant/variant, core/string/print_string : new_string += c (append_utf32) of characters that may be surrogates or invalid code points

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
