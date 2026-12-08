//! Port of `core/templates/bit_field.h` — a set of flags of an enum type, stored
//! in a `uint64_t`.
// @godot-unit: core/templates/bit_field

use crate::typedefs::is_zero_constructible;
use core::marker::PhantomData;

/// Enum types usable as `BitField<T>` flags (`static_assert(std::is_enum_v<T>)`).
///
/// A C++ flags enum holds combined values that are not enumerators
/// (`MOUSE_BUTTON_MASK_LEFT | MOUSE_BUTTON_MASK_RIGHT`); a Rust `enum` cannot, so
/// flag enums are ported as `#[repr(transparent)]` integer newtypes (like
/// `InlineAlignment`) implementing this trait.
pub trait BitFieldEnum: Copy {
    /// `static_cast<uint64_t>(p_value)` (sign-extending for signed underlying types).
    fn to_u64(self) -> u64;
    /// `static_cast<T>(value)` (truncating to the underlying type).
    fn from_u64(value: u64) -> Self;
}

/// Arithmetic types accepted by the templated `BitField(V)` constructor and
/// `explicit operator V()` (`std::is_arithmetic_v<V>`).
pub trait BitFieldArithmetic: Copy {
    /// `static_cast<uint64_t>(v)`.
    fn to_u64(self) -> u64;
    /// `static_cast<V>(value)`.
    fn from_u64(value: u64) -> Self;
}

macro_rules! arith_int {
    ($($t:ty),*) => { $(
        impl BitFieldArithmetic for $t {
            #[inline(always)]
            fn to_u64(self) -> u64 { self as u64 }
            #[inline(always)]
            fn from_u64(value: u64) -> Self { value as $t }
        }
    )* };
}
arith_int!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

impl BitFieldArithmetic for bool {
    #[inline(always)]
    fn to_u64(self) -> u64 {
        self as u64
    }
    #[inline(always)]
    fn from_u64(value: u64) -> Self {
        value != 0
    }
}

macro_rules! arith_float {
    ($($t:ty),*) => { $(
        impl BitFieldArithmetic for $t {
            /// In range: truncation, as in C++. Negative values (UB in C++) give the
            /// x86-64 result `(uint64_t)(int64_t)v`; out of range saturates (UB in C++).
            #[inline(always)]
            fn to_u64(self) -> u64 {
                if self < 0.0 { (self as i64) as u64 } else { self as u64 }
            }
            #[inline(always)]
            fn from_u64(value: u64) -> Self { value as $t }
        }
    )* };
}
arith_float!(f32, f64);

/// `template <typename T> class BitField`.
// @godot-symbol: BitField
pub struct BitField<T> {
    // @godot-symbol: BitField::value
    value: u64,
    _enum: PhantomData<T>,
}

impl<T> Clone for BitField<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for BitField<T> {}

impl<T> core::fmt::Debug for BitField<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "BitField({:#x})", self.value)
    }
}

/// Not in the C++ class itself, where `bf == FLAG` compiles through the implicit
/// conversion to `T`; compares the stored bits.
impl<T> PartialEq for BitField<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}
impl<T> Eq for BitField<T> {}

impl<T> core::hash::Hash for BitField<T> {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

/// `constexpr BitField() = default;` — zero (value-initialized; a default-initialized
/// C++ `BitField` is indeterminate, Rust never is).
// @godot-symbol: BitField::BitField<T>()
impl<T> Default for BitField<T> {
    fn default() -> Self {
        Self::from_bits(0)
    }
}

/// `BitField(T p_value)`.
// @godot-symbol: BitField::BitField<T>(T)
impl<T: BitFieldEnum> From<T> for BitField<T> {
    #[inline(always)]
    fn from(value: T) -> Self {
        Self::from_bits(value.to_u64())
    }
}

impl<T> BitField<T> {
    /// The raw constructor from the stored `uint64_t`.
    #[inline(always)]
    pub const fn from_bits(value: u64) -> Self {
        BitField {
            value,
            _enum: PhantomData,
        }
    }

    /// The stored `uint64_t`.
    #[inline(always)]
    pub const fn bits(self) -> u64 {
        self.value
    }

    /// `template <typename V> BitField(V p_value)` for arithmetic `V` (implicit in C++
    /// for unscoped enums, explicit otherwise; Rust conversions are always explicit).
    // @godot-symbol: BitField::BitField<T>(V)
    #[inline(always)]
    pub fn from_arithmetic<V: BitFieldArithmetic>(value: V) -> Self {
        Self::from_bits(value.to_u64())
    }

    /// `explicit operator V() const` for arithmetic `V`.
    // @godot-symbol: BitField::operator type-parameter-1-0() const
    #[inline(always)]
    pub fn to_arithmetic<V: BitFieldArithmetic>(self) -> V {
        V::from_u64(self.value)
    }

    // @godot-symbol: BitField::set_flag(BitField<T>)
    #[inline(always)]
    pub fn set_flag(&mut self, flag: impl Into<BitField<T>>) {
        self.value |= flag.into().value;
    }

    // @godot-symbol: BitField::has_flag(BitField<T>) const
    #[inline(always)]
    pub fn has_flag(&self, flag: impl Into<BitField<T>>) -> bool {
        self.value & flag.into().value != 0
    }

    // @godot-symbol: BitField::is_empty() const
    #[inline(always)]
    pub const fn is_empty(&self) -> bool {
        self.value == 0
    }

    // @godot-symbol: BitField::clear_flag(BitField<T>)
    #[inline(always)]
    pub fn clear_flag(&mut self, flag: impl Into<BitField<T>>) {
        self.value &= !flag.into().value;
    }

    // @godot-symbol: BitField::clear()
    #[inline(always)]
    pub fn clear(&mut self) {
        self.value = 0;
    }

    // @godot-symbol: BitField::get_combined(BitField<T>) const
    #[inline(always)]
    #[must_use]
    pub fn get_combined(&self, other: impl Into<BitField<T>>) -> Self {
        Self::from_bits(self.value | other.into().value)
    }

    // @godot-symbol: BitField::get_shared(BitField<T>) const
    #[inline(always)]
    #[must_use]
    pub fn get_shared(&self, other: impl Into<BitField<T>>) -> Self {
        Self::from_bits(self.value & other.into().value)
    }

    // @godot-symbol: BitField::get_different(BitField<T>) const
    #[inline(always)]
    #[must_use]
    pub fn get_different(&self, other: impl Into<BitField<T>>) -> Self {
        Self::from_bits(self.value ^ other.into().value)
    }
}

impl<T: BitFieldEnum> BitField<T> {
    /// `operator T() const` — `static_cast<T>(value)`.
    // @godot-symbol: BitField::operator type-parameter-0-0() const
    #[inline(always)]
    pub fn to_enum(self) -> T {
        T::from_u64(self.value)
    }
}

// "Implicitly zero-constructible as a trivially-constructible type."
// SAFETY: a single u64, zero == default.
unsafe impl<T> is_zero_constructible for BitField<T> {
    const VALUE: bool = true;
}
