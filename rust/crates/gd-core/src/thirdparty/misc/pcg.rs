//! Port of `thirdparty/misc/pcg.h` / `pcg.cpp`:
//! "*Really* minimal PCG32 code / (c) 2014 M.E. O'Neill / pcg-random.org.
//! Licensed under Apache License 2.0 (NO WARRANTY, etc. see website)".
//!
//! ADR-0022: strict identity (ADR-0018 level 1). Its only user is core/math/random_pcg,
//! whose standalone oracle compiles pcg.cpp unchanged and records these functions
//! (`pcg32_*.json`): this file is part of that unit and follows its status.
// @godot-unit: core/math/random_pcg

/// `#define PCG_DEFAULT_INC_64 1442695040888963407ULL`.
pub const PCG_DEFAULT_INC_64: u64 = 1442695040888963407;

/// `typedef struct { uint64_t state;  uint64_t inc; } pcg32_random_t;`
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct pcg32_random_t {
    pub state: u64,
    pub inc: u64,
}

/// Advances the state; returns the XSH RR output of the old state.
#[inline]
pub const fn pcg32_random_r(rng: &mut pcg32_random_t) -> u32 {
    let oldstate = rng.state;
    // Advance internal state
    rng.state = oldstate
        .wrapping_mul(6364136223846793005)
        .wrapping_add(rng.inc | 1);
    // Calculate output function (XSH RR), uses old state for max ILP
    let xorshifted = (((oldstate >> 18) ^ oldstate) >> 27) as u32;
    let rot = (oldstate >> 59) as u32;
    (xorshifted >> rot) | (xorshifted << (rot.wrapping_neg() & 31))
}

/// Source from http://www.pcg-random.org/downloads/pcg-c-basic-0.9.zip
#[inline]
pub const fn pcg32_srandom_r(rng: &mut pcg32_random_t, initstate: u64, initseq: u64) {
    rng.state = 0;
    rng.inc = (initseq << 1) | 1;
    pcg32_random_r(rng);
    rng.state = rng.state.wrapping_add(initstate);
    pcg32_random_r(rng);
}

/// Source from https://github.com/imneme/pcg-c-basic/blob/master/pcg_basic.c
/// pcg32_boundedrand_r(rng, bound):
///     Generate a uniformly distributed number, r, where 0 <= r < bound
///
/// A bound of 0 divides by zero (`-bound % bound`: UB in C, never done by the engine):
/// panics here (ADR-0022).
#[inline]
pub fn pcg32_boundedrand_r(rng: &mut pcg32_random_t, bound: u32) -> u32 {
    // To avoid bias, we need to make the range of the RNG a multiple of
    // bound, which we do by dropping output less than a threshold.
    // A naive scheme to calculate the threshold would be to do
    //
    //     uint32_t threshold = 0x100000000ull % bound;
    //
    // but 64-bit div/mod is slower than 32-bit div/mod (especially on
    // 32-bit platforms).  In essence, we do
    //
    //     uint32_t threshold = (0x100000000ull-bound) % bound;
    //
    // because this version will calculate the same modulus, but the LHS
    // value is less than 2^32.
    let threshold = bound.wrapping_neg() % bound;

    // Uniformity guarantees that this loop will terminate.  In practice, it
    // should usually terminate quickly; on average (assuming all bounds are
    // equally likely), 82.25% of the time, we can expect it to require just
    // one iteration.  In the worst case, someone passes a bound of 2^31 + 1
    // (i.e., 2147483649), which invalidates almost 50% of the range.  In
    // practice, bounds are typically small and only a tiny amount of the range
    // is eliminated.
    loop {
        let r = pcg32_random_r(rng);
        if r >= threshold {
            return r % bound;
        }
    }
}
