//! Output streams of the standalone oracles that use `port/oracle/standalone/port_oracle_stream.h`,
//! regenerated bit for bit on the Rust side.
//!
//! Inputs are not stored in the goldens: they come from a splitmix64 generator and fixed
//! edge pools (this module). A case writes one token per output value (hex bits for
//! floats, decimal for integers, `0`/`1` for booleans, `Z` for an input skipped because
//! the C++ divides by zero, `nan*` for a NaN produced by arithmetic, ADR-0017) and ends
//! with `errors=<count of engine errors printed during the case>`. The golden stores
//! `[token count, FNV-1a 64 of the whole stream (hex), the first tokens]`: a mismatch in
//! the first tokens is reported with the inputs of its row, the hash proves the rest. To
//! locate a mismatch past the head: `PORT_ORACLE_FULL=<dir> python3 port/oracle/run.py
//! --cpp-standalone <unit>`, then run the Rust test with the same variable.

use crate::{as_int, as_list, as_string, golden};

/// splitmix64 (`Rng` of the C++ header).
pub struct Rng(pub u64);

impl Rng {
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
}

pub const P10: [f64; 25] = [
    1e-12, 1e-11, 1e-10, 1e-9, 1e-8, 1e-7, 1e-6, 1e-5, 1e-4, 1e-3, 1e-2, 1e-1, 1e0, 1e1, 1e2, 1e3,
    1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12,
];

/// Full pool of doubles (`pool_d`).
#[allow(clippy::excessive_precision, clippy::approx_constant)]
pub fn pool_d() -> Vec<f64> {
    vec![
        0.0,
        -0.0,
        0.5,
        -0.5,
        1.0,
        -1.0,
        1.5,
        -2.5,
        3.0,
        3.1415926535897932384626433833,
        -3.1415926535897932384626433833,
        6.2831853071795864769252867666,
        1e-7,
        -1e-7,
        1e-310,
        -1e-310,
        1e300,
        -1e300,
        123456.789,
        -98765.4321,
        f64::from_bits(0x7ff0000000000000),
        f64::from_bits(0xfff0000000000000),
        f64::from_bits(0x7ff8000000000000),
        f64::from_bits(0xfff8000000000000),
        2.0,
        0.9999,
        -0.0001,
        1e-5,
        4.0,
        2147483648.0,
        -2147483649.0,
        3e9,
        1e20,
        1.7976931348623157e308,
        2.2250738585072014e-308,
        5e-324,
        0.1,
        0.25,
        0.125,
        1e-13,
        1e-9,
        1.0000001,
        0.99999,
    ]
}

/// Full pool of floats (`pool_f`): `pool_d` rounded, then float edge values.
#[allow(clippy::excessive_precision)]
pub fn pool_f() -> Vec<f32> {
    let mut r: Vec<f32> = pool_d().into_iter().map(|d| d as f32).collect();
    r.extend([
        3.4028234663852886e38f32,
        1.1754943508222875e-38f32,
        f32::from_bits(1),
        16777217.0f32,
        2147483520.0f32,
        -2147483904.0f32,
    ]);
    r
}

/// Edge pool, crossed exhaustively for tuples of 3 and 4 reals (`edge_d`).
pub fn edge_d() -> Vec<f64> {
    vec![
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.5,
        -2.5,
        1e30,
        1e-40,
        f64::from_bits(0x7ff0000000000000),
        f64::from_bits(0xfff0000000000000),
        f64::from_bits(0x7ff8000000000000),
    ]
}

pub const I32: [i32; 18] = [
    0,
    1,
    -1,
    2,
    -2,
    3,
    -3,
    7,
    -7,
    64,
    1023,
    1024,
    i32::MAX,
    i32::MIN,
    i32::MAX - 1,
    i32::MIN + 1,
    100000,
    -100000,
];
pub const I32_EDGE: [i32; 8] = [0, 1, -1, 2, -7, i32::MAX, i32::MIN, i32::MIN + 1];
pub const I64: [i64; 20] = [
    0,
    1,
    -1,
    2,
    -2,
    3,
    -3,
    7,
    -7,
    64,
    1023,
    1024,
    i64::MAX,
    i64::MIN,
    i64::MAX - 1,
    i64::MIN + 1,
    i32::MAX as i64,
    i32::MIN as i64,
    4294967296,
    -4294967296,
];

/// `float` / `double`: the real types of the streams.
pub trait StreamReal: Copy + 'static {
    /// The full pool of this type (`pool_d` / `pool_f`).
    fn pool() -> Vec<Self>;
    /// `(T)v`.
    fn from_f64(v: f64) -> Self;
    fn is_nan(self) -> bool;
    /// Hex bits (16 or 8 digits).
    fn hex(self) -> String;
}

impl StreamReal for f64 {
    fn pool() -> Vec<Self> {
        pool_d()
    }
    fn from_f64(v: f64) -> Self {
        v
    }
    fn is_nan(self) -> bool {
        f64::is_nan(self)
    }
    fn hex(self) -> String {
        format!("{:016x}", self.to_bits())
    }
}

impl StreamReal for f32 {
    fn pool() -> Vec<Self> {
        pool_f()
    }
    fn from_f64(v: f64) -> Self {
        v as f32
    }
    fn is_nan(self) -> bool {
        f32::is_nan(self)
    }
    fn hex(self) -> String {
        format!("{:08x}", self.to_bits())
    }
}

/// `rnd_real<T>`: half pool values, half random magnitudes in [0, 1) x 10^[-12, 12], signed.
pub fn rnd_real<T: StreamReal>(r: &mut Rng, pool: &[T]) -> T {
    let u = r.next();
    if u & 1 != 0 {
        return pool[((u >> 1) % pool.len() as u64) as usize];
    }
    let m = (r.next() >> 11) as f64 * f64::from_bits(0x3CA0000000000000); // 0x1p-53
    let mut v = m * P10[((u >> 2) % 25) as usize];
    if (u >> 1) & 1 != 0 {
        v = -v;
    }
    T::from_f64(v)
}

/// `rnd_int<int32_t>`: half pool values, half random bits.
pub fn rnd_i32(r: &mut Rng, pool: &[i32]) -> i32 {
    let u = r.next();
    if u & 1 != 0 {
        return pool[((u >> 1) % pool.len() as u64) as usize];
    }
    r.next() as i32
}

/// Every tuple of `cross^N` (first index slowest), then `random` tuples drawn from `full`
/// with `rnd` and `Rng(seed)`.
pub fn tuples<T: Copy, const N: usize>(
    full: &[T],
    cross: &[T],
    random: usize,
    seed: u64,
    rnd: impl Fn(&mut Rng, &[T]) -> T,
) -> Vec<[T; N]> {
    let mut v = Vec::new();
    if !cross.is_empty() {
        let total = cross.len().pow(N as u32);
        for i in 0..total {
            let mut t = [cross[0]; N];
            let mut rest = i;
            for k in (0..N).rev() {
                t[k] = cross[rest % cross.len()];
                rest /= cross.len();
            }
            v.push(t);
        }
    }
    let mut r = Rng(seed);
    for _ in 0..random {
        let mut t = [full[0]; N];
        for x in t.iter_mut() {
            *x = rnd(&mut r, full);
        }
        v.push(t);
    }
    v
}

/// The edge pool in `T`.
pub fn edge<T: StreamReal>() -> Vec<T> {
    edge_d().into_iter().map(T::from_f64).collect()
}

/// Real tuples (`real_tuples<T, N>`): N == 1: pool + 200 random; N == 2: pool^2 + 1000
/// random; N == 3 or 4: edge^N + 4000 random; N >= 5: 4000 random. Seed: N.
pub fn real_tuples<T: StreamReal, const N: usize>() -> Vec<[T; N]> {
    let full = T::pool();
    match N {
        1 => tuples::<T, N>(&full, &full, 200, N as u64, rnd_real::<T>),
        2 => tuples::<T, N>(&full, &full, 1000, N as u64, rnd_real::<T>),
        3 | 4 => tuples::<T, N>(&full, &edge::<T>(), 4000, N as u64, rnd_real::<T>),
        _ => tuples::<T, N>(&full, &[], 4000, N as u64, rnd_real::<T>),
    }
}

/// int32 tuples (`i32_tuples<N>`): N <= 3: I32^N + 2000 random; N == 4: I32_EDGE^4 + 4000
/// random; N >= 5: 8000 random. Seed: 100 + N.
pub fn i32_tuples<const N: usize>() -> Vec<[i32; N]> {
    let seed = 100 + N as u64;
    match N {
        0..=3 => tuples::<i32, N>(&I32, &I32, 2000, seed, rnd_i32),
        4 => {
            let mut v = tuples::<i32, N>(&I32, &I32_EDGE, 0, 0, rnd_i32);
            v.extend(tuples::<i32, N>(&I32, &[], 4000, seed, rnd_i32));
            v
        }
        _ => tuples::<i32, N>(&I32, &[], 8000, seed, rnd_i32),
    }
}

/// A value written as one token.
pub trait Token {
    fn token(&self, nan_class: bool) -> String;
}

impl Token for f64 {
    fn token(&self, nan_class: bool) -> String {
        if nan_class && self.is_nan() {
            "nan*".into()
        } else {
            self.hex()
        }
    }
}

impl Token for f32 {
    fn token(&self, nan_class: bool) -> String {
        if nan_class && self.is_nan() {
            "nan*".into()
        } else {
            self.hex()
        }
    }
}

impl Token for bool {
    fn token(&self, _: bool) -> String {
        if *self { "1" } else { "0" }.into()
    }
}

macro_rules! int_token {
    ($($t:ty),*) => { $(
        impl Token for $t {
            fn token(&self, _: bool) -> String {
                self.to_string()
            }
        }
    )* };
}
int_token!(i8, i16, i32, i64, u8, u16, u32, u64, usize);

/// One output stream: tokens and, per token, a description of its row's inputs.
pub struct Out {
    pub unit: &'static str,
    /// Arithmetic results: a NaN is compared by class only, token `nan*` (ADR-0017).
    pub nan_class: bool,
    toks: Vec<String>,
    rows: Vec<String>,
    row: String,
}

impl Out {
    pub fn new(unit: &'static str) -> Self {
        Out {
            unit,
            nan_class: true,
            toks: Vec::new(),
            rows: Vec::new(),
            row: String::new(),
        }
    }

    /// Describes the inputs of the next tokens (diagnostics only).
    pub fn row(&mut self, inputs: &dyn std::fmt::Debug) {
        self.row = format!("{inputs:?}");
    }

    pub fn tok(&mut self, t: impl Into<String>) {
        self.toks.push(t.into());
        self.rows.push(self.row.clone());
    }

    pub fn put<T: Token>(&mut self, v: T) {
        let t = v.token(self.nan_class);
        self.tok(t);
    }

    /// Ends the stream with `errors=<errors>` and compares it with the golden `case`.
    pub fn check(mut self, case: &str, errors: usize) {
        self.row = "(error count)".into();
        self.tok(format!("errors={errors}"));
        let g = golden(self.unit, case);
        let v = as_list(&g["value"]);
        let head = as_string(&v[2]);
        let at = |i: usize| {
            self.rows
                .get(i)
                .map(String::as_str)
                .unwrap_or("?")
                .to_owned()
        };
        for (i, exp) in head.split(' ').enumerate() {
            assert_eq!(
                self.toks.get(i).map(String::as_str),
                Some(exp),
                "{case}: token {i}, inputs {}",
                at(i)
            );
        }
        if let Some(dir) = std::env::var_os("PORT_ORACLE_FULL") {
            // Diagnostics: full C++ stream dumped by the oracle (not committed).
            let p = std::path::Path::new(&dir).join(format!("{case}.txt"));
            if let Ok(full) = std::fs::read_to_string(&p) {
                for (i, exp) in full.split(' ').enumerate() {
                    assert_eq!(
                        self.toks.get(i).map(String::as_str),
                        Some(exp),
                        "{case}: token {i}, inputs {}",
                        at(i)
                    );
                }
            }
        }
        let all = self.toks.join(" ");
        let mut h: u64 = 0xcbf29ce484222325;
        for b in all.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
        assert_eq!(self.toks.len() as i64, as_int(&v[0]), "{case}: token count");
        assert_eq!(
            format!("{h:016x}"),
            as_string(&v[1]),
            "{case}: FNV-1a of the full output"
        );
    }
}
