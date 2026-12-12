//! Port of `core/templates/hashfuncs.h` + `core/templates/hashfuncs.cpp`: the hash functions
//! (djb2, Thomas Wang, murmur3, fmix32), the default hasher and key comparator of the hash
//! containers, the prime sizes of hash tables and `fastmod`.
//!
//! The arithmetic is the C++ unsigned arithmetic, modulo 2^32 / 2^64 (`wrapping_*`). C++
//! picks `HashMapHasherDefaultImpl<T>` and `HashMapComparatorDefault<T>` by specialization,
//! and detects `hash()` / `is_same()` methods by SFINAE; Rust has no specialization, so
//! every key type implements [`HashMapHasherDefaultImpl`] and
//! [`HashMapComparatorDefaultImpl`] explicitly (ADR-0014 §4). The macros
//! [`hash_map_hasher_default_enum!`], [`hash_map_hasher_default_self!`],
//! [`hash_map_comparator_default_eq!`] and [`hash_map_comparator_default_self!`] write the
//! implementations that the C++ partial specializations provide.
//!
//! C++ character types are Rust integers: `char16_t` is `u16`, `char32_t` is `u32`
//! ([`crate::typedefs::char32_t`]), `wchar_t` is `i32` (Linux, macOS; `u16` on Windows): their
//! specializations hash exactly like those integers. A C string key (`const char *`, hashed by
//! content but compared by address in C++) is a `&CStr`.
// @godot-unit: core/templates/hashfuncs

// @godot-na: Pair -- forward declaration of the class template of core/templates/pair; Rust needs none (ADR-0013)
// @godot-na: has_hash_method -- SFINAE detection of `uint32_t hash() const`; Rust: explicit implementations (hash_map_hasher_default_self!), ADR-0014 §3-4
// @godot-na: has_hash_method<T, std::enable_if_t<std::is_same_v<decltype(std::declval<const T>().hash()), uint32_t>>> -- SFINAE detection, see has_hash_method (ADR-0014)
// @godot-na: has_hash_method_v -- SFINAE detection, see has_hash_method (ADR-0014)
// @godot-na: has_is_same_method -- SFINAE detection of `bool is_same(const T &) const`; Rust: explicit implementations (hash_map_comparator_default_self!), ADR-0014 §3-4
// @godot-na: has_is_same_method<T, std::enable_if_t<std::is_same_v<decltype(std::declval<const T>().is_same(std::declval<const T>())), bool>>> -- SFINAE detection, see has_is_same_method (ADR-0014)
// @godot-na: has_is_same_method_v -- SFINAE detection, see has_is_same_method (ADR-0014)

use crate::math::math_defs::Math::NaN;
use crate::math::math_defs::real_t;
use crate::math::math_funcs::{is_nan, is_same};
use crate::templates::pair::Pair;
use core::ffi::CStr;
use core::marker::PhantomData;

/// `(float)Math::NaN`: the double quiet NaN converted to `float` (measured by the oracle).
const NaN_FLOAT: f32 = f32::from_bits(0x7fc0_0000);

// ---------------------------------------------------------------------------
// Hash functions

/// DJB2 hash of a C string (its bytes up to the terminating NUL).
// @godot-symbol: hash_djb2(const char *)
#[inline]
pub fn hash_djb2(cstr: &CStr) -> u32 {
    let mut hash: u32 = 5381;
    for &c in cstr.to_bytes() {
        hash = (hash << 5).wrapping_add(hash) ^ c as u32; /* hash * 33 ^ c */
    }
    hash
}

/// `hash_djb2_buffer(const uint8_t *p_buff, int p_len, uint32_t p_prev = 5381)`: the buffer
/// is the slice, its length converted to `int` as at the C++ call sites.
// @godot-symbol: hash_djb2_buffer(const uint8_t *, int, uint32_t)
#[inline]
pub fn hash_djb2_buffer(buff: &[u8], prev: u32) -> u32 {
    let len = buff.len() as i32;
    let mut hash = prev;
    for &c in &buff[..len.max(0) as usize] {
        hash = (hash << 5).wrapping_add(hash) ^ c as u32; /* hash * 33 + c */
    }
    hash
}

/// `hash_djb2_one_32(uint32_t p_in, uint32_t p_prev = 5381)`.
// @godot-symbol: hash_djb2_one_32(uint32_t, uint32_t)
#[inline(always)]
pub const fn hash_djb2_one_32(r#in: u32, prev: u32) -> u32 {
    (prev << 5).wrapping_add(prev) ^ r#in
}

/// Thomas Wang's 64-bit to 32-bit hash function.
// @godot-symbol: hash_one_uint64(const uint64_t)
#[inline(always)]
pub const fn hash_one_uint64(int: u64) -> u32 {
    let mut v = int;
    v = (!v).wrapping_add(v << 18); // v = (v << 18) - v - 1;
    v ^= v >> 31;
    v = v.wrapping_mul(21); // v = (v + (v << 2)) + (v << 4);
    v ^= v >> 11;
    v = v.wrapping_add(v << 6);
    v ^= v >> 22;
    v as u32
}

// @godot-symbol: hash64_murmur3_64(uint64_t, uint64_t)
#[inline(always)]
pub const fn hash64_murmur3_64(key: u64, seed: u64) -> u64 {
    let mut key = key ^ seed;
    key ^= key >> 33;
    key = key.wrapping_mul(0xff51afd7ed558ccd);
    key ^= key >> 33;
    key = key.wrapping_mul(0xc4ceb9fe1a85ec53);
    key ^= key >> 33;
    key
}

// @godot-symbol: #define HASH_MURMUR3_SEED
pub const HASH_MURMUR3_SEED: u32 = 0x7F07C65;

/// Murmurhash3 32-bit version (one 32-bit block; the default seed is `HASH_MURMUR3_SEED`).
// @godot-symbol: hash_murmur3_one_32(uint32_t, uint32_t)
#[inline(always)]
pub const fn hash_murmur3_one_32(r#in: u32, seed: u32) -> u32 {
    let mut r#in = r#in.wrapping_mul(0xcc9e2d51);
    r#in = r#in.rotate_left(15); // (p_in << 15) | (p_in >> 17)
    r#in = r#in.wrapping_mul(0x1b873593);

    let mut seed = seed ^ r#in;
    seed = seed.rotate_left(13); // (p_seed << 13) | (p_seed >> 19)
    seed.wrapping_mul(5).wrapping_add(0xe6546b64)
}

// @godot-symbol: hash_murmur3_one_64(uint64_t, uint32_t)
#[inline(always)]
pub const fn hash_murmur3_one_64(r#in: u64, seed: u32) -> u32 {
    let seed = hash_murmur3_one_32((r#in & 0xFFFFFFFF) as u32, seed);
    hash_murmur3_one_32((r#in >> 32) as u32, seed)
}

/// `+0.0`, `-0.0` and every NaN hash the same.
// @godot-symbol: hash_murmur3_one_float(float, uint32_t)
pub fn hash_murmur3_one_float(r#in: f32, seed: u32) -> u32 {
    // Normalize +/- 0.0 and NaN values so they hash the same.
    let f = if r#in == 0.0 {
        0.0
    } else if is_nan(r#in) {
        NaN_FLOAT
    } else {
        r#in
    };
    hash_murmur3_one_32(f.to_bits(), seed)
}

/// `+0.0`, `-0.0` and every NaN hash the same.
// @godot-symbol: hash_murmur3_one_double(double, uint32_t)
pub fn hash_murmur3_one_double(r#in: f64, seed: u32) -> u32 {
    hash_murmur3_one_64(normalized_double(r#in).to_bits(), seed)
}

/// The `double` normalization of the `.cpp` functions: `+0.0` for `±0.0`, `Math::NaN` for
/// every NaN.
#[inline(always)]
fn normalized_double(r#in: f64) -> f64 {
    // Normalize +/- 0.0 and NaN values so they hash the same.
    if r#in == 0.0 {
        0.0
    } else if is_nan(r#in) {
        NaN
    } else {
        r#in
    }
}

// @godot-symbol: hash_murmur3_one_real(real_t, uint32_t)
#[inline(always)]
pub fn hash_murmur3_one_real(r#in: real_t, seed: u32) -> u32 {
    #[cfg(feature = "double-precision")]
    {
        hash_murmur3_one_double(r#in, seed)
    }
    #[cfg(not(feature = "double-precision"))]
    {
        hash_murmur3_one_float(r#in, seed)
    }
}

/// `(p_x << p_r) | (p_x >> (32 - p_r))`: a rotation for `p_r` in 1..=31. Out of that range
/// the C++ shifts are undefined; the shift amounts wrap modulo 32, as x86 does (ADR-0016).
// @godot-symbol: hash_rotl32(uint32_t, int8_t)
#[inline(always)]
pub const fn hash_rotl32(x: u32, r: i8) -> u32 {
    x.wrapping_shl(r as u32) | x.wrapping_shr((32 - r as i32) as u32)
}

// @godot-symbol: hash_fmix32(uint32_t)
#[inline(always)]
pub const fn hash_fmix32(h: u32) -> u32 {
    let mut h = h;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85ebca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2ae35);
    h ^= h >> 16;

    h
}

/// Murmurhash3 32-bit of a buffer: the bytes of the slice, its length converted to `int` as
/// at the C++ call sites (`hash_murmur3_buffer(const void *p_key, int p_length, ...)`).
// @godot-symbol: hash_murmur3_buffer(const void *, int, uint32_t)
pub fn hash_murmur3_buffer(key: &[u8], seed: u32) -> u32 {
    let length = key.len() as i32;
    // `p_length / sizeof(uint32_t)`: `int` / `size_t`, back to `int`.
    let nblocks = ((length as i64 as u64) / 4) as i32;

    let mut h1 = seed;

    const c1: u32 = 0xcc9e2d51;
    const c2: u32 = 0x1b873593;

    for i in 0..nblocks.max(0) as usize {
        let block = &key[i * 4..i * 4 + 4];
        let mut k1 = u32::from_ne_bytes([block[0], block[1], block[2], block[3]]);

        k1 = k1.wrapping_mul(c1);
        k1 = hash_rotl32(k1, 15);
        k1 = k1.wrapping_mul(c2);

        h1 ^= k1;
        h1 = hash_rotl32(h1, 13);
        h1 = h1.wrapping_mul(5).wrapping_add(0xe6546b64);
    }

    // ADR-0024: a length over `INT_MAX` makes the block count negative; the C++ then reads
    // the tail before the buffer (`p_key + nblocks * 4`, undefined behavior). The slice range
    // is out of bounds here: a panic instead.
    let tail = &key[(nblocks as isize * 4) as usize..];

    let mut k1: u32 = 0;

    let rem = length & 3;
    if rem == 3 {
        k1 ^= (tail[2] as u32) << 16;
    }
    if rem >= 2 {
        k1 ^= (tail[1] as u32) << 8;
    }
    if rem >= 1 {
        k1 ^= tail[0] as u32;
        k1 = k1.wrapping_mul(c1);
        k1 = hash_rotl32(k1, 15);
        k1 = k1.wrapping_mul(c2);
        h1 ^= k1;
    }

    // Finalize with additional bit mixing.
    h1 ^= length as u32;
    hash_fmix32(h1)
}

/// djb2 step with a `double` (normalized as in `hash_murmur3_one_double`); note the `+`.
// @godot-symbol: hash_djb2_one_float(double, uint32_t)
pub fn hash_djb2_one_float(r#in: f64, prev: u32) -> u32 {
    (prev << 5)
        .wrapping_add(prev)
        .wrapping_add(hash_one_uint64(normalized_double(r#in).to_bits()))
}

// @godot-symbol: hash_djb2_one_float_64(double, uint64_t)
pub fn hash_djb2_one_float_64(r#in: f64, prev: u64) -> u64 {
    (prev << 5)
        .wrapping_add(prev)
        .wrapping_add(normalized_double(r#in).to_bits())
}

// @godot-symbol: hash_djb2_one_64(uint64_t, uint64_t)
#[inline(always)]
pub const fn hash_djb2_one_64(r#in: u64, prev: u64) -> u64 {
    (prev << 5).wrapping_add(prev) ^ r#in
}

// ---------------------------------------------------------------------------
// Default hasher

/// `template <typename T, typename = void> struct HashMapHasherDefaultImpl`: how
/// `HashMapHasherDefault` hashes a `T`. A type without implementation cannot be a key, as a
/// C++ type without specialization (the primary template has no `hash`).
// @godot-symbol: HashMapHasherDefaultImpl
pub trait HashMapHasherDefaultImpl {
    fn hash(value: &Self) -> u32;
}

/// `struct HashMapHasherDefault`.
// @godot-symbol: HashMapHasherDefault
#[derive(Debug, Default, Clone, Copy)]
pub struct HashMapHasherDefault;

impl HashMapHasherDefault {
    // @godot-symbol: HashMapHasherDefault::hash(const T &)
    #[inline(always)]
    pub fn hash<T: HashMapHasherDefaultImpl + ?Sized>(value: &T) -> u32 {
        T::hash(value)
    }
}

/// References decay to the referred type (`std::decay_t`).
impl<T: HashMapHasherDefaultImpl + ?Sized> HashMapHasherDefaultImpl for &T {
    #[inline(always)]
    fn hash(value: &Self) -> u32 {
        T::hash(*value)
    }
}

// For pointer types: the address.
// @godot-symbol: HashMapHasherDefaultImpl<T *>
impl<T: ?Sized> HashMapHasherDefaultImpl for *const T {
    // @godot-symbol: HashMapHasherDefaultImpl<T *>::hash(const T *)
    #[inline(always)]
    fn hash(pointer: &Self) -> u32 {
        hash_one_uint64(pointer.cast::<()>().addr() as u64)
    }
}

impl<T: ?Sized> HashMapHasherDefaultImpl for *mut T {
    #[inline(always)]
    fn hash(pointer: &Self) -> u32 {
        hash_one_uint64(pointer.cast::<()>().addr() as u64)
    }
}

// C strings: their content (djb2).
// @godot-symbol: HashMapHasherDefaultImpl<char *>
// @godot-symbol: HashMapHasherDefaultImpl<const char *>
impl HashMapHasherDefaultImpl for CStr {
    // @godot-symbol: HashMapHasherDefaultImpl<char *>::hash(const char *)
    #[inline(always)]
    fn hash(cstr: &Self) -> u32 {
        hash_djb2(cstr)
    }
}

macro_rules! impl_hasher_fmix32 {
    ($($t:ty),*) => {$(
        impl HashMapHasherDefaultImpl for $t {
            #[inline(always)]
            fn hash(int: &Self) -> u32 {
                hash_fmix32(*int as u32)
            }
        }
    )*};
}
macro_rules! impl_hasher_uint64 {
    ($($t:ty),*) => {$(
        impl HashMapHasherDefaultImpl for $t {
            #[inline(always)]
            fn hash(int: &Self) -> u32 {
                hash_one_uint64(*int as u64)
            }
        }
    )*};
}

// `hash_fmix32(uint32_t(p_int))` (signed values are sign-extended, as the C++ conversion).
// `wchar_t` is `int32_t` on Linux and macOS (`uint16_t` on Windows), `char16_t` is
// `uint16_t`, `char32_t` is `uint32_t`.
// @godot-symbol: HashMapHasherDefaultImpl<uint32_t>
// @godot-symbol: HashMapHasherDefaultImpl<uint32_t>::hash(const uint32_t)
// @godot-symbol: HashMapHasherDefaultImpl<int32_t>
// @godot-symbol: HashMapHasherDefaultImpl<int32_t>::hash(const int32_t)
// @godot-symbol: HashMapHasherDefaultImpl<uint16_t>
// @godot-symbol: HashMapHasherDefaultImpl<uint16_t>::hash(const uint16_t)
// @godot-symbol: HashMapHasherDefaultImpl<int16_t>
// @godot-symbol: HashMapHasherDefaultImpl<int16_t>::hash(const int16_t)
// @godot-symbol: HashMapHasherDefaultImpl<uint8_t>
// @godot-symbol: HashMapHasherDefaultImpl<uint8_t>::hash(const uint8_t)
// @godot-symbol: HashMapHasherDefaultImpl<int8_t>
// @godot-symbol: HashMapHasherDefaultImpl<int8_t>::hash(const int8_t)
// @godot-symbol: HashMapHasherDefaultImpl<wchar_t>
// @godot-symbol: HashMapHasherDefaultImpl<wchar_t>::hash(const wchar_t)
// @godot-symbol: HashMapHasherDefaultImpl<char16_t>
// @godot-symbol: HashMapHasherDefaultImpl<char16_t>::hash(const char16_t)
// @godot-symbol: HashMapHasherDefaultImpl<char32_t>
// @godot-symbol: HashMapHasherDefaultImpl<char32_t>::hash(const char32_t)
impl_hasher_fmix32!(u32, i32, u16, i16, u8, i8);

// `hash_one_uint64(uint64_t(p_int))`.
// @godot-symbol: HashMapHasherDefaultImpl<uint64_t>
// @godot-symbol: HashMapHasherDefaultImpl<uint64_t>::hash(const uint64_t)
// @godot-symbol: HashMapHasherDefaultImpl<int64_t>
// @godot-symbol: HashMapHasherDefaultImpl<int64_t>::hash(const int64_t)
impl_hasher_uint64!(u64, i64);

// `size_t` / `ssize_t` keys are `uint64_t` / `int64_t` on 64-bit targets and `uint32_t` /
// `int32_t` on 32-bit ones in C++.
#[cfg(target_pointer_width = "64")]
impl_hasher_uint64!(usize, isize);
#[cfg(not(target_pointer_width = "64"))]
impl_hasher_fmix32!(usize, isize);

// @godot-symbol: HashMapHasherDefaultImpl<float>
impl HashMapHasherDefaultImpl for f32 {
    // @godot-symbol: HashMapHasherDefaultImpl<float>::hash(const float)
    #[inline(always)]
    fn hash(float: &Self) -> u32 {
        hash_murmur3_one_float(*float, HASH_MURMUR3_SEED)
    }
}

// @godot-symbol: HashMapHasherDefaultImpl<double>
impl HashMapHasherDefaultImpl for f64 {
    // @godot-symbol: HashMapHasherDefaultImpl<double>::hash(const double)
    #[inline(always)]
    fn hash(double: &Self) -> u32 {
        hash_murmur3_one_double(*double, HASH_MURMUR3_SEED)
    }
}

// @godot-symbol: HashMapHasherDefaultImpl<Pair<F, S>>
impl<F: HashMapHasherDefaultImpl, S: HashMapHasherDefaultImpl> HashMapHasherDefaultImpl
    for Pair<F, S>
{
    // @godot-symbol: HashMapHasherDefaultImpl<Pair<F, S>>::hash(const Pair<F, S> &)
    #[inline(always)]
    fn hash(pair: &Self) -> u32 {
        let h1 = HashMapHasherDefault::hash(&pair.first) as u64;
        let h2 = HashMapHasherDefault::hash(&pair.second) as u64;
        hash_one_uint64((h1 << 32) | h2)
    }
}

/// `HashMapHasherDefaultImpl<T, std::enable_if_t<std::is_enum_v<T>>>`: a C++ enum hashes as
/// its underlying integer. `hash_map_hasher_default_enum!(Key => i32, |key| key.0);`
// @godot-symbol: HashMapHasherDefaultImpl<T, std::enable_if_t<std::is_enum_v<T>>>
// @godot-symbol: HashMapHasherDefaultImpl<T, std::enable_if_t<std::is_enum_v<T>>>::hash(T)
#[macro_export]
macro_rules! hash_map_hasher_default_enum {
    ($t:ty => $underlying:ty, |$value:ident| $to_underlying:expr) => {
        impl $crate::templates::hashfuncs::HashMapHasherDefaultImpl for $t {
            #[inline(always)]
            fn hash($value: &Self) -> u32 {
                let underlying: $underlying = $to_underlying;
                <$underlying as $crate::templates::hashfuncs::HashMapHasherDefaultImpl>::hash(
                    &underlying,
                )
            }
        }
    };
}

/// `HashMapHasherDefaultImpl<T, std::enable_if_t<has_hash_method_v<T>>>`: a type with a
/// `hash(&self) -> u32` method hashes with it ("self hashing types").
/// `hash_map_hasher_default_self!(String);`
// @godot-symbol: HashMapHasherDefaultImpl<T, std::enable_if_t<has_hash_method_v<T>>>
// @godot-symbol: HashMapHasherDefaultImpl<T, std::enable_if_t<has_hash_method_v<T>>>::hash(const T &)
#[macro_export]
macro_rules! hash_map_hasher_default_self {
    ($($t:ty),* $(,)?) => {$(
        impl $crate::templates::hashfuncs::HashMapHasherDefaultImpl for $t {
            #[inline(always)]
            fn hash(value: &Self) -> u32 {
                <$t>::hash(value)
            }
        }
    )*};
}

/// `struct HashHasher`: for keys that are already hashes.
// @godot-symbol: HashHasher
#[derive(Debug, Default, Clone, Copy)]
pub struct HashHasher;

impl HashHasher {
    // @godot-symbol: HashHasher::hash(const int32_t)
    #[inline(always)]
    pub const fn hash_i32(hash: i32) -> u32 {
        hash as u32
    }

    // @godot-symbol: HashHasher::hash(const uint32_t)
    #[inline(always)]
    pub const fn hash_u32(hash: u32) -> u32 {
        hash
    }

    // @godot-symbol: HashHasher::hash(const int64_t)
    #[inline(always)]
    pub const fn hash_i64(hash: i64) -> u64 {
        hash as u64
    }

    // @godot-symbol: HashHasher::hash(const uint64_t)
    #[inline(always)]
    pub const fn hash_u64(hash: u64) -> u64 {
        hash
    }
}

// ---------------------------------------------------------------------------
// Default key comparator

/// `template <typename T, typename = void> struct HashMapComparatorDefault`: the key
/// equality of the hash containers, `compare` given by [`HashMapComparatorDefaultImpl`].
// @godot-symbol: HashMapComparatorDefault
pub struct HashMapComparatorDefault<T: ?Sized>(PhantomData<fn(&T)>);

/// How `HashMapComparatorDefault<T>` compares two `T` (explicit implementations: `==` for
/// the primary template, `hash_map_comparator_default_eq!`; `Math::is_same` for `float` and
/// `double`; `is_same()` for self comparing types, `hash_map_comparator_default_self!`).
pub trait HashMapComparatorDefaultImpl {
    fn compare(lhs: &Self, rhs: &Self) -> bool;
}

impl<T: ?Sized> HashMapComparatorDefault<T> {
    pub const fn new() -> Self {
        HashMapComparatorDefault(PhantomData)
    }
}

impl<T: ?Sized> Default for HashMapComparatorDefault<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: ?Sized> Clone for HashMapComparatorDefault<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: ?Sized> Copy for HashMapComparatorDefault<T> {}

impl<T: HashMapComparatorDefaultImpl + ?Sized> HashMapComparatorDefault<T> {
    #[inline(always)]
    pub fn compare(lhs: &T, rhs: &T) -> bool {
        T::compare(lhs, rhs)
    }
}

/// The primary template, `p_lhs == p_rhs`, for the listed types:
/// `hash_map_comparator_default_eq!(MyEnum);`
// @godot-symbol: HashMapComparatorDefault::compare(const T &, const T &)
#[macro_export]
macro_rules! hash_map_comparator_default_eq {
    ($($t:ty),* $(,)?) => {$(
        impl $crate::templates::hashfuncs::HashMapComparatorDefaultImpl for $t {
            #[inline(always)]
            fn compare(lhs: &Self, rhs: &Self) -> bool {
                lhs == rhs
            }
        }
    )*};
}

/// `HashMapComparatorDefault<T, std::enable_if_t<has_is_same_method_v<T>>>`: a type with an
/// `is_same(&self, &Self) -> bool` method compares with it ("self comparing types").
// @godot-symbol: HashMapComparatorDefault<T, std::enable_if_t<has_is_same_method_v<T>>>
// @godot-symbol: HashMapComparatorDefault<T, std::enable_if_t<has_is_same_method_v<T>>>::compare(const T &, const T &)
#[macro_export]
macro_rules! hash_map_comparator_default_self {
    ($($t:ty),* $(,)?) => {$(
        impl $crate::templates::hashfuncs::HashMapComparatorDefaultImpl for $t {
            #[inline(always)]
            fn compare(lhs: &Self, rhs: &Self) -> bool {
                lhs.is_same(rhs)
            }
        }
    )*};
}

hash_map_comparator_default_eq!(bool, u8, i8, u16, i16, u32, i32, u64, i64, usize, isize);

/// References decay to the referred type (`std::decay_t`).
impl<T: HashMapComparatorDefaultImpl + ?Sized> HashMapComparatorDefaultImpl for &T {
    #[inline(always)]
    fn compare(lhs: &Self, rhs: &Self) -> bool {
        T::compare(*lhs, *rhs)
    }
}

/// Pointers: the primary template, `==` on the addresses.
impl<T: ?Sized> HashMapComparatorDefaultImpl for *const T {
    #[inline(always)]
    fn compare(lhs: &Self, rhs: &Self) -> bool {
        core::ptr::eq(*lhs, *rhs)
    }
}

impl<T: ?Sized> HashMapComparatorDefaultImpl for *mut T {
    #[inline(always)]
    fn compare(lhs: &Self, rhs: &Self) -> bool {
        core::ptr::eq(*lhs, *rhs)
    }
}

/// C strings: the primary template compares the `const char *` pointers (addresses), not
/// the content that `HashMapHasherDefault` hashes.
impl HashMapComparatorDefaultImpl for CStr {
    #[inline(always)]
    fn compare(lhs: &Self, rhs: &Self) -> bool {
        core::ptr::eq(lhs, rhs)
    }
}

/// `Pair::operator==` (plain `==` on the members, even for `float` members).
impl<F: PartialEq, S: PartialEq> HashMapComparatorDefaultImpl for Pair<F, S> {
    #[inline(always)]
    fn compare(lhs: &Self, rhs: &Self) -> bool {
        lhs == rhs
    }
}

// @godot-symbol: HashMapComparatorDefault<float>
impl HashMapComparatorDefaultImpl for f32 {
    /// Equal, or both NaN (`Math::is_same`).
    // @godot-symbol: HashMapComparatorDefault<float>::compare(const float &, const float &)
    #[inline(always)]
    fn compare(lhs: &Self, rhs: &Self) -> bool {
        is_same(*lhs, *rhs)
    }
}

// @godot-symbol: HashMapComparatorDefault<double>
impl HashMapComparatorDefaultImpl for f64 {
    /// Equal, or both NaN (`Math::is_same`).
    // @godot-symbol: HashMapComparatorDefault<double>::compare(const double &, const double &)
    #[inline(always)]
    fn compare(lhs: &Self, rhs: &Self) -> bool {
        is_same(*lhs, *rhs)
    }
}

// ---------------------------------------------------------------------------
// Hash table sizes

// @godot-symbol: HASH_TABLE_SIZE_MAX
pub const HASH_TABLE_SIZE_MAX: u32 = 29;

// @godot-symbol: hash_table_size_primes
pub const hash_table_size_primes: [u32; HASH_TABLE_SIZE_MAX as usize] = [
    5, 13, 23, 47, 97, 193, 389, 769, 1543, 3079, 6151, 12289, 24593, 49157, 98317, 196613, 393241,
    786433, 1572869, 3145739, 6291469, 12582917, 25165843, 50331653, 100663319, 201326611,
    402653189, 805306457, 1610612741,
];

/// Computed with `elem_i = UINT64_C(0xFFFFFFFFFFFFFFFF) / d_i + 1`, where `d_i` is the
/// i-th element of `hash_table_size_primes`.
// @godot-symbol: hash_table_size_primes_inv
pub const hash_table_size_primes_inv: [u64; HASH_TABLE_SIZE_MAX as usize] = [
    3689348814741910324,
    1418980313362273202,
    802032351030850071,
    392483916461905354,
    190172619316593316,
    95578984837873325,
    47420935922132524,
    23987963684927896,
    11955116055547344,
    5991147799191151,
    2998982941588287,
    1501077717772769,
    750081082979285,
    375261795343686,
    187625172388393,
    93822606204624,
    46909513691883,
    23456218233098,
    11728086747027,
    5864041509391,
    2932024948977,
    1466014921160,
    733007198436,
    366503839517,
    183251896093,
    91625960335,
    45812983922,
    22906489714,
    11453246088,
];

/// Fastmod computes `n mod d` given the precomputed `c` much faster than `n % d` (Lemire et
/// al., "Faster Remainder by Direct Computation"). The 64×64→128-bit product of the
/// `__int128` / `__umulh` branches; Rust has 128-bit integers on every target (the C++
/// falls back to `p_n % p_d` where it has none, which is the same for the `c` of `d`).
// @godot-symbol: fastmod(const uint32_t, const uint64_t, const uint32_t)
#[inline(always)]
pub const fn fastmod(n: u32, c: u64, d: u32) -> u32 {
    let lowbits = c.wrapping_mul(n as u64);
    ((lowbits as u128 * d as u128) >> 64) as u64 as u32
}
