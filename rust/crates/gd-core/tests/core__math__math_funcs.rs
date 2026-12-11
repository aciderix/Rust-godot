//! Parity tests for unit core/math/math_funcs (the random number functions are checked by
//! `random_numbers_match_cpp`, with the goldens of the oracle variant `.rng.cpp`).
//!
//! Goldens: port/golden/core__math__math_funcs/*_{f64,f32,i8,…}.json and friends, from the
//! standalone C++ oracle port/oracle/standalone/core__math__math_funcs.cpp. Inputs are
//! regenerated here bit for bit (splitmix64 + the same edge pools); each golden holds
//! [token count, FNV-1a 64 of the whole output stream, first tokens]. A mismatch in the
//! first tokens is reported with its inputs; the hash proves the rest. To locate a
//! mismatch past the head: `PORT_ORACLE_FULL=/tmp/x python3 port/oracle/run.py
//! --cpp-standalone core/math/math_funcs`, then run this test with the same variable.
//! The GDScript goldens of the same folder (fmod.json, ease.json, …: the engine's
//! script-visible double paths) are checked too.
//!
//! The doctest TEST_CASEs of tests/core/math/test_math_funcs.cpp are ported as the
//! `cpp_doctest_*` tests at the end of this file (`// @godot-test:`).
// @godot-unit: core/math/math_funcs
// The C++ TEST_CASEs write truncated values of pi (`1.5707963268`): they are kept as written,
// the reference values of the comparisons.
#![allow(clippy::approx_constant)]

use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::math::Math;
use gd_core::math::math_funcs::MathReal;
use gd_parity::{as_float, as_int, as_list, as_string, golden};
use std::sync::Mutex;

const UNIT: &str = "core/math/math_funcs";

// ---------------------------------------------------------------- input generation ---

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
}

const P10: [f64; 25] = [
    1e-12, 1e-11, 1e-10, 1e-9, 1e-8, 1e-7, 1e-6, 1e-5, 1e-4, 1e-3, 1e-2, 1e-1, 1e0, 1e1, 1e2, 1e3,
    1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12,
];

#[allow(clippy::excessive_precision)]
fn pool_d() -> Vec<f64> {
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
        Math::PI,
        -Math::PI,
        Math::TAU,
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

#[allow(clippy::excessive_precision)]
fn pool_f() -> Vec<f32> {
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

/// The scalar types of the oracle cases.
trait Real: MathReal + Copy + 'static {
    const SUFFIX: &'static str;
    fn pool() -> Vec<Self>;
    fn from_f64(v: f64) -> Self;
    fn tok(self) -> String;
}
impl Real for f64 {
    const SUFFIX: &'static str = "_f64";
    fn pool() -> Vec<Self> {
        pool_d()
    }
    fn from_f64(v: f64) -> Self {
        v
    }
    fn tok(self) -> String {
        format!("{:016x}", self.to_bits())
    }
}
impl Real for f32 {
    const SUFFIX: &'static str = "_f32";
    fn pool() -> Vec<Self> {
        pool_f()
    }
    fn from_f64(v: f64) -> Self {
        v as f32
    }
    fn tok(self) -> String {
        format!("{:08x}", self.to_bits())
    }
}

fn rnd_real<T: Real>(r: &mut Rng, pool: &[T]) -> T {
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

fn inputs<T: Copy, const N: usize>(pool: &[T], rnd: impl Fn(&mut Rng, &[T]) -> T) -> Vec<[T; N]> {
    let mut v = Vec::new();
    let mut r = Rng(N as u64);
    let mut random = |count: usize, v: &mut Vec<[T; N]>| {
        for _ in 0..count {
            let mut t = [pool[0]; N];
            for x in t.iter_mut() {
                *x = rnd(&mut r, pool);
            }
            v.push(t);
        }
    };
    match N {
        1 => {
            v.extend(pool.iter().map(|&a| [a; N]));
            random(200, &mut v);
        }
        2 => {
            for &a in pool {
                for &b in pool {
                    let mut t = [a; N];
                    t[1] = b;
                    v.push(t);
                }
            }
            random(1000, &mut v);
        }
        _ => random(4000, &mut v),
    }
    v
}

// ------------------------------------------------------------------ error capture ---

static ERRORS: Mutex<Vec<(std::thread::ThreadId, [String; 3])>> = Mutex::new(Vec::new());

#[allow(clippy::too_many_arguments)]
fn handler(
    _ud: *mut std::ffi::c_void,
    function: &str,
    _file: &str,
    _line: i32,
    error: &str,
    message: &str,
    _ed: bool,
    _t: ErrorHandlerType,
) {
    ERRORS.lock().unwrap().push((
        std::thread::current().id(),
        [function.into(), error.into(), message.into()],
    ));
}

fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        gd_core::core_globals::CoreGlobals::print_ready
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let h = Box::leak(Box::new(ErrorHandlerList {
            errfunc: Some(handler),
            ..Default::default()
        }));
        unsafe { add_error_handler(h) };
    });
}

fn take_errors() -> Vec<[String; 3]> {
    let me = std::thread::current().id();
    let mut log = ERRORS.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = log.drain(..).partition(|(t, _)| *t == me);
    *log = rest;
    mine.into_iter().map(|(_, e)| e).collect()
}

// ------------------------------------------------------------------- comparison ---

/// One output stream: tokens and, per row, a description of its inputs (diagnostics).
#[derive(Default)]
struct Out {
    toks: Vec<String>,
    rows: Vec<String>,
}
impl Out {
    fn tok(&mut self, t: impl Into<String>, row: &dyn std::fmt::Debug) {
        self.toks.push(t.into());
        self.rows.push(format!("{row:?}"));
    }
    fn check(mut self, case: &str) {
        let n_err = take_errors().len();
        self.toks.push(format!("errors={n_err}"));
        self.rows.push("(error count)".into());
        let g = golden(UNIT, case);
        let v = as_list(&g["value"]);
        let head = as_string(&v[2]);
        for (i, exp) in head.split(' ').enumerate() {
            assert_eq!(
                self.toks.get(i).map(String::as_str),
                Some(exp),
                "{case}: token {i}, inputs {}",
                self.rows.get(i).map(String::as_str).unwrap_or("?")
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
                        self.rows.get(i).map(String::as_str).unwrap_or("?")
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

/// ADR-0017: a NaN produced by a real function is compared by class only (its sign and
/// payload depend on the C++ compiler's instruction and operand choices).
fn mask_nan(t: &str) -> String {
    let nan = match t.len() {
        16 => {
            // Decimal integer tokens never parse to a NaN pattern (needs an `f` digit).
            let b = u64::from_str_radix(t, 16).unwrap_or(0);
            b & 0x7ff0000000000000 == 0x7ff0000000000000 && b & 0x000fffffffffffff != 0
        }
        8 => {
            let b = u32::from_str_radix(t, 16).unwrap_or(0);
            b & 0x7f800000 == 0x7f800000 && b & 0x007fffff != 0
        }
        _ => false,
    };
    if nan { "nan*".into() } else { t.into() }
}

fn real_case<T: Real, const N: usize>(name: &str, f: impl Fn(&[T; N]) -> String) {
    let mut o = Out::default();
    for a in inputs::<T, N>(&T::pool(), rnd_real::<T>) {
        let out = f(&a);
        // One function call can yield several tokens (modf).
        for t in out.split(' ') {
            o.tok(mask_nan(t), &a);
        }
    }
    o.check(&format!("{name}{}", T::SUFFIX));
}

/// Runs a generic real function on both overloads.
macro_rules! both {
    ($n:literal, $name:expr, |$a:ident| $body:expr) => {{
        fn go<T: Real>() {
            real_case::<T, $n>($name, |$a: &[T; $n]| $body);
        }
        go::<f64>();
        go::<f32>();
    }};
}
macro_rules! u1 {
    ($f:ident) => {
        both!(1, stringify!($f), |a| Math::$f(a[0]).tok())
    };
}
macro_rules! u1b {
    ($f:ident) => {
        both!(1, stringify!($f), |a| b(Math::$f(a[0])))
    };
}
macro_rules! u2 {
    ($f:ident) => {
        both!(2, stringify!($f), |a| Math::$f(a[0], a[1]).tok())
    };
}
macro_rules! u3 {
    ($f:ident) => {
        both!(3, stringify!($f), |a| Math::$f(a[0], a[1], a[2]).tok())
    };
}
macro_rules! u5 {
    ($f:ident) => {
        both!(5, stringify!($f), |a| Math::$f(
            a[0], a[1], a[2], a[3], a[4]
        )
        .tok())
    };
}
macro_rules! u8_ {
    ($f:ident) => {
        both!(8, stringify!($f), |a| Math::$f(
            a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]
        )
        .tok())
    };
}

fn b(v: bool) -> String {
    if v { "1" } else { "0" }.into()
}

// ------------------------------------------------------------------------ tests ---

#[test]
fn trigonometric_and_hyperbolic() {
    install();
    u1!(sin);
    u1!(cos);
    u1!(tan);
    u1!(sinh);
    u1!(sinc);
    u1!(sincn);
    u1!(cosh);
    u1!(tanh);
    u1!(asin);
    u1!(acos);
    u1!(atan);
    u2!(atan2);
    u1!(asinh);
    u1!(acosh);
    u1!(atanh);
}

#[test]
fn elementary() {
    install();
    u1!(sqrt);
    u2!(fmod);
    both!(1, "modf", |a| {
        let mut y = a[0];
        let f = Math::modf(a[0], &mut y);
        format!("{} {}", f.tok(), y.tok())
    });
    u1!(floor);
    u1!(ceil);
    u2!(pow);
    u1!(log);
    u1!(log1p);
    u1!(log2);
    u1!(exp);
    u1!(abs);
    u1b!(is_nan);
    u1b!(is_inf);
    u1b!(is_finite);
    u1!(round);
    u1!(fract);
    u1!(linear_to_db);
    u1!(db_to_linear);
}

#[test]
fn modulo_angles_interpolation() {
    install();
    u2!(fposmod);
    u2!(fposmodp);
    u1!(deg_to_rad);
    u1!(rad_to_deg);
    u3!(lerp);
    u5!(cubic_interpolate);
    u5!(cubic_interpolate_angle);
    u8_!(cubic_interpolate_in_time);
    u8_!(cubic_interpolate_angle_in_time);
    u5!(bezier_interpolate);
    u5!(bezier_derivative);
    u2!(angle_difference);
    u3!(lerp_angle);
    u3!(inverse_lerp);
    u5!(remap);
    u3!(smoothstep);
    u3!(move_toward);
    u3!(rotate_toward);
    u3!(wrapf);
    u2!(pingpong);
}

#[test]
fn approximate_comparisons() {
    install();
    both!(3, "is_equal_approx_tol", |a| b(Math::is_equal_approx_tol(
        a[0], a[1], a[2]
    )));
    both!(2, "is_equal_approx", |a| b(Math::is_equal_approx(
        a[0], a[1]
    )));
    u1b!(is_zero_approx);
    both!(2, "is_same", |a| b(Math::is_same(a[0], a[1])));
}

#[test]
fn double_only_functions() {
    install();
    real_case::<f64, 2>("ease", |a| Math::ease(a[0], a[1]).tok());
    real_case::<f64, 1>("step_decimals", |a| Math::step_decimals(a[0]).to_string());
    real_case::<f64, 1>("range_step_decimals", |a| {
        Math::range_step_decimals(a[0]).to_string()
    });
    real_case::<f64, 2>("snapped", |a| Math::snapped(a[0], a[1]).tok());
}

#[test]
fn float_only_functions() {
    install();
    real_case::<f32, 1>("fast_ftoi", |a| Math::fast_ftoi(a[0]).to_string());
    real_case::<f32, 3>("snap_scalar", |a| Math::snap_scalar(a[0], a[1], a[2]).tok());
    real_case::<f32, 4>("snap_scalar_separation", |a| {
        Math::snap_scalar_separation(a[0], a[1], a[2], a[3]).tok()
    });
}

// ---------------------------------------------------------------- integer cases ---

const I32: [i32; 18] = [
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
const U32: [u32; 12] = [
    0,
    1,
    2,
    3,
    7,
    64,
    1023,
    1024,
    u32::MAX,
    u32::MAX - 1,
    0x80000000,
    100000,
];
const I64: [i64; 20] = [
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
const U64: [u64; 11] = [
    0,
    1,
    2,
    3,
    7,
    64,
    1024,
    u64::MAX,
    u64::MAX - 1,
    0x8000000000000000,
    4294967296,
];

/// `(T)p_r.next()` — truncating conversion, as the C++ cast.
trait FromU64: Copy {
    fn from_u64(v: u64) -> Self;
}
macro_rules! from_u64 {
    ($($t:ty),*) => { $(impl FromU64 for $t { fn from_u64(v: u64) -> Self { v as $t } })* };
}
from_u64!(i32, u32, i64, u64);

fn rnd_int<T: FromU64>(r: &mut Rng, pool: &[T]) -> T {
    let u = r.next();
    if u & 1 != 0 {
        return pool[((u >> 1) % pool.len() as u64) as usize];
    }
    T::from_u64(r.next())
}

fn int_inputs<T: FromU64, const N: usize>(pool: &[T]) -> Vec<[T; N]> {
    let mut v = Vec::new();
    match N {
        1 => v.extend(pool.iter().map(|&a| [a; N])),
        2 => {
            for &a in pool {
                for &b in pool {
                    let mut t = [a; N];
                    t[1] = b;
                    v.push(t);
                }
            }
        }
        _ => {
            for &a in pool {
                for &b in pool {
                    for &c in pool {
                        let mut t = [a; N];
                        t[1] = b;
                        t[2] = c;
                        v.push(t);
                    }
                }
            }
        }
    }
    let mut r = Rng(100 + N as u64);
    for _ in 0..2000 {
        let mut t = [pool[0]; N];
        for x in t.iter_mut() {
            *x = rnd_int(&mut r, pool);
        }
        v.push(t);
    }
    v
}

#[test]
fn integer_abs() {
    install();
    let mut o = Out::default();
    for v in i8::MIN..=i8::MAX {
        o.tok(Math::abs(v).to_string(), &v);
    }
    o.check("abs_i8");
    let mut o = Out::default();
    for v in i16::MIN..=i16::MAX {
        o.tok(Math::abs(v).to_string(), &v);
    }
    o.check("abs_i16");
    let mut o = Out::default();
    for a in int_inputs::<i32, 1>(&I32) {
        o.tok(Math::abs(a[0]).to_string(), &a);
    }
    o.check("abs_i32");
    let mut o = Out::default();
    for a in int_inputs::<i64, 1>(&I64) {
        o.tok(Math::abs(a[0]).to_string(), &a);
    }
    o.check("abs_i64");
}

macro_rules! signed_division_cases {
    ($t:ty, $u:ty, $pool:expr, $suffix:literal) => {{
        let mut o = Out::default();
        for a in int_inputs::<$t, 2>(&$pool) {
            if a[1] == 0 {
                o.tok("Z", &a);
                continue;
            }
            let offset: $t = if a[0] < 0 && a[1] < 0 { 1 } else { -1 };
            let sum = a[0].wrapping_add(a[1]).wrapping_add(offset);
            let r = Math::division_round_up(a[0], a[1]);
            if sum == <$t>::MIN && a[1] == -1 {
                // SIGFPE in C++; ADR-0016: two's complement result.
                assert_eq!(r, <$t>::MIN, "division_round_up{:?} (ADR-0016)", a);
                o.tok("X", &a);
                continue;
            }
            o.tok(r.to_string(), &a);
        }
        o.check(concat!("division_round_up_", $suffix));
        let (mut d, mut m) = (Out::default(), Out::default());
        for a in int_inputs::<$t, 2>(&$pool) {
            if a[1] == 0 {
                d.tok("Z", &a);
                m.tok("Z", &a);
                continue;
            }
            d.tok(Math::division_no_overflow(a[0], a[1]).to_string(), &a);
            m.tok(Math::modulo_no_overflow(a[0], a[1]).to_string(), &a);
        }
        d.check(concat!("division_no_overflow_", $suffix));
        m.check(concat!("modulo_no_overflow_", $suffix));
    }};
}

macro_rules! unsigned_division_cases {
    ($t:ty, $pool:expr, $suffix:literal) => {{
        let mut o = Out::default();
        for a in int_inputs::<$t, 2>(&$pool) {
            if a[1] == 0 {
                o.tok("Z", &a);
                continue;
            }
            o.tok(Math::division_round_up(a[0], a[1]).to_string(), &a);
        }
        o.check(concat!("division_round_up_", $suffix));
    }};
}

#[test]
fn integer_division_helpers() {
    install();
    signed_division_cases!(i32, u32, I32, "i32");
    unsigned_division_cases!(u32, U32, "u32");
    signed_division_cases!(i64, u64, I64, "i64");
    unsigned_division_cases!(u64, U64, "u64");
}

#[test]
fn posmod_wrapi_larger_prime() {
    install();
    let mut o = Out::default();
    for a in int_inputs::<i64, 2>(&I64) {
        let r = Math::posmod(a[0], a[1]);
        if a[0] == i64::MIN && a[1] == -1 {
            assert_eq!(r, 0, "posmod(INT64_MIN, -1) (ADR-0016)");
            o.tok("X", &a);
            continue;
        }
        o.tok(r.to_string(), &a);
    }
    o.check("posmod_i64");

    let mut o = Out::default();
    for a in int_inputs::<i64, 3>(&I64) {
        let range = a[2].wrapping_sub(a[1]);
        let diff = a[0].wrapping_sub(a[1]);
        let r = Math::wrapi(a[0], a[1], a[2]);
        if range == -1 && diff == i64::MIN {
            // C++: (INT64_MIN % -1) -> SIGFPE; ADR-0016: remainder 0.
            assert_eq!(r, a[1].wrapping_add(0i64.wrapping_add(range) % range));
            o.tok("X", &a);
            continue;
        }
        o.tok(r.to_string(), &a);
    }
    o.check("wrapi");

    let mut pool = U32.to_vec();
    pool.extend([4, 5, 6, 12, 13, 1610612740, 1610612741, 1610612742]);
    let mut o = Out::default();
    for a in int_inputs::<u32, 1>(&pool) {
        o.tok(Math::larger_prime(a[0]).to_string(), &a);
    }
    o.check("larger_prime");
}

#[test]
fn error_paths_match_cpp() {
    install();
    let g = golden(UNIT, "error_paths");
    let v = as_list(&g["value"]);
    let rets: Vec<i64> = as_list(&v[0]).iter().map(as_int).collect();
    let got = vec![
        Math::posmod(5, 0),
        Math::larger_prime(1610612741) as i64,
        Math::larger_prime(u32::MAX) as i64,
    ];
    assert_eq!(got, rets);
    let exp: Vec<[String; 3]> = as_list(&v[1])
        .iter()
        .map(|e| {
            let e = as_list(e);
            [as_string(&e[0]), as_string(&e[1]), as_string(&e[2])]
        })
        .collect();
    assert_eq!(take_errors(), exp);
}

#[test]
fn half_floats() {
    install();
    let (mut hb, mut hf, mut hp) = (Out::default(), Out::default(), Out::default());
    for h in 0..=u16::MAX {
        hb.tok(Math::halfbits_to_floatbits(h).to_string(), &h);
        hf.tok(Math::half_to_float(h).tok(), &h);
        hp.tok(Math::halfptr_to_float(&h).tok(), &h);
    }
    hb.check("halfbits_to_floatbits");
    hf.check("half_to_float");
    hp.check("halfptr_to_float");
    let mut mh = Out::default();
    for f in pool_f() {
        mh.tok(Math::make_half_float(f).to_string(), &f);
    }
    let mut r = Rng(77);
    for _ in 0..100000 {
        let f = f32::from_bits(r.next() as u32);
        mh.tok(Math::make_half_float(f).to_string(), &f.to_bits());
    }
    mh.check("make_half_float");
}

#[test]
fn halfbits_to_floatbits_is_const() {
    const ONE: u32 = Math::halfbits_to_floatbits(0x3c00);
    assert_eq!(f32::from_bits(ONE), 1.0);
    const W: i64 = Math::wrapi(-1, 0, 5);
    assert_eq!(W, 4);
}

// ------------------------------------------- GDScript goldens (engine double paths) ---

/// A result of a script-visible Math function, as encoded in the GDScript goldens.
#[derive(Debug)]
enum R {
    F(f64),
    I(i64),
    B(bool),
}

/// GDScript golden rows `[inputs…, results…]` (`n_in` inputs). Floats bit for bit, a NaN
/// by class only (ADR-0017); a `nil` result marks a row the oracle excluded.
fn check_gd(case: &str, n_in: usize, f: impl Fn(&[gd_parity::Value]) -> Vec<R>) {
    let rows = gd_rows(case);
    assert!(!rows.is_empty(), "{case}: empty golden");
    for r in rows {
        let got = f(&r[..n_in]);
        assert_eq!(got.len(), r.len() - n_in, "{case}: result count");
        for (k, (g, e)) in got.iter().zip(&r[n_in..]).enumerate() {
            let ctx = format!("{case} result {k} for inputs {:?}", &r[..n_in]);
            match (g, gd_parity::tag(e)) {
                (_, "nil") => {}
                (R::F(g), "float") => {
                    let e = as_float(e);
                    if !(g.is_nan() && e.is_nan()) {
                        gd_parity::assert_f64_bits(*g, e, &ctx);
                    }
                }
                (R::I(g), "int") => assert_eq!(*g, as_int(e), "{ctx}"),
                (R::B(g), "bool") => assert_eq!(*g, gd_parity::as_bool(e), "{ctx}"),
                (g, t) => panic!("{ctx}: Rust {g:?} vs golden type {t}"),
            }
        }
    }
}

fn gd_rows(case: &str) -> Vec<Vec<gd_parity::Value>> {
    as_list(&golden(UNIT, case)["value"])
        .iter()
        .map(|r| as_list(r).clone())
        .collect()
}

fn f1(case: &str, f: impl Fn(f64) -> f64) {
    check_gd(case, 1, |a| vec![R::F(f(as_float(&a[0])))]);
}
fn b1(case: &str, f: impl Fn(f64) -> bool) {
    check_gd(case, 1, |a| vec![R::B(f(as_float(&a[0])))]);
}
fn f2(case: &str, f: impl Fn(f64, f64) -> f64) {
    check_gd(case, 2, |a| vec![R::F(f(as_float(&a[0]), as_float(&a[1])))]);
}
fn f3(case: &str, f: impl Fn(f64, f64, f64) -> f64) {
    check_gd(case, 3, |a| {
        vec![R::F(f(as_float(&a[0]), as_float(&a[1]), as_float(&a[2])))]
    });
}

#[test]
fn gdscript_goldens_unary_binary() {
    install();
    for (case, f) in [
        ("sin", Math::sin as fn(f64) -> f64),
        ("cos", Math::cos),
        ("tan", Math::tan),
        ("sinh", Math::sinh),
        ("cosh", Math::cosh),
        ("tanh", Math::tanh),
        ("asin", Math::asin),
        ("acos", Math::acos),
        ("atan", Math::atan),
        ("asinh", Math::asinh),
        ("acosh", Math::acosh),
        ("atanh", Math::atanh),
        ("sqrt", Math::sqrt),
        ("exp", Math::exp),
        ("log", Math::log),
        ("floor", Math::floor),
        ("ceil", Math::ceil),
        ("round", Math::round),
        ("absf", Math::abs),
        ("deg_to_rad", Math::deg_to_rad),
        ("rad_to_deg", Math::rad_to_deg),
        ("linear_to_db", Math::linear_to_db),
        ("db_to_linear", Math::db_to_linear),
    ] {
        f1(case, f);
    }
    for (case, f) in [
        ("is_nan", Math::is_nan as fn(f64) -> bool),
        ("is_inf", Math::is_inf),
        ("is_finite", Math::is_finite),
        ("is_zero_approx", Math::is_zero_approx),
    ] {
        b1(case, f);
    }
    check_gd("step_decimals", 1, |a| {
        vec![R::I(Math::step_decimals(as_float(&a[0])) as i64)]
    });
    for (case, f) in [
        ("atan2", Math::atan2 as fn(f64, f64) -> f64),
        ("fmod", Math::fmod),
        ("fposmod", Math::fposmod),
        ("pow", Math::pow),
        ("snappedf", Math::snapped),
        ("ease", Math::ease),
        ("angle_difference", Math::angle_difference),
        ("pingpong", Math::pingpong),
    ] {
        f2(case, f);
    }
    check_gd("is_equal_approx", 2, |a| {
        vec![R::B(Math::is_equal_approx(
            as_float(&a[0]),
            as_float(&a[1]),
        ))]
    });
    // posmod(x, 0) and posmod(INT64_MIN, -1) are excluded (nil) by the GDScript oracle.
    check_gd("posmod", 2, |a| {
        let (x, y) = (as_int(&a[0]), as_int(&a[1]));
        vec![R::I(if y == 0 { 0 } else { Math::posmod(x, y) })]
    });
}

#[test]
fn gdscript_goldens_ternary_and_families() {
    install();
    for (case, f) in [
        ("lerpf", Math::lerp as fn(f64, f64, f64) -> f64),
        ("lerp_angle", Math::lerp_angle),
        ("inverse_lerp", Math::inverse_lerp),
        ("smoothstep", Math::smoothstep),
        ("move_toward", Math::move_toward),
        ("rotate_toward", Math::rotate_toward),
        ("wrapf", Math::wrapf),
    ] {
        f3(case, f);
    }
    // Same calls as the GDScript oracle (core__math__math_funcs.gd).
    check_gd("interpolation_family", 3, |a| {
        let (a, b, t) = (as_float(&a[0]), as_float(&a[1]), as_float(&a[2]));
        vec![
            R::F(Math::cubic_interpolate(a, b, a - 1.0, b + 2.0, t)),
            R::F(Math::cubic_interpolate_angle(a, b, a - 1.0, b + 2.0, t)),
            R::F(Math::cubic_interpolate_in_time(
                a,
                b,
                a - 1.0,
                b + 2.0,
                t,
                1.0,
                0.5,
                2.0,
            )),
            R::F(Math::cubic_interpolate_angle_in_time(
                a,
                b,
                a - 1.0,
                b + 2.0,
                t,
                1.0,
                0.5,
                2.0,
            )),
            R::F(Math::bezier_interpolate(a, a + 0.3, b - 0.2, b, t)),
            R::F(Math::bezier_derivative(a, a + 0.3, b - 0.2, b, t)),
            R::F(Math::remap(t, a, b, -1.0, 4.0)),
        ]
    });
    // wrapi(v, lo, hi), clampi(v, lo, hi) (= CLAMP, core/typedefs).
    check_gd("wrapi_clampi", 3, |a| {
        let (v, lo, hi) = (as_int(&a[0]), as_int(&a[1]), as_int(&a[2]));
        vec![
            R::I(Math::wrapi(v, lo, hi)),
            R::I(gd_core::typedefs::CLAMP(v, lo, hi)),
        ]
    });
}

/// Every GDScript golden of this folder is either checked above or owned by another unit.
#[test]
fn every_gdscript_golden_is_accounted_for() {
    const CHECKED: &[&str] = &[
        "sin",
        "cos",
        "tan",
        "sinh",
        "cosh",
        "tanh",
        "asin",
        "acos",
        "atan",
        "asinh",
        "acosh",
        "atanh",
        "sqrt",
        "exp",
        "log",
        "floor",
        "ceil",
        "round",
        "absf",
        "deg_to_rad",
        "rad_to_deg",
        "linear_to_db",
        "db_to_linear",
        "is_nan",
        "is_inf",
        "is_finite",
        "is_zero_approx",
        "step_decimals",
        "atan2",
        "fmod",
        "fposmod",
        "pow",
        "snappedf",
        "ease",
        "angle_difference",
        "pingpong",
        "is_equal_approx",
        "posmod",
        "lerpf",
        "lerp_angle",
        "inverse_lerp",
        "smoothstep",
        "move_toward",
        "rotate_toward",
        "wrapf",
        "interpolation_family",
        "wrapi_clampi",
    ];
    // Variant utility wrappers (core/variant/variant_utility: int64 conversions, SIGN,
    // CLAMP) and math_funcs_binary (nearest_po2): checked with their own units.
    const OTHER_UNITS: &[&str] = &[
        "floori",
        "ceili",
        "roundi",
        "snappedi",
        "signf",
        "clampf",
        "nearest_po2",
    ];
    const PENDING: &[&str] = &[];
    let dir = gd_parity::repo_root().join("port/golden/core__math__math_funcs");
    let mut gd: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            !std::fs::read_to_string(p)
                .unwrap()
                .contains("cpp_standalone")
        })
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .filter(|n| !CHECKED.contains(&n.as_str()) && !OTHER_UNITS.contains(&n.as_str()))
        .collect();
    gd.sort();
    assert_eq!(
        gd, PENDING,
        "GDScript goldens neither checked nor listed as pending"
    );
}

// ------------------------------- C++ TEST_CASEs (tests/core/math/test_math_funcs.cpp) ---
//
// One #[test] per TEST_CASE, with every CHECK and static_assert in order (a static_assert
// is checked at run time here). A TEST_CASE_TEMPLATE runs for each of its types. Casts and
// literals follow the C++ conversions: `(T)x` is `c::<T>(x)` (`MathReal::_c`, the C++
// conversion), a `(T)` value combined with a `double` such as `Math::TAU` is a `double`
// (so an `f64` here), and `doctest::Approx` is `gd_parity::doctest_approx`.

use gd_core::math::math_defs::CMP_EPSILON;
use gd_core::math::math_funcs::{DivisionInt, MathAbs};
use gd_core::typedefs::{CLAMP, MAX, MIN, SIGN};
use gd_parity::check_approx;
use std::fmt::Debug;

/// The `T` of the `float` / `double` TEST_CASE_TEMPLATEs, widened to `double` the way
/// doctest compares it.
trait TT: MathReal + PartialOrd {
    fn f(self) -> f64;
}
impl TT for f32 {
    fn f(self) -> f64 {
        self as f64
    }
}
impl TT for f64 {
    fn f(self) -> f64 {
        self
    }
}

/// `(T)v`.
fn c<T: MathReal>(v: f64) -> T {
    T::_c(v)
}

/// `CHECK(x == doctest::Approx((T)v))`.
#[track_caller]
fn ap<T: TT>(x: T, v: f64) {
    check_approx(x.f(), c::<T>(v).f());
}

// @godot-test: [Math] C++ macros
#[test]
fn cpp_doctest_cpp_macros() {
    assert_eq!(MIN(-2, 2), -2);
    assert_eq!(MIN(600, 2), 2);

    assert_eq!(MAX(-2, 2), 2);
    assert_eq!(MAX(600, 2), 600);

    assert_eq!(CLAMP(600, -2, 2), 2);
    assert_eq!(CLAMP(620, 600, 650), 620);
    // `max` is lower than `min`.
    assert_eq!(CLAMP(620, 600, 50), 50);

    assert_eq!(Math::abs(-5), 5);
    assert_eq!(Math::abs(0), 0);
    assert_eq!(Math::abs(5), 5);

    // `SIGN(int)` is an `int`, compared with a `double` literal.
    assert_eq!(SIGN(-5) as f64, -1.0);
    assert_eq!(SIGN(0) as f64, 0.0);
    assert_eq!(SIGN(5) as f64, 1.0);
    // Check that SIGN(Math::NaN) returns 0.0.
    assert_eq!(SIGN(Math::NaN), 0.0);
}

// @godot-test: [Math] Power of two functions
#[test]
fn cpp_doctest_power_of_two_functions() {
    // The `(uint32_t)` arguments select the `uint32_t` overloads (`_u32`, ADR-0005).
    assert_eq!(Math::next_power_of_2_u32(0), 0);
    assert_eq!(Math::next_power_of_2_u32(1), 1);
    assert_eq!(Math::next_power_of_2_u32(16), 16);
    assert_eq!(Math::next_power_of_2_u32(17), 32);
    assert_eq!(Math::next_power_of_2_u32(65535), 65536);

    assert_eq!(Math::previous_power_of_2_u32(0), 0);
    assert_eq!(Math::previous_power_of_2_u32(1), 1);
    assert_eq!(Math::previous_power_of_2_u32(16), 16);
    assert_eq!(Math::previous_power_of_2_u32(17), 16);
    assert_eq!(Math::previous_power_of_2_u32(65535), 32768);

    assert_eq!(Math::closest_power_of_2_u32(0), 0);
    assert_eq!(Math::closest_power_of_2_u32(1), 1);
    assert_eq!(Math::closest_power_of_2_u32(16), 16);
    assert_eq!(Math::closest_power_of_2_u32(17), 16);
    assert_eq!(Math::closest_power_of_2_u32(65535), 65536);

    assert_eq!(Math::get_shift_from_power_of_2_u32(0), -1);
    assert_eq!(Math::get_shift_from_power_of_2_u32(1), 0);
    assert_eq!(Math::get_shift_from_power_of_2_u32(16), 4);
    assert_eq!(Math::get_shift_from_power_of_2_u32(17), -1);
    assert_eq!(Math::get_shift_from_power_of_2_u32(65535), -1);

    assert_eq!(Math::nearest_shift_u32(0), 0);
    assert_eq!(Math::nearest_shift_u32(1), 1);
    assert_eq!(Math::nearest_shift_u32(16), 5);
    assert_eq!(Math::nearest_shift_u32(17), 5);
    assert_eq!(Math::nearest_shift_u32(65535), 16);
}

/// The `T` of `TEST_CASE_TEMPLATE("[Math] abs", T, int, float, double)`.
trait AbsT: MathAbs + PartialEq + Debug {
    /// `(T)v`: `(int)v` truncates toward zero.
    fn cast(v: f64) -> Self;
}
impl AbsT for i32 {
    fn cast(v: f64) -> i32 {
        v as i32
    }
}
impl AbsT for f32 {
    fn cast(v: f64) -> f32 {
        v as f32
    }
}
impl AbsT for f64 {
    fn cast(v: f64) -> f64 {
        v
    }
}

fn abs_case<T: AbsT>() {
    assert_eq!(Math::abs(T::cast(-1.0)), T::cast(1.0));
    assert_eq!(Math::abs(T::cast(0.0)), T::cast(0.0));
    assert_eq!(Math::abs(T::cast(1.0)), T::cast(1.0));
    assert_eq!(Math::abs(T::cast(0.1)), T::cast(0.1));
}

// @godot-test: [Math] abs
#[test]
fn cpp_doctest_abs() {
    abs_case::<i32>();
    abs_case::<f32>();
    abs_case::<f64>();
}

fn round_floor_ceil_case<T: TT>() {
    assert_eq!(Math::round(c::<T>(1.5)), c::<T>(2.0));
    assert_eq!(Math::round(c::<T>(1.6)), c::<T>(2.0));
    assert_eq!(Math::round(c::<T>(-1.5)), c::<T>(-2.0));
    assert_eq!(Math::round(c::<T>(-1.1)), c::<T>(-1.0));

    assert_eq!(Math::floor(c::<T>(1.5)), c::<T>(1.0));
    assert_eq!(Math::floor(c::<T>(-1.5)), c::<T>(-2.0));

    assert_eq!(Math::ceil(c::<T>(1.5)), c::<T>(2.0));
    assert_eq!(Math::ceil(c::<T>(-1.9)), c::<T>(-1.0));
}

// @godot-test: [Math] round/floor/ceil
#[test]
fn cpp_doctest_round_floor_ceil() {
    round_floor_ceil_case::<f32>();
    round_floor_ceil_case::<f64>();
}

fn division_round_up_unsigned_case<T: DivisionInt + PartialEq + Debug + From<u8>>() {
    let t = T::from;
    assert_eq!(Math::division_round_up(t(0), t(64)), t(0));
    assert_eq!(Math::division_round_up(t(1), t(64)), t(1));
    assert_eq!(Math::division_round_up(t(63), t(64)), t(1));
    assert_eq!(Math::division_round_up(t(64), t(64)), t(1));
    assert_eq!(Math::division_round_up(t(65), t(64)), t(2));
    assert_eq!(Math::division_round_up(t(65), t(1)), t(65));
}

// @godot-test: [Math] integer division round up unsigned
#[test]
fn cpp_doctest_integer_division_round_up_unsigned() {
    division_round_up_unsigned_case::<u32>();
    division_round_up_unsigned_case::<u64>();
}

fn division_round_up_signed_case<T: DivisionInt + PartialEq + Debug + From<i8>>() {
    let t = T::from;
    assert_eq!(Math::division_round_up(t(0), t(64)), t(0));
    assert_eq!(Math::division_round_up(t(1), t(64)), t(1));
    assert_eq!(Math::division_round_up(t(63), t(64)), t(1));
    assert_eq!(Math::division_round_up(t(64), t(64)), t(1));
    assert_eq!(Math::division_round_up(t(65), t(64)), t(2));
    assert_eq!(Math::division_round_up(t(65), t(1)), t(65));
    assert_eq!(Math::division_round_up(t(-1), t(64)), t(0));
    assert_eq!(Math::division_round_up(t(-1), t(-1)), t(1));
    assert_eq!(Math::division_round_up(t(-1), t(1)), t(-1));
    assert_eq!(Math::division_round_up(t(-1), t(-2)), t(1));
    assert_eq!(Math::division_round_up(t(-4), t(-2)), t(2));
}

// @godot-test: [Math] integer division round up signed
#[test]
fn cpp_doctest_integer_division_round_up_signed() {
    division_round_up_signed_case::<i32>();
    division_round_up_signed_case::<i64>();
}

fn sin_cos_tan_case<T: TT>() {
    ap(Math::sin(c::<T>(-0.1)), -0.0998334166);
    ap(Math::sin(c::<T>(0.1)), 0.0998334166);
    ap(Math::sin(c::<T>(0.5)), 0.4794255386);
    ap(Math::sin(c::<T>(1.0)), 0.8414709848);
    ap(Math::sin(c::<T>(1.5)), 0.9974949866);
    ap(Math::sin(c::<T>(450.0)), -0.683283725);

    ap(Math::cos(c::<T>(-0.1)), 0.99500416530);
    ap(Math::cos(c::<T>(0.1)), 0.9950041653);
    ap(Math::cos(c::<T>(0.5)), 0.8775825619);
    ap(Math::cos(c::<T>(1.0)), 0.5403023059);
    ap(Math::cos(c::<T>(1.5)), 0.0707372017);
    ap(Math::cos(c::<T>(450.0)), -0.7301529642);

    ap(Math::tan(c::<T>(-0.1)), -0.1003346721);
    ap(Math::tan(c::<T>(0.1)), 0.1003346721);
    ap(Math::tan(c::<T>(0.5)), 0.5463024898);
    ap(Math::tan(c::<T>(1.0)), 1.5574077247);
    ap(Math::tan(c::<T>(1.5)), 14.1014199472);
    ap(Math::tan(c::<T>(450.0)), 0.9358090134);
}

// @godot-test: [Math] sin/cos/tan
#[test]
fn cpp_doctest_sin_cos_tan() {
    sin_cos_tan_case::<f32>();
    sin_cos_tan_case::<f64>();
}

fn sinh_cosh_tanh_case<T: TT>() {
    ap(Math::sinh(c::<T>(-0.1)), -0.10016675);
    ap(Math::sinh(c::<T>(0.1)), 0.10016675);
    ap(Math::sinh(c::<T>(0.5)), 0.5210953055);
    ap(Math::sinh(c::<T>(1.0)), 1.1752011936);
    ap(Math::sinh(c::<T>(1.5)), 2.1292794551);

    ap(Math::cosh(c::<T>(-0.1)), 1.0050041681);
    ap(Math::cosh(c::<T>(0.1)), 1.0050041681);
    ap(Math::cosh(c::<T>(0.5)), 1.1276259652);
    ap(Math::cosh(c::<T>(1.0)), 1.5430806348);
    ap(Math::cosh(c::<T>(1.5)), 2.3524096152);

    ap(Math::tanh(c::<T>(-0.1)), -0.0996679946);
    ap(Math::tanh(c::<T>(0.1)), 0.0996679946);
    ap(Math::tanh(c::<T>(0.5)), 0.4621171573);
    ap(Math::tanh(c::<T>(1.0)), 0.761594156);
    ap(Math::tanh(c::<T>(1.5)), 0.9051482536);
    ap(Math::tanh(c::<T>(450.0)), 1.0);
}

// @godot-test: [Math] sinh/cosh/tanh
#[test]
fn cpp_doctest_sinh_cosh_tanh() {
    sinh_cosh_tanh_case::<f32>();
    sinh_cosh_tanh_case::<f64>();
}

fn asin_acos_atan_case<T: TT>() {
    ap(Math::asin(c::<T>(-0.1)), -0.1001674212);
    ap(Math::asin(c::<T>(0.1)), 0.1001674212);
    ap(Math::asin(c::<T>(0.5)), 0.5235987756);
    ap(Math::asin(c::<T>(1.0)), 1.5707963268);
    ap(Math::asin(c::<T>(2.0)), 1.5707963268);
    ap(Math::asin(c::<T>(-2.0)), -1.5707963268);

    ap(Math::acos(c::<T>(-0.1)), 1.670963748);
    ap(Math::acos(c::<T>(0.1)), 1.4706289056);
    ap(Math::acos(c::<T>(0.5)), 1.0471975512);
    ap(Math::acos(c::<T>(1.0)), 0.0);
    ap(Math::acos(c::<T>(2.0)), 0.0);
    ap(Math::acos(c::<T>(-2.0)), Math::PI);

    ap(Math::atan(c::<T>(-0.1)), -0.0996686525);
    ap(Math::atan(c::<T>(0.1)), 0.0996686525);
    ap(Math::atan(c::<T>(0.5)), 0.463647609);
    ap(Math::atan(c::<T>(1.0)), 0.7853981634);
    ap(Math::atan(c::<T>(1.5)), 0.9827937232);
    ap(Math::atan(c::<T>(450.0)), 1.5685741082);
}

// @godot-test: [Math] asin/acos/atan
#[test]
fn cpp_doctest_asin_acos_atan() {
    asin_acos_atan_case::<f32>();
    asin_acos_atan_case::<f64>();
}

fn asinh_acosh_atanh_case<T: TT>() {
    ap(Math::asinh(c::<T>(-2.0)), -1.4436354751);
    ap(Math::asinh(c::<T>(-0.1)), -0.0998340788);
    ap(Math::asinh(c::<T>(0.1)), 0.0998340788);
    ap(Math::asinh(c::<T>(0.5)), 0.4812118250);
    ap(Math::asinh(c::<T>(1.0)), 0.8813735870);
    ap(Math::asinh(c::<T>(2.0)), 1.4436354751);

    ap(Math::acosh(c::<T>(-2.0)), 0.0);
    ap(Math::acosh(c::<T>(-0.1)), 0.0);
    ap(Math::acosh(c::<T>(0.1)), 0.0);
    ap(Math::acosh(c::<T>(0.5)), 0.0);
    ap(Math::acosh(c::<T>(1.0)), 0.0);
    ap(Math::acosh(c::<T>(2.0)), 1.3169578969);
    ap(Math::acosh(c::<T>(450.0)), 6.8023935287);

    assert!(Math::is_inf(Math::atanh(c::<T>(-2.0))));
    assert!(Math::atanh(c::<T>(-2.0)) < c::<T>(0.0));
    assert!(Math::is_inf(Math::atanh(c::<T>(-1.0))));
    assert!(Math::atanh(c::<T>(-1.0)) < c::<T>(0.0));
    ap(Math::atanh(c::<T>(-0.1)), -0.1003353477);
    ap(Math::atanh(c::<T>(0.1)), 0.1003353477);
    ap(Math::atanh(c::<T>(0.5)), 0.5493061443);
    assert!(Math::is_inf(Math::atanh(c::<T>(1.0))));
    assert!(Math::atanh(c::<T>(1.0)) > c::<T>(0.0));
    assert!(Math::is_inf(Math::atanh(c::<T>(1.5))));
    assert!(Math::atanh(c::<T>(1.5)) > c::<T>(0.0));
    assert!(Math::is_inf(Math::atanh(c::<T>(450.0))));
    assert!(Math::atanh(c::<T>(450.0)) > c::<T>(0.0));
}

// @godot-test: [Math] asinh/acosh/atanh
#[test]
fn cpp_doctest_asinh_acosh_atanh() {
    asinh_acosh_atanh_case::<f32>();
    asinh_acosh_atanh_case::<f64>();
}

fn sinc_sincn_atan2_case<T: TT>() {
    ap(Math::sinc(c::<T>(-0.1)), 0.9983341665);
    ap(Math::sinc(c::<T>(0.1)), 0.9983341665);
    ap(Math::sinc(c::<T>(0.5)), 0.9588510772);
    ap(Math::sinc(c::<T>(1.0)), 0.8414709848);
    ap(Math::sinc(c::<T>(1.5)), 0.6649966577);
    ap(Math::sinc(c::<T>(450.0)), -0.0015184083);

    ap(Math::sincn(c::<T>(-0.1)), 0.9836316431);
    ap(Math::sincn(c::<T>(0.1)), 0.9836316431);
    ap(Math::sincn(c::<T>(0.5)), 0.6366197724);
    ap(Math::sincn(c::<T>(1.0)), 0.0);
    ap(Math::sincn(c::<T>(1.5)), -0.2122065908);
    ap(Math::sincn(c::<T>(450.0)), 0.0);

    ap(Math::atan2(c::<T>(-0.1), c::<T>(0.5)), -0.1973955598);
    ap(Math::atan2(c::<T>(0.1), c::<T>(-0.5)), 2.9441970937);
    ap(Math::atan2(c::<T>(0.5), c::<T>(1.5)), 0.3217505544);
    ap(Math::atan2(c::<T>(1.0), c::<T>(2.5)), 0.3805063771);
    ap(Math::atan2(c::<T>(1.5), c::<T>(1.0)), 0.9827937232);
    ap(Math::atan2(c::<T>(450.0), c::<T>(1.0)), 1.5685741082);
}

// @godot-test: [Math] sinc/sincn/atan2
#[test]
fn cpp_doctest_sinc_sincn_atan2() {
    sinc_sincn_atan2_case::<f32>();
    sinc_sincn_atan2_case::<f64>();
}

fn pow_log_log2_exp_sqrt_case<T: TT>() {
    ap(Math::pow(c::<T>(-0.1), c::<T>(2.0)), 0.01);
    ap(Math::pow(c::<T>(0.1), c::<T>(2.5)), 0.0031622777);
    ap(Math::pow(c::<T>(0.5), c::<T>(0.5)), 0.7071067812);
    ap(Math::pow(c::<T>(1.0), c::<T>(1.0)), 1.0);
    ap(Math::pow(c::<T>(1.5), c::<T>(-1.0)), 0.6666666667);
    ap(Math::pow(c::<T>(450.0), c::<T>(-2.0)), 0.0000049383);
    ap(Math::pow(c::<T>(450.0), c::<T>(0.0)), 1.0);

    assert!(Math::is_nan(Math::log(c::<T>(-0.1))));
    ap(Math::log(c::<T>(0.1)), -2.302585093);
    ap(Math::log(c::<T>(0.5)), -0.6931471806);
    ap(Math::log(c::<T>(1.0)), 0.0);
    ap(Math::log(c::<T>(1.5)), 0.4054651081);
    ap(Math::log(c::<T>(450.0)), 6.1092475828);

    assert!(Math::is_nan(Math::log2(c::<T>(-0.1))));
    ap(Math::log2(c::<T>(0.1)), -3.3219280949);
    ap(Math::log2(c::<T>(0.5)), -1.0);
    ap(Math::log2(c::<T>(1.0)), 0.0);
    ap(Math::log2(c::<T>(1.5)), 0.5849625007);
    ap(Math::log2(c::<T>(450.0)), 8.8137811912);

    ap(Math::exp(c::<T>(-0.1)), 0.904837418);
    ap(Math::exp(c::<T>(0.1)), 1.1051709181);
    ap(Math::exp(c::<T>(0.5)), 1.6487212707);
    ap(Math::exp(c::<T>(1.0)), 2.7182818285);
    ap(Math::exp(c::<T>(1.5)), 4.4816890703);

    assert!(Math::is_nan(Math::sqrt(c::<T>(-0.1))));
    ap(Math::sqrt(c::<T>(0.1)), 0.316228);
    ap(Math::sqrt(c::<T>(0.5)), 0.707107);
    ap(Math::sqrt(c::<T>(1.0)), 1.0);
    ap(Math::sqrt(c::<T>(1.5)), 1.224745);
}

// @godot-test: [Math] pow/log/log2/exp/sqrt
#[test]
fn cpp_doctest_pow_log_log2_exp_sqrt() {
    pow_log_log2_exp_sqrt_case::<f32>();
    pow_log_log2_exp_sqrt_case::<f64>();
}

fn is_nan_is_inf_is_finite_case<T: TT>() {
    assert!(!Math::is_nan(c::<T>(0.0)));
    assert!(!Math::is_nan(c::<T>(CMP_EPSILON)));
    assert!(!Math::is_nan(c::<T>(Math::INF)));
    assert!(!Math::is_nan(c::<T>(-Math::INF)));
    assert!(Math::is_nan(c::<T>(Math::NaN)));

    assert!(!Math::is_inf(c::<T>(0.0)));
    assert!(!Math::is_inf(c::<T>(CMP_EPSILON)));
    assert!(Math::is_inf(c::<T>(Math::INF)));
    assert!(Math::is_inf(c::<T>(-Math::INF)));
    assert!(!Math::is_inf(c::<T>(Math::NaN)));

    assert!(Math::is_finite(c::<T>(0.0)));
    assert!(Math::is_finite(c::<T>(CMP_EPSILON)));
    assert!(!Math::is_finite(c::<T>(Math::INF)));
    assert!(!Math::is_finite(c::<T>(-Math::INF)));
    assert!(!Math::is_finite(c::<T>(Math::NaN)));
}

// @godot-test: [Math] is_nan/is_inf/is_finite
#[test]
fn cpp_doctest_is_nan_is_inf_is_finite() {
    is_nan_is_inf_is_finite_case::<f32>();
    is_nan_is_inf_is_finite_case::<f64>();
}

fn linear_to_db_case<T: TT>() {
    ap(Math::linear_to_db(c::<T>(1.0)), 0.0);
    ap(Math::linear_to_db(c::<T>(20.0)), 26.0206);
    assert!(Math::is_inf(Math::linear_to_db(c::<T>(0.0))));
    assert!(Math::is_nan(Math::linear_to_db(c::<T>(-20.0))));
}

// @godot-test: [Math] linear_to_db
#[test]
fn cpp_doctest_linear_to_db() {
    linear_to_db_case::<f32>();
    linear_to_db_case::<f64>();
}

fn db_to_linear_case<T: TT>() {
    ap(Math::db_to_linear(c::<T>(0.0)), 1.0);
    ap(Math::db_to_linear(c::<T>(1.0)), 1.122018);
    ap(Math::db_to_linear(c::<T>(20.0)), 10.0);
    ap(Math::db_to_linear(c::<T>(-20.0)), 0.1);
}

// @godot-test: [Math] db_to_linear
#[test]
fn cpp_doctest_db_to_linear() {
    db_to_linear_case::<f32>();
    db_to_linear_case::<f64>();
}

/// `Math::step_decimals((T)v)`: there is only a `double` overload, so a `float` argument is
/// widened.
fn step_decimals_of<T: TT>(v: f64) -> i32 {
    Math::step_decimals(c::<T>(v).f())
}

fn step_decimals_case<T: TT>() {
    assert_eq!(step_decimals_of::<T>(-0.5), 1);
    assert_eq!(step_decimals_of::<T>(0.0), 0);
    assert_eq!(step_decimals_of::<T>(1.0), 0);
    assert_eq!(step_decimals_of::<T>(0.1), 1);
    assert_eq!(step_decimals_of::<T>(0.01), 2);
    assert_eq!(step_decimals_of::<T>(0.001), 3);
    assert_eq!(step_decimals_of::<T>(0.0001), 4);
    assert_eq!(step_decimals_of::<T>(0.00001), 5);
    assert_eq!(step_decimals_of::<T>(0.000001), 6);
    assert_eq!(step_decimals_of::<T>(0.0000001), 7);
    assert_eq!(step_decimals_of::<T>(0.00000001), 8);
    assert_eq!(step_decimals_of::<T>(0.000000001), 9);
    // Too many decimals to handle.
    assert_eq!(step_decimals_of::<T>(0.0000000001), 0);
}

// @godot-test: [Math] step_decimals
#[test]
fn cpp_doctest_step_decimals() {
    step_decimals_case::<f32>();
    step_decimals_case::<f64>();
}

/// `Math::range_step_decimals((T)v)` (a `double` overload only).
fn range_step_decimals_of<T: TT>(v: f64) -> i32 {
    Math::range_step_decimals(c::<T>(v).f())
}

fn range_step_decimals_case<T: TT>() {
    assert_eq!(range_step_decimals_of::<T>(0.000000001), 9);
    // Too many decimals to handle.
    assert_eq!(range_step_decimals_of::<T>(0.0000000001), 0);
    // Should be treated as a step of 0 for use by the editor.
    assert_eq!(range_step_decimals_of::<T>(0.0), 16);
    assert_eq!(range_step_decimals_of::<T>(-0.5), 16);
}

// @godot-test: [Math] range_step_decimals
#[test]
fn cpp_doctest_range_step_decimals() {
    range_step_decimals_case::<f32>();
    range_step_decimals_case::<f64>();
}

fn is_equal_approx_case<T: TT>() {
    let eps = c::<T>(CMP_EPSILON);
    assert!(Math::is_equal_approx(c::<T>(2.0), c::<T>(2.0)));
    assert!(Math::is_equal_approx(c::<T>(2.0), c::<T>(2.0) + eps));
    assert!(!Math::is_equal_approx(c::<T>(2.0), c::<T>(2.0) + eps + eps));

    assert!(Math::is_equal_approx(c::<T>(-2.0), c::<T>(-2.0)));
    assert!(Math::is_equal_approx(c::<T>(-2.0), c::<T>(-2.0) - eps));
    assert!(!Math::is_equal_approx(
        c::<T>(-2.0),
        c::<T>(-2.0) - eps - eps
    ));
}

// @godot-test: [Math] is_equal_approx
#[test]
fn cpp_doctest_is_equal_approx() {
    is_equal_approx_case::<f32>();
    is_equal_approx_case::<f64>();
}

fn is_zero_approx_case<T: TT>() {
    // `(T)CMP_EPSILON / 2`: the `int` 2 converts to `T`.
    let eps = c::<T>(CMP_EPSILON);
    let half = eps / c::<T>(2.0);
    assert!(Math::is_zero_approx(c::<T>(0.0)));
    assert!(Math::is_zero_approx(c::<T>(0.0) + half));
    assert!(!Math::is_zero_approx(c::<T>(0.0) + eps));

    assert!(Math::is_zero_approx(c::<T>(-0.0)));
    assert!(Math::is_zero_approx(c::<T>(-0.0) - half));
    assert!(!Math::is_zero_approx(c::<T>(-0.0) - c::<T>(-CMP_EPSILON)));
}

// @godot-test: [Math] is_zero_approx
#[test]
fn cpp_doctest_is_zero_approx() {
    is_zero_approx_case::<f32>();
    is_zero_approx_case::<f64>();
}

/// `static_assert(Math::is_equal_approx(x, (T)v))`.
#[track_caller]
fn eq_approx<T: TT>(x: T, v: f64) {
    assert!(
        Math::is_equal_approx(x, c::<T>(v)),
        "Math::is_equal_approx({x:?}, (T){v:?})"
    );
}

fn lerp_case<T: TT>() {
    let (two, five) = (c::<T>(2.0), c::<T>(5.0));
    eq_approx(Math::lerp(two, five, c::<T>(-0.1)), 1.7);
    eq_approx(Math::lerp(two, five, c::<T>(0.0)), 2.0);
    eq_approx(Math::lerp(two, five, c::<T>(0.1)), 2.3);
    eq_approx(Math::lerp(two, five, c::<T>(1.0)), 5.0);
    eq_approx(Math::lerp(two, five, c::<T>(2.0)), 8.0);

    let (mtwo, mfive) = (c::<T>(-2.0), c::<T>(-5.0));
    eq_approx(Math::lerp(mtwo, mfive, c::<T>(-0.1)), -1.7);
    eq_approx(Math::lerp(mtwo, mfive, c::<T>(0.0)), -2.0);
    eq_approx(Math::lerp(mtwo, mfive, c::<T>(0.1)), -2.3);
    eq_approx(Math::lerp(mtwo, mfive, c::<T>(1.0)), -5.0);
    eq_approx(Math::lerp(mtwo, mfive, c::<T>(2.0)), -8.0);
}

// @godot-test: [Math] lerp
#[test]
fn cpp_doctest_lerp() {
    lerp_case::<f32>();
    lerp_case::<f64>();
}

fn inverse_lerp_case<T: TT>() {
    let (two, five) = (c::<T>(2.0), c::<T>(5.0));
    eq_approx(Math::inverse_lerp(two, five, c::<T>(1.7)), -0.1);
    eq_approx(Math::inverse_lerp(two, five, c::<T>(2.0)), 0.0);
    eq_approx(Math::inverse_lerp(two, five, c::<T>(2.3)), 0.1);
    eq_approx(Math::inverse_lerp(two, five, c::<T>(5.0)), 1.0);
    eq_approx(Math::inverse_lerp(two, five, c::<T>(8.0)), 2.0);

    let (mtwo, mfive) = (c::<T>(-2.0), c::<T>(-5.0));
    eq_approx(Math::inverse_lerp(mtwo, mfive, c::<T>(-1.7)), -0.1);
    eq_approx(Math::inverse_lerp(mtwo, mfive, c::<T>(-2.0)), 0.0);
    eq_approx(Math::inverse_lerp(mtwo, mfive, c::<T>(-2.3)), 0.1);
    eq_approx(Math::inverse_lerp(mtwo, mfive, c::<T>(-5.0)), 1.0);
    eq_approx(Math::inverse_lerp(mtwo, mfive, c::<T>(-8.0)), 2.0);
}

// @godot-test: [Math] inverse_lerp
#[test]
fn cpp_doctest_inverse_lerp() {
    inverse_lerp_case::<f32>();
    inverse_lerp_case::<f64>();
}

fn remap_case<T: TT>() {
    let r = |v: f64, istart: f64, istop: f64, ostart: f64, ostop: f64| {
        Math::remap(
            c::<T>(v),
            c::<T>(istart),
            c::<T>(istop),
            c::<T>(ostart),
            c::<T>(ostop),
        )
    };
    eq_approx(r(50.0, 100.0, 200.0, 0.0, 1000.0), -500.0);
    eq_approx(r(100.0, 100.0, 200.0, 0.0, 1000.0), 0.0);
    eq_approx(r(200.0, 100.0, 200.0, 0.0, 1000.0), 1000.0);
    eq_approx(r(250.0, 100.0, 200.0, 0.0, 1000.0), 1500.0);

    eq_approx(r(-50.0, -100.0, -200.0, 0.0, 1000.0), -500.0);
    eq_approx(r(-100.0, -100.0, -200.0, 0.0, 1000.0), 0.0);
    eq_approx(r(-200.0, -100.0, -200.0, 0.0, 1000.0), 1000.0);
    eq_approx(r(-250.0, -100.0, -200.0, 0.0, 1000.0), 1500.0);

    eq_approx(r(-50.0, -100.0, -200.0, 0.0, -1000.0), 500.0);
    eq_approx(r(-100.0, -100.0, -200.0, 0.0, -1000.0), 0.0);
    eq_approx(r(-200.0, -100.0, -200.0, 0.0, -1000.0), -1000.0);
    eq_approx(r(-250.0, -100.0, -200.0, 0.0, -1000.0), -1500.0);

    // Note: undefined behavior can happen when `p_istart == p_istop`. We don't bother
    // testing this as it will vary between hardware and compilers properly implementing
    // IEEE 754.
}

// @godot-test: [Math] remap
#[test]
fn cpp_doctest_remap() {
    remap_case::<f32>();
    remap_case::<f64>();
}

fn angle_difference_case<T: TT>() {
    // Loops around, should return 0.0.
    ap(Math::angle_difference(c::<T>(0.0), c::<T>(Math::TAU)), 0.0);
    ap(
        Math::angle_difference(c::<T>(Math::PI), c::<T>(-Math::PI)),
        0.0,
    );
    ap(
        Math::angle_difference(c::<T>(0.0), c::<T>(Math::TAU) * c::<T>(4.0)),
        0.0,
    );

    // Rotation is clockwise, so it should return -PI.
    ap(
        Math::angle_difference(c::<T>(0.0), c::<T>(Math::PI)),
        -Math::PI,
    );
    ap(
        Math::angle_difference(c::<T>(0.0), c::<T>(-Math::PI)),
        Math::PI,
    );
    ap(
        Math::angle_difference(c::<T>(Math::PI), c::<T>(0.0)),
        Math::PI,
    );
    ap(
        Math::angle_difference(c::<T>(-Math::PI), c::<T>(0.0)),
        -Math::PI,
    );

    ap(Math::angle_difference(c::<T>(0.0), c::<T>(3.0)), 3.0);
    ap(Math::angle_difference(c::<T>(1.0), c::<T>(-2.0)), -3.0);
    ap(Math::angle_difference(c::<T>(-1.0), c::<T>(2.0)), 3.0);
    ap(Math::angle_difference(c::<T>(-2.0), c::<T>(-4.5)), -2.5);
    ap(Math::angle_difference(c::<T>(100.0), c::<T>(102.5)), 2.5);
}

// @godot-test: [Math] angle_difference
#[test]
fn cpp_doctest_angle_difference() {
    angle_difference_case::<f32>();
    angle_difference_case::<f64>();
}

/// `(T)v` widened to `double`: `(T)v * Math::TAU` is a `double` expression.
fn tw<T: TT>(v: f64) -> f64 {
    c::<T>(v).f()
}

fn lerp_angle_case<T: TT>() {
    // `(T)x * Math::TAU` is a `double`: the `double` overload runs for both types.
    let tau = Math::TAU;
    // Counter-clockwise rotation.
    check_approx(
        Math::lerp_angle(tw::<T>(0.24) * tau, 0.75 * tau, 0.5),
        tw::<T>(-0.005) * tau,
    );
    // Counter-clockwise rotation.
    check_approx(
        Math::lerp_angle(tw::<T>(0.25) * tau, 0.75 * tau, 0.5),
        tw::<T>(0.0),
    );
    // Clockwise rotation.
    check_approx(
        Math::lerp_angle(tw::<T>(0.26) * tau, 0.75 * tau, 0.5),
        tw::<T>(0.505) * tau,
    );

    check_approx(
        Math::lerp_angle(tw::<T>(-0.25) * tau, 1.25 * tau, 0.5),
        tw::<T>(-0.5) * tau,
    );
    check_approx(
        Math::lerp_angle(tw::<T>(0.72) * tau, 1.44 * tau, 0.96),
        tw::<T>(0.4512) * tau,
    );
    check_approx(
        Math::lerp_angle(tw::<T>(0.72) * tau, 1.44 * tau, 1.04),
        tw::<T>(0.4288) * tau,
    );

    // Initial and final angles are effectively identical, so the value returned
    // should always be the same regardless of the `weight` parameter.
    for weight in [-1.0, 0.0, 0.5, 1.0, 500.0] {
        check_approx(
            Math::lerp_angle(tw::<T>(-4.0) * tau, 4.0 * tau, weight),
            tw::<T>(-4.0) * tau,
        );
    }
}

// @godot-test: [Math] lerp_angle
#[test]
fn cpp_doctest_lerp_angle() {
    lerp_angle_case::<f32>();
    lerp_angle_case::<f64>();
}

fn move_toward_case<T: TT>() {
    // The arguments are `double` literals: the `double` overload runs for both types.
    check_approx(Math::move_toward(2.0, 5.0, -1.0), tw::<T>(1.0));
    check_approx(Math::move_toward(2.0, 5.0, 2.5), tw::<T>(4.5));
    check_approx(Math::move_toward(2.0, 5.0, 4.0), tw::<T>(5.0));
    check_approx(Math::move_toward(-2.0, -5.0, -1.0), tw::<T>(-1.0));
    check_approx(Math::move_toward(-2.0, -5.0, 2.5), tw::<T>(-4.5));
    check_approx(Math::move_toward(-2.0, -5.0, 4.0), tw::<T>(-5.0));
}

// @godot-test: [Math] move_toward
#[test]
fn cpp_doctest_move_toward() {
    move_toward_case::<f32>();
    move_toward_case::<f64>();
}

fn rotate_toward_case<T: TT>() {
    // Rotate toward.
    ap(
        Math::rotate_toward(c::<T>(0.0), c::<T>(Math::PI) * c::<T>(0.75), c::<T>(1.5)),
        1.5,
    );
    ap(
        Math::rotate_toward(c::<T>(-2.0), c::<T>(1.0), c::<T>(2.5)),
        0.5,
    );
    ap(
        Math::rotate_toward(c::<T>(-2.0), c::<T>(Math::PI), c::<T>(Math::PI)),
        -Math::PI,
    );
    ap(
        Math::rotate_toward(c::<T>(1.0), c::<T>(Math::PI), c::<T>(20.0)),
        Math::PI,
    );

    // Rotate away.
    ap(
        Math::rotate_toward(c::<T>(0.0), c::<T>(0.0), c::<T>(-1.5)),
        -1.5,
    );
    ap(
        Math::rotate_toward(c::<T>(0.0), c::<T>(0.0), c::<T>(-Math::PI)),
        -Math::PI,
    );
    ap(
        Math::rotate_toward(c::<T>(3.0), c::<T>(Math::PI), c::<T>(-Math::PI)),
        0.0,
    );
    ap(
        Math::rotate_toward(c::<T>(2.0), c::<T>(Math::PI), c::<T>(-1.5)),
        0.5,
    );
    ap(
        Math::rotate_toward(c::<T>(1.0), c::<T>(2.0), c::<T>(-0.5)),
        0.5,
    );
    ap(
        Math::rotate_toward(c::<T>(2.5), c::<T>(2.0), c::<T>(-0.5)),
        3.0,
    );
    ap(
        Math::rotate_toward(c::<T>(-1.0), c::<T>(1.0), c::<T>(-1.0)),
        -2.0,
    );
}

// @godot-test: [Math] rotate_toward
#[test]
fn cpp_doctest_rotate_toward() {
    rotate_toward_case::<f32>();
    rotate_toward_case::<f64>();
}

fn smoothstep_case<T: TT>() {
    ap(
        Math::smoothstep(c::<T>(0.0), c::<T>(2.0), c::<T>(-5.0)),
        0.0,
    );
    ap(
        Math::smoothstep(c::<T>(0.0), c::<T>(2.0), c::<T>(0.5)),
        0.15625,
    );
    ap(Math::smoothstep(c::<T>(0.0), c::<T>(2.0), c::<T>(1.0)), 0.5);
    ap(Math::smoothstep(c::<T>(0.0), c::<T>(2.0), c::<T>(2.0)), 1.0);
}

// @godot-test: [Math] smoothstep
#[test]
fn cpp_doctest_smoothstep() {
    smoothstep_case::<f32>();
    smoothstep_case::<f64>();
}

// @godot-test: [Math] ease
#[test]
fn cpp_doctest_ease() {
    check_approx(Math::ease(0.1, 1.0), 0.1);
    check_approx(Math::ease(0.1, 2.0), 0.01);
    check_approx(Math::ease(0.1, 0.5), 0.19);
    check_approx(Math::ease(0.1, 0.0), 0.0);
    check_approx(Math::ease(0.1, -0.5), 0.2236067977);
    check_approx(Math::ease(0.1, -1.0), 0.1);
    check_approx(Math::ease(0.1, -2.0), 0.02);

    check_approx(Math::ease(-1.0, 1.0), 0.0);
    check_approx(Math::ease(-1.0, 2.0), 0.0);
    check_approx(Math::ease(-1.0, 0.5), 0.0);
    check_approx(Math::ease(-1.0, 0.0), 0.0);
    check_approx(Math::ease(-1.0, -0.5), 0.0);
    check_approx(Math::ease(-1.0, -1.0), 0.0);
    check_approx(Math::ease(-1.0, -2.0), 0.0);
}

// @godot-test: [Math] snapped
#[test]
fn cpp_doctest_snapped() {
    check_approx(Math::snapped(0.5, 0.04), 0.52);
    check_approx(Math::snapped(-0.5, 0.04), -0.48);
    check_approx(Math::snapped(0.0, 0.04), 0.0);
    check_approx(Math::snapped(128_000.025, 0.04), 128_000.04);

    // `400` is an `int` converted to `double`.
    check_approx(Math::snapped(0.5, 400.0), 0.0);
    check_approx(Math::snapped(-0.5, 400.0), 0.0);
    check_approx(Math::snapped(0.0, 400.0), 0.0);
    check_approx(Math::snapped(128_000.025, 400.0), 128_000.0);

    check_approx(Math::snapped(0.5, 0.0), 0.5);
    check_approx(Math::snapped(-0.5, 0.0), -0.5);
    check_approx(Math::snapped(0.0, 0.0), 0.0);
    check_approx(Math::snapped(128_000.025, 0.0), 128_000.0);

    check_approx(Math::snapped(0.5, -1.0), 0.0);
    check_approx(Math::snapped(-0.5, -1.0), -1.0);
    check_approx(Math::snapped(0.0, -1.0), 0.0);
    check_approx(Math::snapped(128_000.025, -1.0), 128_000.0);
}

// @godot-test: [Math] larger_prime
#[test]
fn cpp_doctest_larger_prime() {
    use gd_core::core_globals::CoreGlobals;
    use std::sync::atomic::Ordering;
    assert_eq!(Math::larger_prime(0), 5);
    assert_eq!(Math::larger_prime(1), 5);
    assert_eq!(Math::larger_prime(2), 5);
    assert_eq!(Math::larger_prime(5), 13);
    assert_eq!(Math::larger_prime(500), 769);
    assert_eq!(Math::larger_prime(1_000_000), 1_572_869);
    assert_eq!(Math::larger_prime(1_000_000_000), 1_610_612_741);

    // The next prime is larger than `INT32_MAX` and is not present in the built-in prime
    // table.
    CoreGlobals::print_error_enabled.store(false, Ordering::Relaxed); // ERR_PRINT_OFF
    let r = Math::larger_prime(2_000_000_000);
    CoreGlobals::print_error_enabled.store(true, Ordering::Relaxed); // ERR_PRINT_ON
    assert_eq!(r, 0);
}

fn fmod_case<T: TT>() {
    ap(Math::fmod(c::<T>(-2.0), c::<T>(0.3)), -0.2);
    ap(Math::fmod(c::<T>(0.0), c::<T>(0.3)), 0.0);
    ap(Math::fmod(c::<T>(2.0), c::<T>(0.3)), 0.2);

    ap(Math::fmod(c::<T>(-2.0), c::<T>(-0.3)), -0.2);
    ap(Math::fmod(c::<T>(0.0), c::<T>(-0.3)), 0.0);
    ap(Math::fmod(c::<T>(2.0), c::<T>(-0.3)), 0.2);
}

// @godot-test: [Math] fmod
#[test]
fn cpp_doctest_fmod() {
    fmod_case::<f32>();
    fmod_case::<f64>();
}

fn fposmod_case<T: TT>() {
    ap(Math::fposmod(c::<T>(-2.0), c::<T>(0.3)), 0.1);
    ap(Math::fposmod(c::<T>(0.0), c::<T>(0.3)), 0.0);
    ap(Math::fposmod(c::<T>(2.0), c::<T>(0.3)), 0.2);

    ap(Math::fposmod(c::<T>(-2.0), c::<T>(-0.3)), -0.2);
    ap(Math::fposmod(c::<T>(0.0), c::<T>(-0.3)), 0.0);
    ap(Math::fposmod(c::<T>(2.0), c::<T>(-0.3)), -0.1);
}

// @godot-test: [Math] fposmod
#[test]
fn cpp_doctest_fposmod() {
    fposmod_case::<f32>();
    fposmod_case::<f64>();
}

fn fposmodp_case<T: TT>() {
    ap(Math::fposmodp(c::<T>(-2.0), c::<T>(0.3)), 0.1);
    ap(Math::fposmodp(c::<T>(0.0), c::<T>(0.3)), 0.0);
    ap(Math::fposmodp(c::<T>(2.0), c::<T>(0.3)), 0.2);

    ap(Math::fposmodp(c::<T>(-2.0), c::<T>(-0.3)), -0.5);
    ap(Math::fposmodp(c::<T>(0.0), c::<T>(-0.3)), 0.0);
    ap(Math::fposmodp(c::<T>(2.0), c::<T>(-0.3)), 0.2);
}

// @godot-test: [Math] fposmodp
#[test]
fn cpp_doctest_fposmodp() {
    fposmodp_case::<f32>();
    fposmodp_case::<f64>();
}

// @godot-test: [Math] posmod
#[test]
fn cpp_doctest_posmod() {
    assert_eq!(Math::posmod(-20, 3), 1);
    assert_eq!(Math::posmod(0, 3), 0);
    assert_eq!(Math::posmod(20, 3), 2);
    assert_eq!(Math::posmod(-20, -3), -2);
    assert_eq!(Math::posmod(0, -3), 0);
    assert_eq!(Math::posmod(20, -3), -1);
}

// @godot-test: [Math] wrapi
#[test]
fn cpp_doctest_wrapi() {
    // `static_assert`s in C++: `wrapi` is `constexpr` there and a `const fn` here.
    const W: [i64; 4] = [
        Math::wrapi(-30, -20, 160),
        Math::wrapi(30, -20, 160),
        Math::wrapi(300, -20, 160),
        Math::wrapi(300_000_000_000, -20, 160),
    ];
    assert_eq!(W, [150, 30, 120, 120]);
}

fn wrapf_case<T: TT>() {
    ap(
        Math::wrapf(c::<T>(-30.0), c::<T>(-20.0), c::<T>(160.0)),
        150.0,
    );
    ap(Math::wrapf(c::<T>(30.0), c::<T>(-2.0), c::<T>(160.0)), 30.0);
    ap(
        Math::wrapf(c::<T>(300.0), c::<T>(-20.0), c::<T>(160.0)),
        120.0,
    );

    // `double` literals: the `double` overload, for both types.
    check_approx(Math::wrapf(300_000_000_000.0, -20.0, 160.0), tw::<T>(120.0));
    // float's precision is too low for 300'000'000'000.0, so we reduce it by a factor of
    // 1000. (`(float)` arguments: the `float` overload, for both types.)
    check_approx(
        Math::wrapf(15_000_000.0f32, -20.0f32, 160.0f32) as f64,
        tw::<T>(60.0),
    );
}

// @godot-test: [Math] wrapf
#[test]
fn cpp_doctest_wrapf() {
    wrapf_case::<f32>();
    wrapf_case::<f64>();
}

fn fract_case<T: TT>() {
    ap(Math::fract(c::<T>(1.0)), 0.0);
    ap(Math::fract(c::<T>(77.8)), 0.8);
    ap(Math::fract(c::<T>(-10.1)), 0.9);
}

// @godot-test: [Math] fract
#[test]
fn cpp_doctest_fract() {
    fract_case::<f32>();
    fract_case::<f64>();
}

fn pingpong_case<T: TT>() {
    ap(Math::pingpong(c::<T>(0.0), c::<T>(0.0)), 0.0);
    ap(Math::pingpong(c::<T>(1.0), c::<T>(1.0)), 1.0);
    ap(Math::pingpong(c::<T>(0.5), c::<T>(2.0)), 0.5);
    ap(Math::pingpong(c::<T>(3.5), c::<T>(2.0)), 0.5);
    ap(Math::pingpong(c::<T>(11.5), c::<T>(2.0)), 0.5);
    ap(Math::pingpong(c::<T>(-2.5), c::<T>(2.0)), 1.5);
}

// @godot-test: [Math] pingpong
#[test]
fn cpp_doctest_pingpong() {
    pingpong_case::<f32>();
    pingpong_case::<f64>();
}

fn deg_to_rad_rad_to_deg_case<T: TT>() {
    eq_approx(Math::deg_to_rad(c::<T>(180.0)), Math::PI);
    eq_approx(Math::deg_to_rad(c::<T>(-27.0)), -0.471239);

    eq_approx(Math::rad_to_deg(c::<T>(Math::PI)), 180.0);
    eq_approx(Math::rad_to_deg(c::<T>(-1.5)), -85.94366927);
}

// @godot-test: [Math] deg_to_rad/rad_to_deg
#[test]
fn cpp_doctest_deg_to_rad_rad_to_deg() {
    deg_to_rad_rad_to_deg_case::<f32>();
    deg_to_rad_rad_to_deg_case::<f64>();
}

fn cubic_interpolate_case<T: TT>() {
    let ci = |from: f64, to: f64, pre: f64, post: f64, weight: f64| {
        Math::cubic_interpolate(
            c::<T>(from),
            c::<T>(to),
            c::<T>(pre),
            c::<T>(post),
            c::<T>(weight),
        )
    };
    eq_approx(ci(0.2, 0.8, 0.0, 1.0, 0.0), 0.2);
    eq_approx(ci(0.2, 0.8, 0.0, 1.0, 0.25), 0.33125);
    eq_approx(ci(0.2, 0.8, 0.0, 1.0, 0.5), 0.5);
    eq_approx(ci(0.2, 0.8, 0.0, 1.0, 0.75), 0.66875);
    eq_approx(ci(0.2, 0.8, 0.0, 1.0, 1.0), 0.8);

    eq_approx(ci(20.2, 30.1, -100.0, 32.0, -50.0), -6662732.3);
    eq_approx(ci(20.2, 30.1, -100.0, 32.0, -5.0), -9356.3);
    eq_approx(ci(20.2, 30.1, -100.0, 32.0, 0.0), 20.2);
    eq_approx(ci(20.2, 30.1, -100.0, 32.0, 1.0), 30.1);
    eq_approx(ci(20.2, 30.1, -100.0, 32.0, 4.0), 1853.2);
}

// @godot-test: [Math] cubic_interpolate
#[test]
fn cpp_doctest_cubic_interpolate() {
    cubic_interpolate_case::<f32>();
    cubic_interpolate_case::<f64>();
}

/// `(T)(Math::PI * (k / 6.0))`: the product is a `double`, then cast to `T`.
fn pi_sixths<T: TT>(k: f64) -> T {
    c::<T>(Math::PI * (k / 6.0))
}

fn cubic_interpolate_angle_case<T: TT>() {
    let cia = |weight: f64| {
        Math::cubic_interpolate_angle(
            pi_sixths::<T>(1.0),
            pi_sixths::<T>(5.0),
            c::<T>(0.0),
            c::<T>(Math::PI),
            c::<T>(weight),
        )
        .f()
    };
    // `(T)Math::PI * (1.0 / 6.0)` and `(T)Math::PI / 2.0` are `double` expressions.
    check_approx(cia(0.0), tw::<T>(Math::PI) * (1.0 / 6.0));
    check_approx(cia(0.25), tw::<T>(0.973566));
    check_approx(cia(0.5), tw::<T>(Math::PI) / 2.0);
    check_approx(cia(0.75), tw::<T>(2.16803));
    check_approx(cia(1.0), tw::<T>(Math::PI) * (5.0 / 6.0));
}

// @godot-test: [Math] cubic_interpolate_angle
#[test]
fn cpp_doctest_cubic_interpolate_angle() {
    cubic_interpolate_angle_case::<f32>();
    cubic_interpolate_angle_case::<f64>();
}

fn cubic_interpolate_in_time_case<T: TT>() {
    let cit = |weight: f64| {
        Math::cubic_interpolate_in_time(
            c::<T>(0.2),
            c::<T>(0.8),
            c::<T>(0.0),
            c::<T>(1.0),
            c::<T>(weight),
            c::<T>(0.5),
            c::<T>(0.0),
            c::<T>(1.0),
        )
    };
    eq_approx(cit(0.0), 0.0);
    eq_approx(cit(0.25), 0.1625);
    eq_approx(cit(0.5), 0.4);
    eq_approx(cit(0.75), 0.6375);
    eq_approx(cit(1.0), 0.8);
}

// @godot-test: [Math] cubic_interpolate_in_time
#[test]
fn cpp_doctest_cubic_interpolate_in_time() {
    cubic_interpolate_in_time_case::<f32>();
    cubic_interpolate_in_time_case::<f64>();
}

fn cubic_interpolate_angle_in_time_case<T: TT>() {
    let ciat = |weight: f64| {
        Math::cubic_interpolate_angle_in_time(
            pi_sixths::<T>(1.0),
            pi_sixths::<T>(5.0),
            c::<T>(0.0),
            c::<T>(Math::PI),
            c::<T>(weight),
            c::<T>(0.5),
            c::<T>(0.0),
            c::<T>(1.0),
        )
        .f()
    };
    check_approx(ciat(0.0), tw::<T>(0.0));
    check_approx(ciat(0.25), tw::<T>(0.494964));
    check_approx(ciat(0.5), tw::<T>(1.27627));
    check_approx(ciat(0.75), tw::<T>(2.07394));
    // `(T)Math::PI * (5.0 / 6.0)` is a `double` expression.
    check_approx(ciat(1.0), tw::<T>(Math::PI) * (5.0 / 6.0));
}

// @godot-test: [Math] cubic_interpolate_angle_in_time
#[test]
fn cpp_doctest_cubic_interpolate_angle_in_time() {
    cubic_interpolate_angle_in_time_case::<f32>();
    cubic_interpolate_angle_in_time_case::<f64>();
}

fn bezier_interpolate_case<T: TT>() {
    let bi = |t: f64| {
        Math::bezier_interpolate(
            c::<T>(0.0),
            c::<T>(0.2),
            c::<T>(0.8),
            c::<T>(1.0),
            c::<T>(t),
        )
    };
    eq_approx(bi(0.0), 0.0);
    eq_approx(bi(0.25), 0.2125);
    eq_approx(bi(0.5), 0.5);
    eq_approx(bi(0.75), 0.7875);
    eq_approx(bi(1.0), 1.0);
}

// @godot-test: [Math] bezier_interpolate
#[test]
fn cpp_doctest_bezier_interpolate() {
    bezier_interpolate_case::<f32>();
    bezier_interpolate_case::<f64>();
}

// @godot-test: [Math] division_no_overflow/modulo_no_overflow
#[test]
fn cpp_doctest_division_no_overflow_modulo_no_overflow() {
    // `INT_MIN / -1` overflows the quotient. That is undefined behavior, and on x86
    // it traps at the hardware level rather than wrapping.
    assert_eq!(Math::division_no_overflow(i32::MIN, -1), i32::MIN);
    assert_eq!(Math::division_no_overflow(i64::MIN, -1i64), i64::MIN);
    assert_eq!(Math::modulo_no_overflow(i32::MIN, -1), 0);
    assert_eq!(Math::modulo_no_overflow(i64::MIN, -1i64), 0);

    // Everything else must behave exactly like the built-in operators.
    assert_eq!(Math::division_no_overflow(10, -1), -10);
    assert_eq!(Math::division_no_overflow(-10, -1), 10);
    assert_eq!(Math::division_no_overflow(7, 2), 3);
    assert_eq!(Math::division_no_overflow(-7, 2), -3);
    assert_eq!(Math::modulo_no_overflow(10, -1), 0);
    assert_eq!(Math::modulo_no_overflow(7, 2), 1);
    assert_eq!(Math::modulo_no_overflow(-7, 2), -1);

    // Non-constant operands take the runtime path rather than being folded.
    let num: i64 = std::hint::black_box(i64::MIN);
    let den: i64 = std::hint::black_box(-1);
    assert_eq!(Math::division_no_overflow(num, den), i64::MIN);
    assert_eq!(Math::modulo_no_overflow(num, den), 0);
}

// ------------------------------------------- random numbers (`static RandomPCG default_rand`) ---

/// Goldens `rng_initial`, `rng_seeded` and `rand_from_seed`, from the oracle variant
/// port/oracle/standalone/core__math__math_funcs.rng.cpp (math_funcs.cpp, random_pcg.cpp and
/// pcg.cpp compiled unchanged). `default_rand` is global: this is the only test of this
/// binary that uses it, and it checks the initial sequence first, like the oracle.
#[test]
fn random_numbers_match_cpp() {
    use gd_parity::as_u64;
    let list = |case: &str| as_list(&golden(UNIT, case)["value"]).clone();

    // The initial generator (DEFAULT_SEED, DEFAULT_INC).
    let exp: Vec<u64> = list("rng_initial").iter().map(as_u64).collect();
    assert_eq!(exp.len(), 8);
    let got: Vec<u64> = (0..8).map(|_| Math::rand() as u64).collect();
    assert_eq!(got, exp, "initial default_rand");

    let seeded = list("rng_seeded");
    assert_eq!(seeded.len(), 3);
    for (row, s) in seeded.iter().zip([0u64, 42, u64::MAX]) {
        let r = as_list(row);
        assert_eq!(as_u64(&r[0]), s);
        let n = |i: usize, len: usize| {
            let v = as_list(&r[i]).clone();
            assert_eq!(v.len(), len, "seed {s}: list {i}");
            v
        };

        Math::seed(s);
        let got: Vec<u64> = (0..8).map(|_| Math::rand() as u64).collect();
        let exp: Vec<u64> = n(1, 8).iter().map(as_u64).collect();
        assert_eq!(got, exp, "seed {s}: rand");

        Math::seed(s);
        for (k, e) in n(2, 8).iter().enumerate() {
            assert_eq!(
                Math::randd().to_bits(),
                as_float(e).to_bits(),
                "seed {s}: randd #{k}"
            );
        }

        Math::seed(s);
        for (k, e) in n(3, 8).iter().enumerate() {
            assert_eq!(
                Math::randf().to_bits() as u64,
                as_u64(e),
                "seed {s}: randf #{k}"
            );
        }

        Math::seed(s);
        for (k, e) in n(4, 12).iter().enumerate() {
            let v = if k < 8 {
                Math::randfn(0.0, 1.0)
            } else {
                Math::randfn(5.0, 2.0)
            };
            assert_eq!(v.to_bits(), as_float(e).to_bits(), "seed {s}: randfn #{k}");
        }

        Math::seed(s);
        for (k, e) in n(5, 8).iter().enumerate() {
            let v = Math::random(-1.0, 1.0);
            assert_eq!(v.to_bits(), as_float(e).to_bits(), "seed {s}: random #{k}");
        }

        Math::seed(s);
        for (k, e) in n(6, 8).iter().enumerate() {
            let v = Math::random_f(-1.0, 1.0);
            assert_eq!(
                v.to_bits() as u64,
                as_u64(e),
                "seed {s}: random(float) #{k}"
            );
        }

        Math::seed(s);
        for (k, e) in n(7, 12).iter().enumerate() {
            let v = if k < 8 {
                Math::random_i(-5, 5)
            } else {
                Math::random_i(i32::MIN, i32::MAX)
            };
            assert_eq!(v as i64, as_int(e), "seed {s}: random(int) #{k}");
        }
    }

    let rows = list("rand_from_seed");
    assert_eq!(rows.len(), 5);
    for row in &rows {
        let r = as_list(row);
        let mut v = as_u64(&r[0]);
        let pairs = as_list(&r[1]);
        assert_eq!(pairs.len(), 3);
        for p in pairs {
            let p = as_list(p);
            let x = Math::rand_from_seed(&mut v);
            assert_eq!((x as u64, v), (as_u64(&p[0]), as_u64(&p[1])));
        }
    }
}
