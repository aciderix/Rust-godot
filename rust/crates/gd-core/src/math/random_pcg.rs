//! Port of `core/math/random_pcg.h` / `random_pcg.cpp`: `RandomPCG`, the engine's random
//! number generator, on PCG32 (`thirdparty/misc/pcg`, ADR-0022).
//!
//! C++ overloads (ADR-0005): `rand(uint32_t)` is [`RandomPCG::rand_u32`]; the `float`
//! versions of `randfn` / `random` are `randfn_f` / `random_f`, the `int` one `random_i`.
//! `CLZ32` exists for every supported compiler (GCC/clang `__builtin_clz`, MSVC
//! `_BitScanReverse`), so the bit-truncation fallback of `randd` / `randf` is never
//! compiled in C++ and is not here either. `std::ldexp` is the C library's `ldexp` /
//! `ldexpf`, as in C++ (ADR-0006).
// @godot-unit: core/math/random_pcg

use crate::math::Math;
use crate::math::math_defs::CMP_EPSILON;
use crate::thirdparty::misc::pcg::{
    PCG_DEFAULT_INC_64, pcg32_boundedrand_r, pcg32_random_r, pcg32_random_t, pcg32_srandom_r,
};
use crate::typedefs::{MAX, MIN, unlikely};

/// `std::ldexp` (`<cmath>`).
mod cmath {
    unsafe extern "C" {
        pub safe fn ldexp(x: f64, exp: i32) -> f64;
        pub safe fn ldexpf(x: f32, exp: i32) -> f32;
    }
}

/// `#define CLZ32(m_x) __builtin_clz(m_x)` (`__bsr_clz32`, through `_BitScanReverse`, on
/// MSVC: the same count). 0 is undefined in C++ and never passed.
// @godot-symbol: #define CLZ32
#[inline(always)]
pub const fn CLZ32(x: u32) -> i32 {
    x.leading_zeros() as i32
}

// @godot-na: Vector -- forward declaration of the class template of core/templates/vector; Rust needs none (ADR-0013)

/// `class RandomPCG`.
// @godot-symbol: RandomPCG
#[derive(Clone, Debug)]
pub struct RandomPCG {
    // @godot-symbol: RandomPCG::pcg
    pcg: pcg32_random_t,
    // @godot-symbol: RandomPCG::current_seed
    current_seed: u64, // The seed the current generator state started from.
    // @godot-symbol: RandomPCG::current_inc
    current_inc: u64,
}

impl Default for RandomPCG {
    /// `RandomPCG()`: `DEFAULT_SEED`, `DEFAULT_INC`.
    fn default() -> Self {
        Self::new(Self::DEFAULT_SEED, Self::DEFAULT_INC)
    }
}

impl RandomPCG {
    // @godot-symbol: RandomPCG::DEFAULT_SEED
    pub const DEFAULT_SEED: u64 = 12047754176567800795;
    // @godot-symbol: RandomPCG::DEFAULT_INC
    pub const DEFAULT_INC: u64 = PCG_DEFAULT_INC_64;

    /// `RandomPCG(uint64_t p_seed = DEFAULT_SEED, uint64_t p_inc = DEFAULT_INC)`: a zeroed
    /// generator on the stream `inc`, then `seed(p_seed)`.
    // @godot-symbol: RandomPCG::RandomPCG(uint64_t, uint64_t)
    pub const fn new(seed: u64, inc: u64) -> RandomPCG {
        let mut r = RandomPCG {
            pcg: pcg32_random_t { state: 0, inc: 0 },
            current_seed: 0,
            current_inc: inc,
        };
        r.seed(seed);
        r
    }

    /// Restarts the generator from `seed`, on the stream of the constructor.
    // @godot-symbol: RandomPCG::seed(uint64_t)
    #[inline]
    pub const fn seed(&mut self, seed: u64) {
        self.current_seed = seed;
        pcg32_srandom_r(&mut self.pcg, self.current_seed, self.current_inc);
    }

    // @godot-symbol: RandomPCG::get_seed()
    #[inline]
    pub fn get_seed(&self) -> u64 {
        self.current_seed
    }

    // @godot-symbol: RandomPCG::set_state(uint64_t)
    #[inline]
    pub fn set_state(&mut self, state: u64) {
        self.pcg.state = state;
    }

    // @godot-symbol: RandomPCG::get_state() const
    #[inline]
    pub fn get_state(&self) -> u64 {
        self.pcg.state
    }

    // `seed((OS::get_unix_time() + OS::get_ticks_usec()) * pcg.state + PCG_DEFAULT_INC_64)`.
    // @godot-wait: RandomPCG::randomize() -- core/os/os

    // @godot-symbol: RandomPCG::rand()
    #[inline]
    pub fn rand(&mut self) -> u32 {
        pcg32_random_r(&mut self.pcg)
    }

    /// `rand(uint32_t p_bounds)`: uniform in `[0, bounds)` (`bounds` 0 panics, ADR-0022).
    // @godot-symbol: RandomPCG::rand(uint32_t)
    #[inline]
    pub fn rand_u32(&mut self, bounds: u32) -> u32 {
        pcg32_boundedrand_r(&mut self.pcg, bounds)
    }

    // Takes a `Vector<float>` and reports errors with `vformat`.
    // @godot-wait: RandomPCG::rand_weighted(const Vector<float> &) -- core/templates/vector, core/variant/variant, core/string/ustring

    // Obtaining floating point numbers in [0, 1] range with "good enough" uniformity.
    // These functions sample the output of rand() as the fraction part of an infinite binary
    // number, with some tricks applied to reduce ops and branching:
    // 1. Instead of shifting to the first 1 and connecting random bits, we simply set the MSB
    //    and LSB to 1. Provided that the RNG is actually uniform bit by bit, this should have
    //    the exact same effect.
    // 2. In order to compensate for exponent info loss, we count zeros from another random
    //    number, and just add that to the initial offset. This has the same probability as
    //    counting and shifting an actual bit stream: 2^-n for n zeroes.
    // For all numbers above 2^-96 (2^-64 for floats), the functions should be uniform.
    // However, all numbers below that threshold are floored to 0.
    // The thresholds are chosen to minimize rand() calls while keeping the numbers within a
    // totally subjective quality standard.

    // @godot-symbol: RandomPCG::randd()
    #[inline]
    pub fn randd(&mut self) -> f64 {
        let proto_exp_offset = self.rand();
        if unlikely(proto_exp_offset == 0) {
            return 0.0;
        }
        // `(((uint64_t)rand()) << 32) | rand() | 0x8000000000000001U`: the left `rand()` is
        // drawn first in the reference build (measured: `randd.json`).
        let high = (self.rand() as u64) << 32;
        let significand = high | self.rand() as u64 | 0x8000000000000001;
        cmath::ldexp(significand as f64, -64 - CLZ32(proto_exp_offset))
    }

    // @godot-symbol: RandomPCG::randf()
    #[inline]
    pub fn randf(&mut self) -> f32 {
        let proto_exp_offset = self.rand();
        if unlikely(proto_exp_offset == 0) {
            return 0.0;
        }
        cmath::ldexpf(
            (self.rand() | 0x80000001) as f32,
            -32 - CLZ32(proto_exp_offset),
        )
    }

    /// Normal distribution (Box-Muller transform).
    // @godot-symbol: RandomPCG::randfn(double, double)
    #[inline]
    pub fn randfn(&mut self, mean: f64, deviation: f64) -> f64 {
        let mut temp = self.randd();
        if temp < CMP_EPSILON {
            temp += CMP_EPSILON; // To prevent generating of INF value in log function, resulting to return NaN value from this function.
        }
        mean + deviation
            * (Math::cos(Math::TAU * self.randd()) * Math::sqrt(-2.0 * Math::log(temp))) // Box-Muller transform.
    }

    /// `float` overload: `(float)Math::TAU * randf()` and `Math::cos` are `float`, but
    /// `-2.0 * Math::log(temp)` is a `double` (the literal), and so is the rest of the
    /// expression, converted to `float` on return.
    // @godot-symbol: RandomPCG::randfn(float, float)
    #[inline]
    pub fn randfn_f(&mut self, mean: f32, deviation: f32) -> f32 {
        let mut temp = self.randf();
        if (temp as f64) < CMP_EPSILON {
            temp = (temp as f64 + CMP_EPSILON) as f32; // To prevent generating of INF value in log function, resulting to return NaN value from this function.
        }
        let cos = Math::cos(Math::TAU as f32 * self.randf());
        let sqrt = Math::sqrt(-2.0 * Math::log(temp) as f64);
        (mean as f64 + deviation as f64 * (cos as f64 * sqrt)) as f32 // Box-Muller transform.
    }

    // @godot-symbol: RandomPCG::random(double, double)
    pub fn random(&mut self, from: f64, to: f64) -> f64 {
        self.randd() * (to - from) + from
    }

    // @godot-symbol: RandomPCG::random(float, float)
    pub fn random_f(&mut self, from: f32, to: f32) -> f32 {
        self.randf() * (to - from) + from
    }

    /// Uniform integer in the inclusive range between `from` and `to` (either order).
    // @godot-symbol: RandomPCG::random(int, int)
    pub fn random_i(&mut self, from: i32, to: i32) -> i32 {
        if from == to {
            return from;
        }

        let min = MIN(from, to) as i64;
        let max = MAX(from, to) as i64;
        let diff = (max - min) as u32;

        if diff == u32::MAX {
            // Can't add 1 to max uint32_t value for inclusive range, so call rand without
            // passing bounds.
            return (self.rand() as i64 + min) as i32;
        }

        (self.rand_u32(diff + 1) as i64 + min) as i32
    }
}
