//! Port of `core/math/math_funcs_binary.h` — powers of two and bit shifts
//! (C++ `namespace Math`).
//!
//! The `uint64_t` overloads keep the C++ name; the `uint32_t` overloads take the
//! `_u32` suffix (ADR-0005). Templates are generic over [`BinaryInt`].
//! Every quirk of the C++ code is kept on purpose and covered by the oracle
//! goldens (e.g. `nearest_shift` never tests the top bit, so
//! `nearest_shift(1 << 63) == 0`; `closest_power_of_2(u64::MAX) == 0`;
//! `floor_log2(x) == x` for `x < 2`, negatives included).
//! Where the C++ templates have signed-overflow UB (`--INT_MIN`, `++INT_MAX`),
//! Rust wraps (the result of the C++ binary on every supported target).
// @godot-unit: core/math/math_funcs_binary

/// Integer types accepted by the C++ templates of this header.
pub trait BinaryInt: Copy + PartialOrd {
    #[doc(hidden)]
    fn _is_power_of_2(self) -> bool;
    #[doc(hidden)]
    fn _nearest_power_of_2_templated(self) -> Self;
    #[doc(hidden)]
    fn _floor_log2(self) -> Self;
}

macro_rules! impl_binary_int {
    // $p: the type C++ integer promotion computes in (int for types narrower than int).
    ($($t:ty => $p:ty),* $(,)?) => { $(
        impl BinaryInt for $t {
            #[inline]
            fn _is_power_of_2(self) -> bool {
                let x = self as $p;
                x != 0 && (x & x.wrapping_sub(1)) == 0
            }
            #[inline]
            fn _nearest_power_of_2_templated(self) -> Self {
                let mut n = self.wrapping_sub(1);
                // get_shift_from_power_of_2(sizeof(T)) + 3 == log2(bits of T).
                let shift_steps = <$t>::BITS.trailing_zeros();
                for i in 0..shift_steps {
                    n |= n >> (1u32 << i);
                }
                n.wrapping_add(1)
            }
            #[inline]
            fn _floor_log2(self) -> Self {
                // p_x < 2 ? p_x : 1 + floor_log2(p_x >> 1)
                let mut x = self;
                let mut depth: $t = 0;
                while x >= 2 {
                    x >>= 1;
                    depth += 1;
                }
                depth + x
            }
        }
    )* };
}
impl_binary_int!(
    i8 => i32, i16 => i32, i32 => i32, i64 => i64, isize => isize,
    u8 => i32, u16 => i32, u32 => u32, u64 => u64, usize => usize,
);

/// Returns `true` if a positive integer is a power of 2, `false` otherwise.
// @godot-symbol: Math::is_power_of_2(const T)
#[inline]
pub fn is_power_of_2<T: BinaryInt>(x: T) -> bool {
    x._is_power_of_2()
}

/// Next power of 2 (`0` for `0`; wraps to `0` above `1 << 63`).
// @godot-symbol: Math::next_power_of_2(uint64_t)
#[inline]
pub const fn next_power_of_2(mut number: u64) -> u64 {
    if number == 0 {
        return 0;
    }
    number -= 1;
    number |= number >> 1;
    number |= number >> 2;
    number |= number >> 4;
    number |= number >> 8;
    number |= number >> 16;
    number |= number >> 32;
    number.wrapping_add(1)
}

// @godot-symbol: Math::next_power_of_2(uint32_t)
#[inline]
pub const fn next_power_of_2_u32(mut number: u32) -> u32 {
    if number == 0 {
        return 0;
    }
    number -= 1;
    number |= number >> 1;
    number |= number >> 2;
    number |= number >> 4;
    number |= number >> 8;
    number |= number >> 16;
    number.wrapping_add(1)
}

/// Previous power of 2 (`0` for `0`).
// @godot-symbol: Math::previous_power_of_2(uint64_t)
#[inline]
pub const fn previous_power_of_2(mut number: u64) -> u64 {
    number |= number >> 1;
    number |= number >> 2;
    number |= number >> 4;
    number |= number >> 8;
    number |= number >> 16;
    number |= number >> 32;
    number - (number >> 1)
}

// @godot-symbol: Math::previous_power_of_2(uint32_t)
#[inline]
pub const fn previous_power_of_2_u32(mut number: u32) -> u32 {
    number |= number >> 1;
    number |= number >> 2;
    number |= number >> 4;
    number |= number >> 8;
    number |= number >> 16;
    number - (number >> 1)
}

/// Closest power of 2 (ties go up; unsigned wrap-around as in C++).
// @godot-symbol: Math::closest_power_of_2(uint64_t)
#[inline]
pub const fn closest_power_of_2(number: u64) -> u64 {
    let nx = next_power_of_2(number);
    let px = previous_power_of_2(number);
    if nx.wrapping_sub(number) > number.wrapping_sub(px) {
        px
    } else {
        nx
    }
}

// @godot-symbol: Math::closest_power_of_2(uint32_t)
#[inline]
pub const fn closest_power_of_2_u32(number: u32) -> u32 {
    let nx = next_power_of_2_u32(number);
    let px = previous_power_of_2_u32(number);
    if nx.wrapping_sub(number) > number.wrapping_sub(px) {
        px
    } else {
        nx
    }
}

/// Shift of an exact power of 2, `-1` otherwise.
// @godot-symbol: Math::get_shift_from_power_of_2(uint64_t)
#[inline]
pub const fn get_shift_from_power_of_2(bits: u64) -> i32 {
    let mut i: u64 = 0;
    while i < 64 {
        if bits == 1u64 << i {
            return i as i32;
        }
        i += 1;
    }
    -1
}

// @godot-symbol: Math::get_shift_from_power_of_2(uint32_t)
#[inline]
pub const fn get_shift_from_power_of_2_u32(bits: u32) -> i32 {
    let mut i: u32 = 0;
    while i < 32 {
        if bits == 1u32 << i {
            return i as i32;
        }
        i += 1;
    }
    -1
}

/// `nearest_power_of_2_templated<T>`: next power of 2 for any integer type
/// (`0` for `0` and for negative values).
// @godot-symbol: Math::nearest_power_of_2_templated(T)
#[inline]
pub fn nearest_power_of_2_templated<T: BinaryInt>(number: T) -> T {
    number._nearest_power_of_2_templated()
}

/// Index + 1 of the highest set bit among bits 62..0 (bit 63 is not tested).
// @godot-symbol: Math::nearest_shift(uint64_t)
#[inline]
pub const fn nearest_shift(number: u64) -> u64 {
    let mut i: u64 = 63;
    loop {
        i -= 1;
        if number & (1u64 << i) != 0 {
            return i + 1;
        }
        if i == 0 {
            break;
        }
    }
    0
}

/// Index + 1 of the highest set bit among bits 30..0 (bit 31 is not tested).
// @godot-symbol: Math::nearest_shift(uint32_t)
#[inline]
pub const fn nearest_shift_u32(number: u32) -> u32 {
    let mut i: u32 = 31;
    loop {
        i -= 1;
        if number & (1u32 << i) != 0 {
            return i + 1;
        }
        if i == 0 {
            break;
        }
    }
    0
}

/// `p_x < 2 ? p_x : 1 + floor_log2(p_x >> 1)` — i.e. the bit length for
/// `p_x >= 1` (`floor_log2(1) == 1`), and `p_x` itself below 2.
// @godot-symbol: Math::floor_log2(T)
#[inline]
pub fn floor_log2<T: BinaryInt>(x: T) -> T {
    x._floor_log2()
}

/// Number of bits needed to represent the number (8 → 4; for 8 values pass 8 - 1).
// @godot-symbol: Math::get_num_bits(T)
#[inline]
pub fn get_num_bits<T: BinaryInt>(x: T) -> T {
    floor_log2(x)
}
