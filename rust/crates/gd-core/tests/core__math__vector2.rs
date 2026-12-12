//! Parity tests for unit core/math/vector2.
//!
//! Goldens: port/golden/core__math__vector2/, from the standalone C++ oracles
//! port/oracle/standalone/core__math__vector2{,.double,.release,.release_double,.dev}.cpp
//! (cases in core__math__vector2_cases.h). Inputs are regenerated bit for bit by
//! `gd_parity::stream`; each stream golden holds [token count, FNV-1a 64 of the whole stream,
//! first tokens]. A NaN produced by arithmetic is compared by class only (ADR-0017); the
//! cases that only copy or select values (`abs`, `min`, `clamp`, `neg`…) compare NaN bits.
//! Every case runs in the precision of the build (`*_f32`, or `*_f64` with `--features
//! double-precision`); without `debug-features` (no MATH_CHECKS) the cases where normalize
//! warns use the `release_*` goldens; `dev_*`: `--features dev`.
//!
//! The doctest TEST_CASEs of tests/core/math/test_vector2.cpp are the `cpp_doctest_*` tests
//! at the end of this file (`// @godot-test:`).
// @godot-unit: core/math/vector2

use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::math::Math;
use gd_core::math::math_defs::{MATH_CHECKS, real_t};
use gd_core::math::vector2::{Vector2, Vector2_Axis};
use gd_core::math::vector2i::Vector2i;
use gd_core::string::ustring::String as GString;
use gd_core::templates::hashfuncs::{HashMapComparatorDefault, HashMapHasherDefault};
use gd_core::typedefs::is_zero_constructible;
use gd_parity::stream::{
    I32, I64, Out, StreamReal, edge, pool_d, pool_f, real_tuples, rnd_real, tuples,
};
use gd_parity::{Value, as_bool, as_int, as_list, as_string, as_u64, check_approx, golden};
use std::sync::Mutex;

const UNIT: &str = "core/math/vector2";
const CHILD_ENV: &str = "GD_VECTOR2_CHILD";

/// Suffix of the goldens: the precision of the build.
const REAL: &str = if cfg!(feature = "double-precision") {
    "_f64"
} else {
    "_f32"
};
/// Prefix of the goldens of the cases where normalize warns (MATH_CHECKS).
const WARN: &str = if cfg!(feature = "debug-features") {
    ""
} else {
    "release_"
};

// --- errors -------------------------------------------------------------------------------

static ERRORS: Mutex<Vec<(std::thread::ThreadId, String)>> = Mutex::new(Vec::new());

#[allow(clippy::too_many_arguments)]
fn handler(
    _ud: *mut std::ffi::c_void,
    function: &str,
    _file: &str,
    _line: i32,
    error: &str,
    message: &str,
    ed: bool,
    t: ErrorHandlerType,
) {
    let rec = format!("{function}|{error}|{message}|{ed}|{}", t as i64);
    if std::env::var_os(CHILD_ENV).is_some() {
        use std::io::Write;
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "REC {}", rec.replace('\n', "\\n"));
        let _ = o.flush();
    }
    ERRORS
        .lock()
        .unwrap()
        .push((std::thread::current().id(), rec));
}

fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        CoreGlobals::print_ready.store(true, std::sync::atomic::Ordering::Relaxed);
        let h = Box::leak(Box::new(ErrorHandlerList {
            errfunc: Some(handler),
            ..Default::default()
        }));
        // SAFETY: the handler entry is leaked, so it outlives its registration.
        unsafe { add_error_handler(h) };
    });
}

/// This thread's errors since the last call.
fn take_errors() -> Vec<String> {
    let me = std::thread::current().id();
    let mut log = ERRORS.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = log.drain(..).partition(|(t, _)| *t == me);
    *log = rest;
    mine.into_iter().map(|(_, e)| e).collect()
}

/// `[function, error, message, editor_notify, type]` records of a golden.
fn recs_of(v: &Value) -> Vec<String> {
    as_list(v)
        .iter()
        .map(|c| {
            let c = as_list(c);
            format!(
                "{}|{}|{}|{}|{}",
                as_string(&c[0]),
                as_string(&c[1]),
                as_string(&c[2]),
                as_bool(&c[3]),
                as_int(&c[4])
            )
        })
        .collect()
}

// --- streams --------------------------------------------------------------------------------

fn put_v(o: &mut Out, v: Vector2) {
    o.put(v.x);
    o.put(v.y);
}

fn put_vi(o: &mut Out, v: Vector2i) {
    o.put(v.x);
    o.put(v.y);
}

/// `size()`, then every character of the buffer (its terminating 0 included).
fn put_str(o: &mut Out, s: &GString) {
    o.put(s.size());
    for &c in s.get_data_slice().iter().take(s.size().max(0) as usize) {
        o.put(c);
    }
}

/// `v2_case<N>`: one row per real_t tuple of `real_tuples::<real_t, N>()`.
fn v2_case<const N: usize>(name: &str, nan_class: bool, f: impl Fn(&mut Out, &[real_t; N])) {
    install();
    let _ = take_errors();
    let mut o = Out::new(UNIT);
    o.nan_class = nan_class;
    for a in real_tuples::<real_t, N>() {
        o.row(&a);
        f(&mut o, &a);
    }
    o.check(&format!("{name}{REAL}"), take_errors().len());
}

/// `v2_scalar_case`: vectors of the edge pool crossed with a scalar pool.
fn v2_scalar_case<S: Copy + std::fmt::Debug>(
    name: &str,
    scalars: &[S],
    f: impl Fn(&mut Out, S, Vector2),
) {
    install();
    let _ = take_errors();
    let mut o = Out::new(UNIT);
    for a in tuples::<real_t, 2>(&[], &edge::<real_t>(), 0, 0, rnd_real::<real_t>) {
        for &s in scalars {
            o.row(&(a, s));
            f(&mut o, s, Vector2::new(a[0], a[1]));
        }
    }
    o.check(&format!("{name}{REAL}"), take_errors().len());
}

fn v(a: &[real_t], i: usize) -> Vector2 {
    Vector2::new(a[i], a[i + 1])
}

const EXACT: bool = false;
const NAN_CLASS: bool = true;

#[test]
fn one_vector_cases_match_cpp() {
    v2_case::<2>("length", NAN_CLASS, |o, a| o.put(v(a, 0).length()));
    v2_case::<2>("length_squared", NAN_CLASS, |o, a| {
        o.put(v(a, 0).length_squared())
    });
    v2_case::<2>("is_normalized", NAN_CLASS, |o, a| {
        o.put(v(a, 0).is_normalized())
    });
    v2_case::<2>("inverse", NAN_CLASS, |o, a| put_v(o, v(a, 0).inverse()));
    v2_case::<2>("angle", NAN_CLASS, |o, a| o.put(v(a, 0).angle()));
    v2_case::<2>("abs", EXACT, |o, a| put_v(o, v(a, 0).abs()));
    v2_case::<2>("orthogonal", EXACT, |o, a| put_v(o, v(a, 0).orthogonal()));
    v2_case::<2>("neg", EXACT, |o, a| put_v(o, -v(a, 0)));
    v2_case::<2>("sign", EXACT, |o, a| put_v(o, v(a, 0).sign()));
    v2_case::<2>("floor", NAN_CLASS, |o, a| put_v(o, v(a, 0).floor()));
    v2_case::<2>("ceil", NAN_CLASS, |o, a| put_v(o, v(a, 0).ceil()));
    v2_case::<2>("round", NAN_CLASS, |o, a| put_v(o, v(a, 0).round()));
    v2_case::<2>("is_zero_approx", NAN_CLASS, |o, a| {
        o.put(v(a, 0).is_zero_approx())
    });
    v2_case::<2>("is_finite", NAN_CLASS, |o, a| o.put(v(a, 0).is_finite()));
    v2_case::<2>("axis_index", NAN_CLASS, |o, a| {
        let w = v(a, 0);
        o.put(w.min_axis_index().0 as i64);
        o.put(w.max_axis_index().0 as i64);
    });
    v2_case::<2>("aspect", NAN_CLASS, |o, a| o.put(v(a, 0).aspect()));
    v2_case::<2>("hash", NAN_CLASS, |o, a| o.put(v(a, 0).hash()));
    v2_case::<2>("hasher", NAN_CLASS, |o, a| {
        o.put(HashMapHasherDefault::hash(&v(a, 0)))
    });
    // Out of range and NaN: the value of the reference build (UB in C++, ADR-0016 §4).
    v2_case::<2>("to_vector2i", NAN_CLASS, |o, a| {
        put_vi(o, Vector2i::from(v(a, 0)))
    });
    v2_case::<2>("limit_length_default", NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).limit_length(1.0))
    });
    v2_case::<2>("index", EXACT, |o, a| {
        let mut w = v(a, 0);
        o.put(w[0]);
        o.put(w[1]);
        w[0] = a[1];
        w[1] = a[0];
        put_v(o, w);
        w[Vector2_Axis::AxisX] = a[0];
        put_v(o, w);
    });
    v2_case::<2>("width_height", EXACT, |o, a| {
        let mut w = v(a, 0);
        o.put(w.width());
        o.put(w.height());
        *w.width_mut() = a[1];
        *w.height_mut() = a[0];
        put_v(o, w);
    });
    v2_case::<2>("zero", EXACT, |o, a| {
        let mut w = v(a, 0);
        w.zero();
        put_v(o, w);
    });
    v2_case::<1>("from_angle", NAN_CLASS, |o, a| {
        put_v(o, Vector2::from_angle(a[0]))
    });
}

#[test]
fn warning_cases_match_cpp() {
    v2_case::<2>(&format!("{WARN}normalized"), NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).normalized())
    });
    v2_case::<2>(&format!("{WARN}normalize"), NAN_CLASS, |o, a| {
        let mut w = v(a, 0);
        w.normalize();
        put_v(o, w);
    });
    v2_case::<4>(&format!("{WARN}direction_to"), NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).direction_to(v(a, 2)))
    });

    // The MATH_CHECKS warning of normalize, also reached through normalized and
    // direction_to: [function, error, message, editor_notify, type] per call.
    install();
    let _ = take_errors();
    let nan = real_t::from_f64(f64::NAN);
    let inf = real_t::from_f64(f64::INFINITY);
    let mut w = Vector2::new(nan, 1.0);
    w.normalize();
    let _ = Vector2::new(1.0, inf).normalized();
    let _ = Vector2::new(0.0, 0.0).direction_to(Vector2::new(inf, 0.0));
    let _ = Vector2::new(0.0, 0.0).normalized(); // zero: no warning
    let g = golden(UNIT, &format!("{WARN}normalize_warning{REAL}"));
    assert_eq!(take_errors(), recs_of(&g["value"]));
}

#[test]
fn plane_cases_match_cpp() {
    // The MATH_CHECKS error of slide and reflect (bounce: -reflect) when the normal is not
    // normalized: Vector2() is returned, the message prints the normal.
    v2_case::<4>(&format!("{WARN}slide"), NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).slide(v(a, 2)))
    });
    v2_case::<4>(&format!("{WARN}reflect"), NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).reflect(v(a, 2)))
    });
    v2_case::<4>(&format!("{WARN}bounce"), NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).bounce(v(a, 2)))
    });

    install();
    let _ = take_errors();
    let nan = real_t::from_f64(f64::NAN);
    let inf = real_t::from_f64(f64::INFINITY);
    let p = vd(1.0, 2.0);
    let _ = p.slide(vd(3.0, 4.0));
    let _ = p.reflect(vd(0.5, -0.25));
    let _ = p.bounce(Vector2::new(nan, inf));
    let _ = p.slide(vd(-0.0, 1e-30));
    let _ = p.reflect(vd(1e30, -123.456));
    let _ = p.bounce(vd(0.1, 1.0 / 3.0));
    let _ = p.slide(vd(0.0, 1.0)); // normalized: no error
    let _ = p.reflect(vd(0.6, 0.8)); // normalized: no error
    let g = golden(UNIT, &format!("{WARN}plane_errors{REAL}"));
    assert_eq!(take_errors(), recs_of(&g["value"]));
}

#[test]
fn to_string_matches_cpp() {
    // operator String(): "(" + String::num_real(x, true) + ", " + String::num_real(y, true) + ")".
    v2_case::<2>("to_string", NAN_CLASS, |o, a| {
        put_str(o, &GString::from(v(a, 0)))
    });
}

#[test]
fn two_vector_cases_match_cpp() {
    v2_case::<4>("add", NAN_CLASS, |o, a| put_v(o, v(a, 0) + v(a, 2)));
    v2_case::<4>("sub", NAN_CLASS, |o, a| put_v(o, v(a, 0) - v(a, 2)));
    v2_case::<4>("mul", NAN_CLASS, |o, a| put_v(o, v(a, 0) * v(a, 2)));
    v2_case::<4>("div", NAN_CLASS, |o, a| put_v(o, v(a, 0) / v(a, 2)));
    v2_case::<4>("add_assign", NAN_CLASS, |o, a| {
        let mut w = v(a, 0);
        w += v(a, 2);
        put_v(o, w);
    });
    v2_case::<4>("sub_assign", NAN_CLASS, |o, a| {
        let mut w = v(a, 0);
        w -= v(a, 2);
        put_v(o, w);
    });
    v2_case::<4>("mul_assign_v", NAN_CLASS, |o, a| {
        let mut w = v(a, 0);
        w *= v(a, 2);
        put_v(o, w);
    });
    v2_case::<4>("div_assign_v", NAN_CLASS, |o, a| {
        let mut w = v(a, 0);
        w /= v(a, 2);
        put_v(o, w);
    });
    v2_case::<4>("eq_ne", NAN_CLASS, |o, a| {
        let (l, r) = (v(a, 0), v(a, 2));
        o.put(l == r);
        o.put(l != r);
    });
    v2_case::<4>("relational", NAN_CLASS, |o, a| {
        let (l, r) = (v(a, 0), v(a, 2));
        o.put(l < r);
        o.put(l > r);
        o.put(l <= r);
        o.put(l >= r);
    });
    v2_case::<4>("min", EXACT, |o, a| put_v(o, v(a, 0).min(v(a, 2))));
    v2_case::<4>("max", EXACT, |o, a| put_v(o, v(a, 0).max(v(a, 2))));
    v2_case::<4>("distance_to", NAN_CLASS, |o, a| {
        o.put(v(a, 0).distance_to(v(a, 2)))
    });
    v2_case::<4>("distance_squared_to", NAN_CLASS, |o, a| {
        o.put(v(a, 0).distance_squared_to(v(a, 2)))
    });
    v2_case::<4>("angle_to", NAN_CLASS, |o, a| {
        o.put(v(a, 0).angle_to(v(a, 2)))
    });
    v2_case::<4>("angle_to_point", NAN_CLASS, |o, a| {
        o.put(v(a, 0).angle_to_point(v(a, 2)))
    });
    v2_case::<4>("dot", NAN_CLASS, |o, a| o.put(v(a, 0).dot(v(a, 2))));
    v2_case::<4>("cross", NAN_CLASS, |o, a| o.put(v(a, 0).cross(v(a, 2))));
    v2_case::<4>("posmodv", NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).posmodv(v(a, 2)))
    });
    v2_case::<4>("project", NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).project(v(a, 2)))
    });
    v2_case::<4>("snapped", NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).snapped(v(a, 2)))
    });
    v2_case::<4>("is_equal_approx", NAN_CLASS, |o, a| {
        o.put(v(a, 0).is_equal_approx(v(a, 2)))
    });
    v2_case::<4>("is_same", NAN_CLASS, |o, a| o.put(v(a, 0).is_same(v(a, 2))));
    v2_case::<4>("comparator", NAN_CLASS, |o, a| {
        o.put(HashMapComparatorDefault::<Vector2>::compare(
            &v(a, 0),
            &v(a, 2),
        ))
    });
    v2_case::<4>("clampf", EXACT, |o, a| put_v(o, v(a, 0).clampf(a[2], a[3])));
}

#[test]
fn scalar_cases_match_cpp() {
    v2_case::<3>("mul_s", NAN_CLASS, |o, a| put_v(o, v(a, 0) * a[2]));
    v2_case::<3>("div_s", NAN_CLASS, |o, a| put_v(o, v(a, 0) / a[2]));
    v2_case::<3>("mul_assign_s", NAN_CLASS, |o, a| {
        let mut w = v(a, 0);
        w *= a[2];
        put_v(o, w);
    });
    v2_case::<3>("div_assign_s", NAN_CLASS, |o, a| {
        let mut w = v(a, 0);
        w /= a[2];
        put_v(o, w);
    });
    v2_case::<3>("minf", EXACT, |o, a| put_v(o, v(a, 0).minf(a[2])));
    v2_case::<3>("maxf", EXACT, |o, a| put_v(o, v(a, 0).maxf(a[2])));
    v2_case::<3>("posmod", NAN_CLASS, |o, a| put_v(o, v(a, 0).posmod(a[2])));
    v2_case::<3>("snappedf", NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).snappedf(a[2]))
    });
    v2_case::<3>("limit_length", NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).limit_length(a[2]))
    });
    v2_case::<3>("rotated", NAN_CLASS, |o, a| put_v(o, v(a, 0).rotated(a[2])));

    // scalar * vector: each overload converts its scalar to real_t.
    v2_scalar_case("smul_float", &pool_f(), |o, s, w| put_v(o, s * w));
    v2_scalar_case("smul_double", &pool_d(), |o, s, w| put_v(o, s * w));
    v2_scalar_case("smul_int32", &I32, |o, s, w| put_v(o, s * w));
    v2_scalar_case("smul_int64", &I64, |o, s, w| put_v(o, s * w));
}

#[test]
fn many_argument_cases_match_cpp() {
    v2_case::<5>("plane_project", NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).plane_project(a[2], v(a, 3)))
    });
    v2_case::<5>("move_toward", NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).move_toward(v(a, 2), a[4]))
    });
    v2_case::<5>("lerp", NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).lerp(v(a, 2), a[4]))
    });
    v2_case::<5>("slerp", NAN_CLASS, |o, a| {
        put_v(o, v(a, 0).slerp(v(a, 2), a[4]))
    });
    v2_case::<6>("clamp", EXACT, |o, a| {
        put_v(o, v(a, 0).clamp(v(a, 2), v(a, 4)))
    });
    v2_case::<9>("cubic_interpolate", NAN_CLASS, |o, a| {
        put_v(
            o,
            v(a, 0).cubic_interpolate(v(a, 2), v(a, 4), v(a, 6), a[8]),
        )
    });
    v2_case::<9>("bezier_interpolate", NAN_CLASS, |o, a| {
        put_v(
            o,
            v(a, 0).bezier_interpolate(v(a, 2), v(a, 4), v(a, 6), a[8]),
        )
    });
    v2_case::<9>("bezier_derivative", NAN_CLASS, |o, a| {
        put_v(
            o,
            v(a, 0).bezier_derivative(v(a, 2), v(a, 4), v(a, 6), a[8]),
        )
    });
    v2_case::<12>("cubic_interpolate_in_time", NAN_CLASS, |o, a| {
        put_v(
            o,
            v(a, 0).cubic_interpolate_in_time(v(a, 2), v(a, 4), v(a, 6), a[8], a[9], a[10], a[11]),
        )
    });
}

#[test]
fn layout_matches_cpp() {
    use core::mem::{align_of, offset_of, size_of};
    let g = golden(UNIT, &format!("layout{REAL}"));
    let e = as_list(&g["value"]);
    let bits = |x: real_t| -> u64 {
        #[cfg(feature = "double-precision")]
        {
            x.to_bits()
        }
        #[cfg(not(feature = "double-precision"))]
        {
            x.to_bits() as u64
        }
    };
    let pair = |v: &Value| {
        let l = as_list(v);
        (as_u64(&l[0]), as_u64(&l[1]))
    };
    assert_eq!(size_of::<Vector2>() as i64, as_int(&e[0]));
    assert_eq!(align_of::<Vector2>() as i64, as_int(&e[1]));
    assert_eq!(offset_of!(Vector2, x) as i64, as_int(&e[2]));
    assert_eq!(offset_of!(Vector2, y) as i64, as_int(&e[3]));
    // `width` / `height` are the union aliases of `x` / `y` (accessors in Rust).
    assert_eq!(offset_of!(Vector2, x) as i64, as_int(&e[4]));
    assert_eq!(offset_of!(Vector2, y) as i64, as_int(&e[5]));
    // The unscoped enum: `unsigned int`.
    assert_eq!(size_of::<Vector2_Axis>() as i64, as_int(&e[6]));
    assert!(
        !as_bool(&e[7]),
        "Vector2::Axis is unsigned, like its Rust newtype"
    );
    assert_eq!(Vector2_Axis::AxisX.0 as i64, as_int(&e[8]));
    assert_eq!(Vector2_Axis::AxisY.0 as i64, as_int(&e[9]));
    assert_eq!(Vector2::AXIS_COUNT as i64, as_int(&e[10]));
    for (c, ge) in [
        (Vector2::LEFT, &e[11]),
        (Vector2::RIGHT, &e[12]),
        (Vector2::UP, &e[13]),
        (Vector2::DOWN, &e[14]),
        (Vector2::default(), &e[15]),
    ] {
        assert_eq!((bits(c.x), bits(c.y)), pair(ge));
    }
    assert_eq!(<Vector2 as is_zero_constructible>::VALUE, as_bool(&e[16]));
}

// --- DEV_ASSERT of operator[] (feature `dev`) and the undefined access (ADR-0024) ---------

/// Runs `case` in a child copy of this test binary; returns its records, whether it
/// returned, and the terminating signal (or -1).
#[cfg(feature = "dev")]
fn in_child(case: &str) -> (Vec<String>, bool, i32) {
    use std::os::unix::process::ExitStatusExt;
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_case", "--nocapture", "--test-threads=1"])
        .env(CHILD_ENV, case)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let recs = text
        .lines()
        .filter_map(|l| l.find("REC ").map(|i| l[i + 4..].replace("\\n", "\n")))
        .collect();
    let returned = text.lines().any(|l| l.contains("RETURNED"));
    (recs, returned, out.status.signal().unwrap_or(-1))
}

/// Child side of `in_child` (a no-op test in the normal run).
#[test]
fn child_case() {
    let Some(case) = std::env::var_os(CHILD_ENV) else {
        return;
    };
    install();
    let i = std::hint::black_box(2);
    match case.to_str().unwrap() {
        "dev_index_get_2" => {
            let w = Vector2::new(1.0, 2.0);
            let _ = w[i];
        }
        "dev_index_get_neg" => {
            let w = Vector2::new(1.0, 2.0);
            let _ = w[std::hint::black_box(-1)];
        }
        "dev_index_set_2" => {
            let mut w = Vector2::new(1.0, 2.0);
            w[i] = 3.0;
        }
        c => panic!("unknown case {c}"),
    }
    println!("RETURNED");
}

#[cfg(feature = "dev")]
#[test]
fn dev_assert_matches_cpp() {
    install();
    let _ = take_errors();
    let mut w = Vector2::new(1.0, 2.0);
    w[0] = w[1];
    w[1] = 5.0;
    let g = golden(UNIT, "dev_ok");
    let e = as_list(&g["value"]);
    // The dev variant is a single-precision build (2.0 and 5.0 are exact in both).
    let f32_of = |v: &Value| f32::from_bits(as_u64(v) as u32) as f64;
    assert_eq!(f64::from(w[0]), f32_of(&e[0]));
    assert_eq!(f64::from(w[Vector2_Axis::AxisY]), f32_of(&e[1]));
    assert_eq!(take_errors(), recs_of(&e[2]), "valid indices pass silently");
    for case in ["dev_index_get_2", "dev_index_get_neg", "dev_index_set_2"] {
        let g = golden(UNIT, case);
        let e = as_list(&g["value"]);
        let (recs, returned, sig) = in_child(case);
        assert_eq!(recs, recs_of(&e[0]), "{case}: records before the trap");
        assert!(!returned, "{case}: must not return");
        if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
            // The golden was produced on x86_64: same trap instruction, same signal.
            assert_eq!(sig as i64, as_int(&e[1]), "{case}: terminating signal");
        } else {
            assert_ne!(sig, -1, "{case}: must die from a signal");
        }
    }
}

/// Without `DEV_ENABLED`, the C++ reads outside the object (UB): the Rust panics (ADR-0024).
#[cfg(not(feature = "dev"))]
#[test]
#[should_panic(expected = "index out of bounds: the len is 2 but the index is 2")]
fn out_of_bounds_index_panics() {
    let w = Vector2::new(1.0, 2.0);
    let _ = w[std::hint::black_box(2)];
}

/// As `out_of_bounds_index_panics`, for the mutable `operator[]` and a negative index.
#[cfg(not(feature = "dev"))]
#[test]
#[should_panic(expected = "index out of bounds: the len is 2 but the index is -1")]
fn out_of_bounds_index_mut_panics() {
    let mut w = Vector2::new(1.0, 2.0);
    w[std::hint::black_box(-1)] = 3.0;
}

// --- doctest TEST_CASEs of tests/core/math/test_vector2.cpp -------------------------------

/// `(real_t)v` of a C++ `double` literal or expression.
fn r(v: f64) -> real_t {
    v as real_t
}

/// `Vector2(p_x, p_y)` from C++ `double` literals.
fn vd(x: f64, y: f64) -> Vector2 {
    Vector2::new(r(x), r(y))
}

/// `CHECK(lhs == doctest::Approx(value))` with real_t operands (widened to double).
#[track_caller]
#[allow(clippy::unnecessary_cast)] // `real_t` is `f64` in double precision
fn approx(lhs: real_t, value: real_t) {
    check_approx(lhs as f64, value as f64);
}

// @godot-test: [Vector2] Constructor methods
#[test]
fn cpp_doctest_constructor_methods() {
    let vector_empty = Vector2::default();
    let vector_zero = vd(0.0, 0.0);
    assert!(
        vector_empty == vector_zero,
        "Vector2 Constructor with no inputs should return a zero Vector2."
    );
}

// @godot-test: [Vector2] Angle methods
#[test]
fn cpp_doctest_angle_methods() {
    let vector_x = Vector2::new(1.0, 0.0);
    let vector_y = Vector2::new(0.0, 1.0);
    approx(vector_x.angle_to(vector_y), r(Math::TAU) / 4.0);
    approx(vector_y.angle_to(vector_x), r(-Math::TAU) / 4.0);
    approx(vector_x.angle_to_point(vector_y), r(Math::TAU) * 3.0 / 8.0);
    approx(vector_y.angle_to_point(vector_x), r(-Math::TAU) / 8.0);
}

// @godot-test: [Vector2] Axis methods
#[test]
fn cpp_doctest_axis_methods() {
    let mut vector = vd(1.2, 3.4);
    assert!(
        vector.max_axis_index() == Vector2_Axis::AxisY,
        "Vector2 max_axis_index should work as expected."
    );
    assert!(
        vector.min_axis_index() == Vector2_Axis::AxisX,
        "Vector2 min_axis_index should work as expected."
    );
    assert!(
        vector[vector.min_axis_index()] == r(1.2),
        "Vector2 array operator should work as expected."
    );
    vector[Vector2_Axis::AxisY] = r(3.7);
    assert!(
        vector[Vector2_Axis::AxisY] == r(3.7),
        "Vector2 array operator setter should work as expected."
    );
}

// @godot-test: [Vector2] Interpolation methods
#[test]
#[allow(clippy::excessive_precision)]
fn cpp_doctest_interpolation_methods() {
    let vector1 = Vector2::new(1.0, 2.0);
    let vector2 = Vector2::new(4.0, 5.0);
    assert!(
        vector1.lerp(vector2, r(0.5)) == vd(2.5, 3.5),
        "Vector2 lerp should work as expected."
    );
    assert!(
        vector1
            .lerp(vector2, r(1.0 / 3.0))
            .is_equal_approx(Vector2::new(2.0, 3.0)),
        "Vector2 lerp should work as expected."
    );
    assert!(
        vector1
            .normalized()
            .slerp(vector2.normalized(), r(0.5))
            .is_equal_approx(vd(0.538953602313995361, 0.84233558177947998)),
        "Vector2 slerp should work as expected."
    );
    assert!(
        vector1
            .normalized()
            .slerp(vector2.normalized(), r(1.0 / 3.0))
            .is_equal_approx(vd(0.508990883827209473, 0.860771894454956055)),
        "Vector2 slerp should work as expected."
    );
    assert!(
        Vector2::new(5.0, 0.0)
            .slerp(Vector2::new(0.0, 5.0), r(0.5))
            .is_equal_approx(Vector2::new(5.0, 5.0) * r(Math::SQRT12)),
        "Vector2 slerp with non-normalized values should work as expected."
    );
    assert!(
        Vector2::new(1.0, 1.0)
            .slerp(Vector2::new(2.0, 2.0), r(0.5))
            .is_equal_approx(vd(1.5, 1.5)),
        "Vector2 slerp with colinear inputs should behave as expected."
    );
    assert!(
        Vector2::default().slerp(Vector2::default(), r(0.5)) == Vector2::default(),
        "Vector2 slerp with both inputs as zero vectors should return a zero vector."
    );
    assert!(
        Vector2::default().slerp(Vector2::new(1.0, 1.0), r(0.5)) == vd(0.5, 0.5),
        "Vector2 slerp with one input as zero should behave like a regular lerp."
    );
    assert!(
        Vector2::new(1.0, 1.0).slerp(Vector2::default(), r(0.5)) == vd(0.5, 0.5),
        "Vector2 slerp with one input as zero should behave like a regular lerp."
    );
    assert!(
        Vector2::new(4.0, 6.0)
            .slerp(Vector2::new(8.0, 10.0), r(0.5))
            .is_equal_approx(vd(5.9076470794008017626, 8.07918879020090480697)),
        "Vector2 slerp should work as expected."
    );
    approx(
        vector1.slerp(vector2, r(0.5)).length(),
        r(4.31959610746631919),
    );
    approx(
        vector1.angle_to(vector1.slerp(vector2, r(0.5))) * 2.0,
        vector1.angle_to(vector2),
    );
    assert!(
        vector1.cubic_interpolate(vector2, Vector2::default(), Vector2::new(7.0, 7.0), r(0.5))
            == vd(2.375, 3.5),
        "Vector2 cubic_interpolate should work as expected."
    );
    assert!(
        vector1
            .cubic_interpolate(
                vector2,
                Vector2::default(),
                Vector2::new(7.0, 7.0),
                r(1.0 / 3.0)
            )
            .is_equal_approx(vd(1.851851940155029297, 2.962963104248046875)),
        "Vector2 cubic_interpolate should work as expected."
    );
    assert!(
        Vector2::new(1.0, 0.0).move_toward(Vector2::new(10.0, 0.0), 3.0) == Vector2::new(4.0, 0.0),
        "Vector2 move_toward should work as expected."
    );
}

// @godot-test: [Vector2] Length methods
#[test]
#[allow(clippy::excessive_precision)]
fn cpp_doctest_length_methods() {
    let vector1 = Vector2::new(10.0, 10.0);
    let vector2 = Vector2::new(20.0, 30.0);
    assert!(
        vector1.length_squared() == 200.0,
        "Vector2 length_squared should work as expected and return exact result."
    );
    approx(vector1.length(), 10.0 * r(Math::SQRT2));
    assert!(
        vector2.length_squared() == 1300.0,
        "Vector2 length_squared should work as expected and return exact result."
    );
    approx(vector2.length(), r(36.05551275463989293119));
    assert!(
        vector1.distance_squared_to(vector2) == 500.0,
        "Vector2 distance_squared_to should work as expected and return exact result."
    );
    approx(vector1.distance_to(vector2), r(22.36067977499789696409));
}

// @godot-test: [Vector2] Limiting methods
#[test]
fn cpp_doctest_limiting_methods() {
    let vector = Vector2::new(10.0, 10.0);
    assert!(
        vector
            .limit_length(1.0)
            .is_equal_approx(vd(Math::SQRT12, Math::SQRT12)),
        "Vector2 limit_length should work as expected."
    );
    assert!(
        vector
            .limit_length(5.0)
            .is_equal_approx(5 * vd(Math::SQRT12, Math::SQRT12)),
        "Vector2 limit_length should work as expected."
    );

    assert!(
        Vector2::new(-5.0, 15.0)
            .clamp(Vector2::default(), vector)
            .is_equal_approx(Vector2::new(0.0, 10.0)),
        "Vector2 clamp should work as expected."
    );
    assert!(
        vector
            .clamp(Vector2::new(0.0, 15.0), Vector2::new(5.0, 20.0))
            .is_equal_approx(Vector2::new(5.0, 15.0)),
        "Vector2 clamp should work as expected."
    );
}

// @godot-test: [Vector2] Normalization methods
#[test]
#[allow(clippy::excessive_precision)]
fn cpp_doctest_normalization_methods() {
    assert!(
        Vector2::new(1.0, 0.0).is_normalized(),
        "Vector2 is_normalized should return true for a normalized vector."
    );
    assert!(
        !Vector2::new(1.0, 1.0).is_normalized(),
        "Vector2 is_normalized should return false for a non-normalized vector."
    );
    assert!(
        Vector2::new(1.0, 0.0).normalized() == Vector2::new(1.0, 0.0),
        "Vector2 normalized should return the same vector for a normalized vector."
    );
    assert!(
        Vector2::new(1.0, 1.0)
            .normalized()
            .is_equal_approx(vd(Math::SQRT12, Math::SQRT12)),
        "Vector2 normalized should work as expected."
    );

    let mut vector = vd(3.2, -5.4);
    vector.normalize();
    assert!(
        vector == vd(3.2, -5.4).normalized(),
        "Vector2 normalize should convert same way as Vector2 normalized."
    );
    assert!(
        vector.is_equal_approx(vd(0.509802390301732898898, -0.860291533634174266891)),
        "Vector2 normalize should work as expected."
    );
}

// @godot-test: [Vector2] Operators
#[test]
#[allow(clippy::excessive_precision)]
fn cpp_doctest_operators() {
    let decimal1 = vd(2.3, 4.9);
    let decimal2 = vd(1.2, 3.4);
    let power1 = vd(0.75, 1.5);
    let power2 = vd(0.5, 0.125);
    let int1 = Vector2::new(4.0, 5.0);
    let int2 = Vector2::new(1.0, 2.0);

    assert!(
        (decimal1 + decimal2).is_equal_approx(vd(3.5, 8.3)),
        "Vector2 addition should behave as expected."
    );
    assert!(
        (power1 + power2) == vd(1.25, 1.625),
        "Vector2 addition with powers of two should give exact results."
    );
    assert!(
        (int1 + int2) == Vector2::new(5.0, 7.0),
        "Vector2 addition with integers should give exact results."
    );

    assert!(
        (decimal1 - decimal2).is_equal_approx(vd(1.1, 1.5)),
        "Vector2 subtraction should behave as expected."
    );
    assert!(
        (power1 - power2) == vd(0.25, 1.375),
        "Vector2 subtraction with powers of two should give exact results."
    );
    assert!(
        (int1 - int2) == Vector2::new(3.0, 3.0),
        "Vector2 subtraction with integers should give exact results."
    );

    assert!(
        (decimal1 * decimal2).is_equal_approx(vd(2.76, 16.66)),
        "Vector2 multiplication should behave as expected."
    );
    assert!(
        (power1 * power2) == vd(0.375, 0.1875),
        "Vector2 multiplication with powers of two should give exact results."
    );
    assert!(
        (int1 * int2) == Vector2::new(4.0, 10.0),
        "Vector2 multiplication with integers should give exact results."
    );

    assert!(
        (decimal1 / decimal2).is_equal_approx(vd(1.91666666666666666, 1.44117647058823529)),
        "Vector2 division should behave as expected."
    );
    assert!(
        (power1 / power2) == vd(1.5, 12.0),
        "Vector2 division with powers of two should give exact results."
    );
    assert!(
        (int1 / int2) == vd(4.0, 2.5),
        "Vector2 division with integers should give exact results."
    );

    assert!(
        (decimal1 * 2 as real_t).is_equal_approx(vd(4.6, 9.8)),
        "Vector2 multiplication should behave as expected."
    );
    assert!(
        (power1 * 2 as real_t) == vd(1.5, 3.0),
        "Vector2 multiplication with powers of two should give exact results."
    );
    assert!(
        (int1 * 2 as real_t) == Vector2::new(8.0, 10.0),
        "Vector2 multiplication with integers should give exact results."
    );

    assert!(
        (decimal1 / 2 as real_t).is_equal_approx(vd(1.15, 2.45)),
        "Vector2 division should behave as expected."
    );
    assert!(
        (power1 / 2 as real_t) == vd(0.375, 0.75),
        "Vector2 division with powers of two should give exact results."
    );
    assert!(
        (int1 / 2 as real_t) == vd(2.0, 2.5),
        "Vector2 division with integers should give exact results."
    );

    assert!(
        Vector2i::from(decimal1) == Vector2i::new(2, 4),
        "Vector2 cast to Vector2i should work as expected."
    );
    assert!(
        Vector2i::from(decimal2) == Vector2i::new(1, 3),
        "Vector2 cast to Vector2i should work as expected."
    );
    assert!(
        Vector2::from(Vector2i::new(1, 2)) == Vector2::new(1.0, 2.0),
        "Vector2 constructed from Vector2i should work as expected."
    );

    assert!(
        GString::from(decimal1) == c"(2.3, 4.9)",
        "Vector2 cast to String should work as expected."
    );
    assert!(
        GString::from(decimal2) == c"(1.2, 3.4)",
        "Vector2 cast to String should work as expected."
    );
    assert!(
        GString::from(vd(9.8, 9.9)) == c"(9.8, 9.9)",
        "Vector2 cast to String should work as expected."
    );
    if cfg!(feature = "double-precision") {
        assert!(
            GString::from(vd(Math::PI, Math::TAU)) == c"(3.14159265358979, 6.28318530717959)",
            "Vector2 cast to String should print the correct amount of digits for real_t = double."
        );
    } else {
        assert!(
            GString::from(vd(Math::PI, Math::TAU)) == c"(3.141593, 6.283185)",
            "Vector2 cast to String should print the correct amount of digits for real_t = float."
        );
    }
}

// @godot-test: [Vector2] Other methods
#[test]
#[allow(clippy::excessive_precision)]
fn cpp_doctest_other_methods() {
    let vector = vd(1.2, 3.4);
    approx(vector.aspect(), r(1.2) / r(3.4));

    assert!(
        vector
            .direction_to(Vector2::default())
            .is_equal_approx(-vector.normalized()),
        "Vector2 direction_to should work as expected."
    );
    assert!(
        Vector2::new(1.0, 1.0)
            .direction_to(Vector2::new(2.0, 2.0))
            .is_equal_approx(vd(Math::SQRT12, Math::SQRT12)),
        "Vector2 direction_to should work as expected."
    );

    assert!(
        vector.inverse().is_equal_approx(vd(1.0 / 1.2, 1.0 / 3.4)),
        "Vector2 inverse should work as expected."
    );

    assert!(
        vector.posmod(2.0).is_equal_approx(vd(1.2, 1.4)),
        "Vector2 posmod should work as expected."
    );
    assert!(
        (-vector).posmod(2.0).is_equal_approx(vd(0.8, 0.6)),
        "Vector2 posmod should work as expected."
    );
    assert!(
        vector
            .posmodv(Vector2::new(1.0, 2.0))
            .is_equal_approx(vd(0.2, 1.4)),
        "Vector2 posmodv should work as expected."
    );
    assert!(
        (-vector)
            .posmodv(Vector2::new(2.0, 3.0))
            .is_equal_approx(vd(0.8, 2.6)),
        "Vector2 posmodv should work as expected."
    );

    assert!(
        vector.rotated(r(Math::TAU)).is_equal_approx(vd(1.2, 3.4)),
        "Vector2 rotated should work as expected."
    );
    assert!(
        vector
            .rotated(r(Math::TAU / 4.0))
            .is_equal_approx(vd(-3.4, 1.2)),
        "Vector2 rotated should work as expected."
    );
    assert!(
        vector
            .rotated(r(Math::TAU / 3.0))
            .is_equal_approx(vd(-3.544486372867091398996, -0.660769515458673623883)),
        "Vector2 rotated should work as expected."
    );
    assert!(
        vector
            .rotated(r(Math::TAU / 2.0))
            .is_equal_approx(vector.rotated(r(Math::TAU / -2.0))),
        "Vector2 rotated should work as expected."
    );

    assert!(
        vector.snapped(Vector2::new(1.0, 1.0)) == Vector2::new(1.0, 3.0),
        "Vector2 snapped to integers should be the same as rounding."
    );
    assert!(
        vd(3.4, 5.6).snapped(Vector2::new(1.0, 1.0)) == Vector2::new(3.0, 6.0),
        "Vector2 snapped to integers should be the same as rounding."
    );
    assert!(
        vector.snapped(vd(0.25, 0.25)) == vd(1.25, 3.5),
        "Vector2 snapped to 0.25 should give exact results."
    );

    assert!(
        vd(1.2, 2.5).is_equal_approx(vector.min(vd(3.0, 2.5))),
        "Vector2 min should return expected value."
    );

    assert!(
        vd(5.3, 3.4).is_equal_approx(vector.max(vd(5.3, 2.0))),
        "Vector2 max should return expected value."
    );
}

// @godot-test: [Vector2] Plane methods
#[test]
#[allow(clippy::excessive_precision)]
fn cpp_doctest_plane_methods() {
    let vector = vd(1.2, 3.4);
    let vector_y = Vector2::new(0.0, 1.0);
    let vector_normal = vd(0.95879811270838721622267, 0.2840883296913739899919);
    let p_d: real_t = r(99.1);
    assert!(
        vector.bounce(vector_y) == vd(1.2, -3.4),
        "Vector2 bounce on a plane with normal of the Y axis should."
    );
    assert!(
        vector
            .bounce(vector_normal)
            .is_equal_approx(vd(-2.85851197982345523329, 2.197477931904161412358)),
        "Vector2 bounce with normal should return expected value."
    );
    assert!(
        vector.reflect(vector_y) == vd(-1.2, 3.4),
        "Vector2 reflect on a plane with normal of the Y axis should."
    );
    assert!(
        vector
            .reflect(vector_normal)
            .is_equal_approx(vd(2.85851197982345523329, -2.197477931904161412358)),
        "Vector2 reflect with normal should return expected value."
    );
    assert!(
        vector.project(vector_y) == vd(0.0, 3.4),
        "Vector2 projected on the Y axis should only give the Y component."
    );
    assert!(
        vector
            .project(vector_normal)
            .is_equal_approx(vd(2.0292559899117276166, 0.60126103404791929382)),
        "Vector2 projected on a normal should return expected value."
    );
    assert!(
        vector_normal
            .plane_project(p_d, vector)
            .is_equal_approx(vd(94.187635516479631, 30.951892004882851)),
        "Vector2 plane_project should return expected value."
    );
    assert!(
        vector.slide(vector_y) == vd(1.2, 0.0),
        "Vector2 slide on a plane with normal of the Y axis should set the Y to zero."
    );
    assert!(
        vector
            .slide(vector_normal)
            .is_equal_approx(vd(-0.8292559899117276166456, 2.798738965952080706179)),
        "Vector2 slide with normal should return expected value."
    );
    // There's probably a better way to test these ones?
    if MATH_CHECKS {
        use std::sync::atomic::Ordering;
        let vector_non_normal = vd(5.4, 1.6);
        CoreGlobals::print_error_enabled.store(false, Ordering::Relaxed); // ERR_PRINT_OFF
        assert!(
            vector
                .bounce(vector_non_normal)
                .is_equal_approx(Vector2::default()),
            "Vector2 bounce should return empty Vector2 with non-normalized input."
        );
        assert!(
            vector
                .reflect(vector_non_normal)
                .is_equal_approx(Vector2::default()),
            "Vector2 reflect should return empty Vector2 with non-normalized input."
        );
        assert!(
            vector
                .slide(vector_non_normal)
                .is_equal_approx(Vector2::default()),
            "Vector2 slide should return empty Vector2 with non-normalized input."
        );
        CoreGlobals::print_error_enabled.store(true, Ordering::Relaxed); // ERR_PRINT_ON
    }
}

// @godot-test: [Vector2] Rounding methods
#[test]
fn cpp_doctest_rounding_methods() {
    let vector1 = vd(1.2, 5.6);
    let vector2 = vd(1.2, -5.6);
    assert!(
        vector1.abs() == vector1,
        "Vector2 abs should work as expected."
    );
    assert!(
        vector2.abs() == vector1,
        "Vector2 abs should work as expected."
    );

    assert!(
        vector1.ceil() == Vector2::new(2.0, 6.0),
        "Vector2 ceil should work as expected."
    );
    assert!(
        vector2.ceil() == Vector2::new(2.0, -5.0),
        "Vector2 ceil should work as expected."
    );

    assert!(
        vector1.floor() == Vector2::new(1.0, 5.0),
        "Vector2 floor should work as expected."
    );
    assert!(
        vector2.floor() == Vector2::new(1.0, -6.0),
        "Vector2 floor should work as expected."
    );

    assert!(
        vector1.round() == Vector2::new(1.0, 6.0),
        "Vector2 round should work as expected."
    );
    assert!(
        vector2.round() == Vector2::new(1.0, -6.0),
        "Vector2 round should work as expected."
    );

    assert!(
        vector1.sign() == Vector2::new(1.0, 1.0),
        "Vector2 sign should work as expected."
    );
    assert!(
        vector2.sign() == Vector2::new(1.0, -1.0),
        "Vector2 sign should work as expected."
    );
}

// @godot-test: [Vector2] Linear algebra methods
#[test]
fn cpp_doctest_linear_algebra_methods() {
    let vector_x = Vector2::new(1.0, 0.0);
    let vector_y = Vector2::new(0.0, 1.0);
    let a = vd(3.5, 8.5);
    let b = vd(5.2, 4.6);
    assert!(
        vector_x.cross(vector_y) == 1.0,
        "Vector2 cross product of X and Y should give 1."
    );
    assert!(
        vector_y.cross(vector_x) == -1.0,
        "Vector2 cross product of Y and X should give negative 1."
    );
    approx(a.cross(b), r(-28.1));
    approx(
        Vector2::new(-a.x, a.y).cross(Vector2::new(b.x, -b.y)),
        r(-28.1),
    );

    assert!(
        vector_x.dot(vector_y) == 0.0,
        "Vector2 dot product of perpendicular vectors should be zero."
    );
    assert!(
        vector_x.dot(vector_x) == 1.0,
        "Vector2 dot product of identical unit vectors should be one."
    );
    assert!(
        (vector_x * 10 as real_t).dot(vector_x * 10 as real_t) == 100.0,
        "Vector2 dot product of same direction vectors should behave as expected."
    );
    approx(a.dot(b), r(57.3));
    approx(
        Vector2::new(-a.x, a.y).dot(Vector2::new(b.x, -b.y)),
        r(-57.3),
    );
}

// @godot-test: [Vector2] Finite number checks
#[test]
fn cpp_doctest_finite_number_checks() {
    let infinite: [f64; 3] = [Math::NaN, Math::INF, -Math::INF];

    assert!(
        Vector2::new(0.0, 1.0).is_finite(),
        "Vector2(0, 1) should be finite"
    );

    for x in infinite {
        assert!(
            !vd(x, 1.0).is_finite(),
            "Vector2 with one component infinite should not be finite."
        );
        assert!(
            !vd(0.0, x).is_finite(),
            "Vector2 with one component infinite should not be finite."
        );
    }

    for x in infinite {
        for y in infinite {
            assert!(
                !vd(x, y).is_finite(),
                "Vector2 with two components infinite should not be finite."
            );
        }
    }
}
