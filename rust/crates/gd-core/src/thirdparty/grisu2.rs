//! Port of `thirdparty/grisu2/grisu2.h`: the Grisu2 algorithm for binary to decimal
//! floating-point conversion (Florian Loitsch, MIT; simdjson's `to_chars` by Daniel Lemire;
//! with Godot's patch: one namespace, `float` and `double`, no trailing `.0`).
//!
//! ADR-0028: strict identity (ADR-0018 level 1). Its only user is core/string/ustring
//! (`String::num_scientific`), whose standalone oracle compiles the real `ustring.cpp`, hence
//! the real `grisu2.h`: this file is part of that unit and follows its status. The unsigned
//! arithmetic is modular, as in C++ (`wrapping_*` where the C++ relies on it).
// @godot-unit: core/string/ustring

/// The floating-point types of `to_chars` (`std::numeric_limits<FloatType>`).
pub trait Grisu2Float: Copy {
    /// `std::numeric_limits<FloatType>::digits` (the precision, hidden bit included).
    const DIGITS: i32;
    /// `std::numeric_limits<FloatType>::max_exponent`.
    const MAX_EXPONENT: i32;
    /// `reinterpret_bits<bits_type>(value)`, widened to 64 bits.
    fn bits(self) -> u64;
    /// `std::signbit(value)`.
    fn signbit(self) -> bool;
    /// `-value`.
    fn negated(self) -> Self;
    /// `value == 0`.
    fn is_zero(self) -> bool;
}
impl Grisu2Float for f64 {
    const DIGITS: i32 = 53;
    const MAX_EXPONENT: i32 = 1024;
    #[inline(always)]
    fn bits(self) -> u64 {
        self.to_bits()
    }
    #[inline(always)]
    fn signbit(self) -> bool {
        self.is_sign_negative()
    }
    #[inline(always)]
    fn negated(self) -> Self {
        -self
    }
    #[inline(always)]
    fn is_zero(self) -> bool {
        self == 0.0
    }
}
impl Grisu2Float for f32 {
    const DIGITS: i32 = 24;
    const MAX_EXPONENT: i32 = 128;
    #[inline(always)]
    fn bits(self) -> u64 {
        self.to_bits() as u64
    }
    #[inline(always)]
    fn signbit(self) -> bool {
        self.is_sign_negative()
    }
    #[inline(always)]
    fn negated(self) -> Self {
        -self
    }
    #[inline(always)]
    fn is_zero(self) -> bool {
        self == 0.0
    }
}

/// `struct diyfp`: `f * 2^e`.
#[derive(Clone, Copy, Debug)]
#[allow(non_camel_case_types)]
struct diyfp {
    f: u64,
    e: i32,
}

impl diyfp {
    /// `kPrecision = 64` (= q).
    const K_PRECISION: i32 = 64;

    #[inline(always)]
    const fn new(f: u64, e: i32) -> Self {
        diyfp { f, e }
    }

    /// Returns `x - y` (pre: `x.e == y.e` and `x.f >= y.f`).
    #[inline(always)]
    fn sub(x: diyfp, y: diyfp) -> diyfp {
        diyfp::new(x.f.wrapping_sub(y.f), x.e)
    }

    /// Returns `x * y`, rounded (only the upper q bits; ties up), by the 32-bit halves.
    #[inline]
    fn mul(x: diyfp, y: diyfp) -> diyfp {
        const _: () = assert!(diyfp::K_PRECISION == 64, "internal error");

        let u_lo = x.f & 0xFFFFFFFF;
        let u_hi = x.f >> 32;
        let v_lo = y.f & 0xFFFFFFFF;
        let v_hi = y.f >> 32;

        let p0 = u_lo.wrapping_mul(v_lo);
        let p1 = u_lo.wrapping_mul(v_hi);
        let p2 = u_hi.wrapping_mul(v_lo);
        let p3 = u_hi.wrapping_mul(v_hi);

        let p0_hi = p0 >> 32;
        let p1_lo = p1 & 0xFFFFFFFF;
        let p1_hi = p1 >> 32;
        let p2_lo = p2 & 0xFFFFFFFF;
        let p2_hi = p2 >> 32;

        let mut q = p0_hi.wrapping_add(p1_lo).wrapping_add(p2_lo);

        // Effectively we only need to add the highest bit in p_lo to p_hi (and Q_hi + 1
        // does not overflow).
        q = q.wrapping_add(1u64 << (64 - 32 - 1)); // round, ties up

        let h = p3
            .wrapping_add(p2_hi)
            .wrapping_add(p1_hi)
            .wrapping_add(q >> 32);

        diyfp::new(h, x.e + y.e + 64)
    }

    /// Normalizes `x` such that the significand is `>= 2^(q-1)` (pre: `x.f != 0`).
    #[inline]
    fn normalize(mut x: diyfp) -> diyfp {
        while (x.f >> 63) == 0 {
            x.f <<= 1;
            x.e -= 1;
        }

        x
    }

    /// Normalizes `x` such that the result has the exponent `target_exponent` (pre: the
    /// upper `e - x.e` bits of `x.f` are zero).
    #[inline(always)]
    fn normalize_to(x: diyfp, target_exponent: i32) -> diyfp {
        let delta = x.e - target_exponent;

        diyfp::new(x.f << delta, target_exponent)
    }
}

/// `struct boundaries`.
struct Boundaries {
    w: diyfp,
    minus: diyfp,
    plus: diyfp,
}

/// `compute_boundaries`: the normalized `diyfp` of a finite positive `value` and its
/// boundaries.
fn compute_boundaries<F: Grisu2Float>(value: F) -> Boundaries {
    let k_precision = F::DIGITS; // = p (includes the hidden bit)
    let k_bias = F::MAX_EXPONENT - 1 + (k_precision - 1);
    let k_min_exp = 1 - k_bias;
    let k_hidden_bit = 1u64 << (k_precision - 1); // = 2^(p-1)

    let bits = value.bits();
    let e_bits = bits >> (k_precision - 1);
    let f_bits = bits & (k_hidden_bit - 1);

    let is_denormal = e_bits == 0;
    let v = if is_denormal {
        diyfp::new(f_bits, k_min_exp)
    } else {
        diyfp::new(f_bits.wrapping_add(k_hidden_bit), e_bits as i32 - k_bias)
    };

    // Compute the boundaries m- and m+ of the floating-point value v = f * 2^e.
    let lower_boundary_is_closer = f_bits == 0 && e_bits > 1;
    let m_plus = diyfp::new(v.f.wrapping_mul(2).wrapping_add(1), v.e - 1);
    let m_minus = if lower_boundary_is_closer {
        diyfp::new(v.f.wrapping_mul(4).wrapping_sub(1), v.e - 2) // (B)
    } else {
        diyfp::new(v.f.wrapping_mul(2).wrapping_sub(1), v.e - 1) // (A)
    };

    // Determine the normalized w+ = m+.
    let w_plus = diyfp::normalize(m_plus);

    // Determine w- = m- such that e_(w-) = e_(w+).
    let w_minus = diyfp::normalize_to(m_minus, w_plus.e);

    Boundaries {
        w: diyfp::normalize(v),
        minus: w_minus,
        plus: w_plus,
    }
}

/// `kAlpha`, `kGamma`: the range of the binary exponent of the scaled values.
const K_ALPHA: i32 = -60;
const K_GAMMA: i32 = -32;

/// `struct cached_power`: `c = f * 2^e ~= 10^k`.
#[derive(Clone, Copy)]
struct CachedPower {
    f: u64,
    e: i32,
    k: i32,
}

const fn cp(f: u64, e: i32, k: i32) -> CachedPower {
    CachedPower { f, e, k }
}

/// `kCachedPowers`: normalized `10^k` for `k` from -300 to 324 by steps of 8.
#[rustfmt::skip]
const K_CACHED_POWERS: [CachedPower; 79] = [
    cp(0xAB70FE17C79AC6CA, -1060, -300), cp(0xFF77B1FCBEBCDC4F, -1034, -292),
    cp(0xBE5691EF416BD60C, -1007, -284), cp(0x8DD01FAD907FFC3C, -980, -276),
    cp(0xD3515C2831559A83, -954, -268),  cp(0x9D71AC8FADA6C9B5, -927, -260),
    cp(0xEA9C227723EE8BCB, -901, -252),  cp(0xAECC49914078536D, -874, -244),
    cp(0x823C12795DB6CE57, -847, -236),  cp(0xC21094364DFB5637, -821, -228),
    cp(0x9096EA6F3848984F, -794, -220),  cp(0xD77485CB25823AC7, -768, -212),
    cp(0xA086CFCD97BF97F4, -741, -204),  cp(0xEF340A98172AACE5, -715, -196),
    cp(0xB23867FB2A35B28E, -688, -188),  cp(0x84C8D4DFD2C63F3B, -661, -180),
    cp(0xC5DD44271AD3CDBA, -635, -172),  cp(0x936B9FCEBB25C996, -608, -164),
    cp(0xDBAC6C247D62A584, -582, -156),  cp(0xA3AB66580D5FDAF6, -555, -148),
    cp(0xF3E2F893DEC3F126, -529, -140),  cp(0xB5B5ADA8AAFF80B8, -502, -132),
    cp(0x87625F056C7C4A8B, -475, -124),  cp(0xC9BCFF6034C13053, -449, -116),
    cp(0x964E858C91BA2655, -422, -108),  cp(0xDFF9772470297EBD, -396, -100),
    cp(0xA6DFBD9FB8E5B88F, -369, -92),   cp(0xF8A95FCF88747D94, -343, -84),
    cp(0xB94470938FA89BCF, -316, -76),   cp(0x8A08F0F8BF0F156B, -289, -68),
    cp(0xCDB02555653131B6, -263, -60),   cp(0x993FE2C6D07B7FAC, -236, -52),
    cp(0xE45C10C42A2B3B06, -210, -44),   cp(0xAA242499697392D3, -183, -36),
    cp(0xFD87B5F28300CA0E, -157, -28),   cp(0xBCE5086492111AEB, -130, -20),
    cp(0x8CBCCC096F5088CC, -103, -12),   cp(0xD1B71758E219652C, -77, -4),
    cp(0x9C40000000000000, -50, 4),      cp(0xE8D4A51000000000, -24, 12),
    cp(0xAD78EBC5AC620000, 3, 20),       cp(0x813F3978F8940984, 30, 28),
    cp(0xC097CE7BC90715B3, 56, 36),      cp(0x8F7E32CE7BEA5C70, 83, 44),
    cp(0xD5D238A4ABE98068, 109, 52),     cp(0x9F4F2726179A2245, 136, 60),
    cp(0xED63A231D4C4FB27, 162, 68),     cp(0xB0DE65388CC8ADA8, 189, 76),
    cp(0x83C7088E1AAB65DB, 216, 84),     cp(0xC45D1DF942711D9A, 242, 92),
    cp(0x924D692CA61BE758, 269, 100),    cp(0xDA01EE641A708DEA, 295, 108),
    cp(0xA26DA3999AEF774A, 322, 116),    cp(0xF209787BB47D6B85, 348, 124),
    cp(0xB454E4A179DD1877, 375, 132),    cp(0x865B86925B9BC5C2, 402, 140),
    cp(0xC83553C5C8965D3D, 428, 148),    cp(0x952AB45CFA97A0B3, 455, 156),
    cp(0xDE469FBD99A05FE3, 481, 164),    cp(0xA59BC234DB398C25, 508, 172),
    cp(0xF6C69A72A3989F5C, 534, 180),    cp(0xB7DCBF5354E9BECE, 561, 188),
    cp(0x88FCF317F22241E2, 588, 196),    cp(0xCC20CE9BD35C78A5, 614, 204),
    cp(0x98165AF37B2153DF, 641, 212),    cp(0xE2A0B5DC971F303A, 667, 220),
    cp(0xA8D9D1535CE3B396, 694, 228),    cp(0xFB9B7CD9A4A7443C, 720, 236),
    cp(0xBB764C4CA7A44410, 747, 244),    cp(0x8BAB8EEFB6409C1A, 774, 252),
    cp(0xD01FEF10A657842C, 800, 260),    cp(0x9B10A4E5E9913129, 827, 268),
    cp(0xE7109BFBA19C0C9D, 853, 276),    cp(0xAC2820D9623BF429, 880, 284),
    cp(0x80444B5E7AA7CF85, 907, 292),    cp(0xBF21E44003ACDD2D, 933, 300),
    cp(0x8E679C2F5E44FF8F, 960, 308),    cp(0xD433179D9C8CB841, 986, 316),
    cp(0x9E19DB92B4E31BA9, 1013, 324),
];

/// `get_cached_power_for_binary_exponent`: for a normalized `w = f * 2^e`, the cached power
/// of ten `c` such that `alpha <= e_c + e + q <= gamma`.
fn get_cached_power_for_binary_exponent(e: i32) -> CachedPower {
    const K_CACHED_POWERS_MIN_DEC_EXP: i32 = -300;
    const K_CACHED_POWERS_DEC_STEP: i32 = 8;

    let f = K_ALPHA - e - 1;
    let k = (f * 78913) / (1 << 18) + (f > 0) as i32;

    let index = (-K_CACHED_POWERS_MIN_DEC_EXP + k + (K_CACHED_POWERS_DEC_STEP - 1))
        / K_CACHED_POWERS_DEC_STEP;

    K_CACHED_POWERS[index as usize]
}

/// `find_largest_pow10`: for `n != 0`, `(k, 10^(k-1))` such that `10^(k-1) <= n < 10^k`; for
/// `n == 0`, `(1, 1)`.
fn find_largest_pow10(n: u32) -> (i32, u32) {
    if n >= 1000000000 {
        (10, 1000000000)
    } else if n >= 100000000 {
        (9, 100000000)
    } else if n >= 10000000 {
        (8, 10000000)
    } else if n >= 1000000 {
        (7, 1000000)
    } else if n >= 100000 {
        (6, 100000)
    } else if n >= 10000 {
        (5, 10000)
    } else if n >= 1000 {
        (4, 1000)
    } else if n >= 100 {
        (3, 100)
    } else if n >= 10 {
        (2, 10)
    } else {
        (1, 1)
    }
}

/// `grisu2_round`: moves the last digit down while it brings the value closer to `w`.
fn grisu2_round(buf: &mut [u8], len: usize, dist: u64, delta: u64, mut rest: u64, ten_k: u64) {
    while rest < dist
        && delta.wrapping_sub(rest) >= ten_k
        && (rest.wrapping_add(ten_k) < dist
            || dist.wrapping_sub(rest) > rest.wrapping_add(ten_k).wrapping_sub(dist))
    {
        buf[len - 1] = buf[len - 1].wrapping_sub(1);
        rest = rest.wrapping_add(ten_k);
    }
}

/// `grisu2_digit_gen`: generates `V = buffer * 10^decimal_exponent` such that
/// `M- <= V <= M+` (normalized, sharing an exponent in `[-60, -32]`).
fn grisu2_digit_gen(
    buffer: &mut [u8],
    length: &mut usize,
    decimal_exponent: &mut i32,
    m_minus: diyfp,
    w: diyfp,
    m_plus: diyfp,
) {
    const _: () = assert!(K_ALPHA >= -60, "internal error");
    const _: () = assert!(K_GAMMA <= -32, "internal error");

    let mut delta = diyfp::sub(m_plus, m_minus).f; // (significand of (M+ - M-), implicit exponent is e)
    let mut dist = diyfp::sub(m_plus, w).f; // (significand of (M+ - w ), implicit exponent is e)

    // Split M+ = f * 2^e into two parts p1 and p2 (note: e < 0):
    let one = diyfp::new(1u64 << -m_plus.e, m_plus.e);

    let mut p1 = (m_plus.f >> -one.e) as u32; // p1 = f div 2^-e (Since -e >= 32, p1 fits into a 32-bit int.)
    let mut p2 = m_plus.f & (one.f - 1); // p2 = f mod 2^-e

    // 1. Generate the digits of the integral part p1 = d[n-1]...d[1]d[0]
    let (k, mut pow10) = find_largest_pow10(p1);

    let mut n = k;
    while n > 0 {
        let d = p1 / pow10; // d = p1 div 10^(n-1)
        let r = p1 % pow10; // r = p1 mod 10^(n-1)
        buffer[*length] = b'0'.wrapping_add(d as u8); // buffer := buffer * 10 + d
        *length += 1;
        p1 = r;
        n -= 1;

        let rest = ((p1 as u64) << -one.e).wrapping_add(p2);
        if rest <= delta {
            // V = buffer * 10^n, with M- <= V <= M+.
            *decimal_exponent += n;

            let ten_n = (pow10 as u64) << -one.e;
            grisu2_round(buffer, *length, dist, delta, rest, ten_n);

            return;
        }

        pow10 /= 10;
    }

    // 2. The digits of the fractional part p2 = 0.d[-1]d[-2]...d[-m]
    let mut m = 0;
    loop {
        p2 = p2.wrapping_mul(10);
        let d = p2 >> -one.e; // d = (10 * p2) div 2^-e
        let r = p2 & (one.f - 1); // r = (10 * p2) mod 2^-e
        buffer[*length] = b'0'.wrapping_add(d as u8); // buffer := buffer * 10 + d
        *length += 1;
        p2 = r;
        m += 1;

        delta = delta.wrapping_mul(10);
        dist = dist.wrapping_mul(10);
        if p2 <= delta {
            break;
        }
    }

    // V = buffer * 10^-m, with M- <= V <= M+.
    *decimal_exponent -= m;

    let ten_m = one.f;
    grisu2_round(buffer, *length, dist, delta, p2, ten_m);
}

/// `grisu2_core`: `v = buf * 10^decimal_exponent`, `len` digits in `buf`.
fn grisu2_core(
    buf: &mut [u8],
    len: &mut usize,
    decimal_exponent: &mut i32,
    m_minus: diyfp,
    v: diyfp,
    m_plus: diyfp,
) {
    let cached = get_cached_power_for_binary_exponent(m_plus.e);

    let c_minus_k = diyfp::new(cached.f, cached.e); // = c ~= 10^-k

    // The exponent of the products is = v.e + c_minus_k.e + q and is in the range
    // [alpha,gamma].
    let w = diyfp::mul(v, c_minus_k);
    let w_minus = diyfp::mul(m_minus, c_minus_k);
    let w_plus = diyfp::mul(m_plus, c_minus_k);

    let m_minus_k = diyfp::new(w_minus.f.wrapping_add(1), w_minus.e);
    let m_plus_k = diyfp::new(w_plus.f.wrapping_sub(1), w_plus.e);

    *decimal_exponent = -cached.k; // = -(-k) = k

    grisu2_digit_gen(buf, len, decimal_exponent, m_minus_k, w, m_plus_k);
}

/// `grisu2_wrap`: the digits of a finite positive `value`.
fn grisu2_wrap<F: Grisu2Float>(
    buf: &mut [u8],
    len: &mut usize,
    decimal_exponent: &mut i32,
    value: F,
) {
    debug_assert!(
        diyfp::K_PRECISION >= F::DIGITS + 3,
        "internal error: not enough precision"
    );

    let w = compute_boundaries(value);

    grisu2_core(buf, len, decimal_exponent, w.minus, w.w, w.plus);
}

/// `append_exponent`: the sign and the 2 or 3 digits of `e` (pre: `-1000 < e < 1000`);
/// returns the position after it.
fn append_exponent(buf: &mut [u8], mut pos: usize, e: i32) -> usize {
    let is_negative = e < 0;
    let e = if is_negative { -e } else { e };

    buf[pos] = if is_negative { b'-' } else { b'+' };
    pos += 1;

    let mut k = e as u32;
    if k < 100 {
        buf[pos] = b'0' + (k / 10) as u8;
        k %= 10;
        buf[pos + 1] = b'0' + k as u8;
        pos += 2;
    } else {
        buf[pos] = b'0' + (k / 100) as u8;
        k %= 100;
        buf[pos + 1] = b'0' + (k / 10) as u8;
        k %= 10;
        buf[pos + 2] = b'0' + k as u8;
        pos += 3;
    }

    pos
}

/// `format_buffer`: prettifies `v = buf * 10^decimal_exponent` (fixed-point notation in
/// `[10^min_exp, 10^max_exp)`, else exponential notation); returns the end of the text.
fn format_buffer(
    buf: &mut [u8],
    len: usize,
    decimal_exponent: i32,
    min_exp: i32,
    max_exp: i32,
) -> usize {
    let k = len as i32;
    let n = len as i32 + decimal_exponent;

    // v = buf * 10^(n-k)
    // k is the length of the buffer (number of decimal digits)
    // n is the position of the decimal point relative to the start of the buffer.

    if k <= n && n <= max_exp {
        // digits[000]
        buf[k as usize..n as usize].fill(b'0');
        return n as usize;
    }

    if 0 < n && n <= max_exp {
        // dig.its
        buf.copy_within(n as usize..k as usize, n as usize + 1);
        buf[n as usize] = b'.';
        return k as usize + 1;
    }

    if min_exp < n && n <= 0 {
        // 0.[000]digits
        buf.copy_within(0..k as usize, 2 + (-n) as usize);
        buf[0] = b'0';
        buf[1] = b'.';
        buf[2..2 + (-n) as usize].fill(b'0');
        return 2 + (-n) as usize + k as usize;
    }

    let mut pos;
    if k == 1 {
        // dE+123
        pos = 1;
    } else {
        // d.igitsE+123
        buf.copy_within(1..k as usize, 2);
        buf[1] = b'.';
        pos = 1 + k as usize;
    }

    buf[pos] = b'e';
    pos += 1;
    append_exponent(buf, pos, n - 1)
}

/// `to_chars(char *first, FloatType value)`: the decimal text of a finite `value` (similar to
/// printf's `%g`), not NUL-terminated; returns its length. NaN and infinities are not
/// supported (the caller writes them).
pub fn to_chars<F: Grisu2Float>(first: &mut [u8], value: F) -> usize {
    let mut value = value;
    let mut pos = 0;
    let negative = value.signbit();
    if negative {
        value = value.negated();
        first[pos] = b'-';
        pos += 1;
    }

    if value.is_zero() {
        // +-0
        first[pos] = b'0';
        return pos + 1;
    }

    // Compute v = buffer * 10^decimal_exponent. The decimal digits are stored in the buffer,
    // which needs to be interpreted as an unsigned decimal integer. len is the length of the
    // buffer, i.e. the number of decimal digits.
    let mut len = 0;
    let mut decimal_exponent = 0;
    let digits = &mut first[pos..];
    grisu2_wrap(digits, &mut len, &mut decimal_exponent, value);
    // Format the buffer like printf("%.*g", prec, value)
    const K_MIN_EXP: i32 = -4;
    const K_MAX_EXP: i32 = f64::DIGITS as i32; // std::numeric_limits<double>::digits10

    pos + format_buffer(digits, len, decimal_exponent, K_MIN_EXP, K_MAX_EXP)
}
