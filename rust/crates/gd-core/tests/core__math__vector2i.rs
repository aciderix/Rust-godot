//! Parity tests for unit core/math/vector2i.
//!
//! Goldens: port/golden/core__math__vector2i/, from the standalone C++ oracles
//! port/oracle/standalone/core__math__vector2i{,.double,.dev}.cpp (cases in
//! core__math__vector2i_cases.h). Inputs are regenerated bit for bit by `gd_parity::stream`;
//! each stream golden holds [token count, FNV-1a 64 of the whole stream, first tokens]. A NaN
//! produced by arithmetic is compared by class only (ADR-0017). `*_f64`: `cargo test -p gd-core
//! --features double-precision --test core__math__vector2i`; `dev_*`: `--features dev`.
//!
//! The doctest TEST_CASEs of tests/core/math/test_vector2i.cpp are the `cpp_doctest_*` tests
//! at the end of this file (`// @godot-test:`).
// @godot-unit: core/math/vector2i

use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::math::Math;
use gd_core::math::math_defs::real_t;
use gd_core::math::vector2::Vector2;
use gd_core::math::vector2i::{Vector2i, Vector2i_Axis};
use gd_core::string::ustring::String as GString;
use gd_core::templates::hashfuncs::{HashMapComparatorDefault, HashMapHasherDefault};
use gd_core::typedefs::is_zero_constructible;
use gd_parity::stream::{I32, I32_EDGE, I64, Out, i32_tuples, pool_d, pool_f, rnd_i32, tuples};
use gd_parity::{Value, as_bool, as_int, as_list, check_approx, golden};
use std::sync::Mutex;

const UNIT: &str = "core/math/vector2i";
const CHILD_ENV: &str = "GD_VECTOR2I_CHILD";

/// Suffix of the goldens of the real_t cases.
const REAL: &str = if cfg!(feature = "double-precision") {
    "_f64"
} else {
    "_f32"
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
#[cfg(feature = "dev")]
fn recs_of(v: &Value) -> Vec<String> {
    as_list(v)
        .iter()
        .map(|c| {
            let c = as_list(c);
            format!(
                "{}|{}|{}|{}|{}",
                gd_parity::as_string(&c[0]),
                gd_parity::as_string(&c[1]),
                gd_parity::as_string(&c[2]),
                as_bool(&c[3]),
                as_int(&c[4])
            )
        })
        .collect()
}

// --- streams --------------------------------------------------------------------------------

/// `size()`, then every character of the buffer (its terminating 0 included).
fn put_str(o: &mut Out, s: &GString) {
    o.put(s.size());
    for &c in s.get_data_slice().iter().take(s.size().max(0) as usize) {
        o.put(c);
    }
}

fn put_vi(o: &mut Out, v: Vector2i) {
    o.put(v.x);
    o.put(v.y);
}

fn put_v(o: &mut Out, v: Vector2) {
    o.put(v.x);
    o.put(v.y);
}

/// `v2i_case<N>`: one row per int32 tuple of `i32_tuples::<N>()`.
fn v2i_case<const N: usize>(name: &str, f: impl Fn(&mut Out, &[i32; N])) {
    install();
    let _ = take_errors();
    let mut o = Out::new(UNIT);
    for a in i32_tuples::<N>() {
        o.row(&a);
        f(&mut o, &a);
    }
    o.check(name, take_errors().len());
}

/// `v2i_scalar_case`: vectors of `I32_EDGE^2` crossed with a scalar pool.
fn v2i_scalar_case<S: Copy + std::fmt::Debug>(
    name: &str,
    scalars: &[S],
    f: impl Fn(&mut Out, S, Vector2i),
) {
    install();
    let _ = take_errors();
    let mut o = Out::new(UNIT);
    for a in tuples::<i32, 2>(&[], &I32_EDGE, 0, 0, rnd_i32) {
        for &s in scalars {
            o.row(&(a, s));
            f(&mut o, s, Vector2i::new(a[0], a[1]));
        }
    }
    o.check(name, take_errors().len());
}

fn v(a: &[i32], i: usize) -> Vector2i {
    Vector2i::new(a[i], a[i + 1])
}

#[test]
fn one_vector_cases_match_cpp() {
    v2i_case::<2>("length_squared", |o, a| o.put(v(a, 0).length_squared()));
    v2i_case::<2>("length", |o, a| o.put(v(a, 0).length()));
    v2i_case::<2>("abs", |o, a| put_vi(o, v(a, 0).abs()));
    v2i_case::<2>("sign", |o, a| put_vi(o, v(a, 0).sign()));
    v2i_case::<2>("neg", |o, a| put_vi(o, -v(a, 0)));
    // operator String(): "(" + itos(x) + ", " + itos(y) + ")".
    v2i_case::<2>("to_string", |o, a| put_str(o, &GString::from(v(a, 0))));
    v2i_case::<2>("axis_index", |o, a| {
        let w = v(a, 0);
        o.put(w.min_axis_index().0 as i64);
        o.put(w.max_axis_index().0 as i64);
    });
    v2i_case::<2>("hash", |o, a| o.put(v(a, 0).hash()));
    v2i_case::<2>("hasher", |o, a| o.put(HashMapHasherDefault::hash(&v(a, 0))));
    v2i_case::<2>("index", |o, a| {
        let mut w = v(a, 0);
        o.put(w[0]);
        o.put(w[1]);
        w[0] = a[1];
        w[1] = a[0];
        put_vi(o, w);
        w[Vector2i_Axis::AxisX] = a[0];
        put_vi(o, w);
    });
    v2i_case::<2>("width_height", |o, a| {
        let mut w = v(a, 0);
        o.put(w.width());
        o.put(w.height());
        *w.width_mut() = a[1];
        *w.height_mut() = a[0];
        put_vi(o, w);
    });
}

#[test]
fn real_cases_match_cpp() {
    v2i_case::<2>(&format!("to_vector2{REAL}"), |o, a| {
        put_v(o, Vector2::from(v(a, 0)))
    });
    v2i_case::<2>(&format!("aspect{REAL}"), |o, a| o.put(v(a, 0).aspect()));
}

#[test]
fn two_vector_cases_match_cpp() {
    v2i_case::<4>("add", |o, a| put_vi(o, v(a, 0) + v(a, 2)));
    v2i_case::<4>("sub", |o, a| put_vi(o, v(a, 0) - v(a, 2)));
    v2i_case::<4>("mul", |o, a| put_vi(o, v(a, 0) * v(a, 2)));
    // Division by zero is not guarded by the C++ (SIGFPE): such rows are skipped ("Z").
    v2i_case::<4>("div", |o, a| {
        if a[2] == 0 || a[3] == 0 {
            o.tok("Z");
            return;
        }
        put_vi(o, v(a, 0) / v(a, 2));
    });
    v2i_case::<4>("rem", |o, a| {
        if a[2] == 0 || a[3] == 0 {
            o.tok("Z");
            return;
        }
        put_vi(o, v(a, 0) % v(a, 2));
    });
    v2i_case::<4>("add_assign", |o, a| {
        let mut w = v(a, 0);
        w += v(a, 2);
        put_vi(o, w);
    });
    v2i_case::<4>("sub_assign", |o, a| {
        let mut w = v(a, 0);
        w -= v(a, 2);
        put_vi(o, w);
    });
    v2i_case::<4>("eq_ne", |o, a| {
        let (l, r) = (v(a, 0), v(a, 2));
        o.put(l == r);
        o.put(l != r);
    });
    v2i_case::<4>("relational", |o, a| {
        let (l, r) = (v(a, 0), v(a, 2));
        o.put(l < r);
        o.put(l > r);
        o.put(l <= r);
        o.put(l >= r);
    });
    v2i_case::<4>("min", |o, a| put_vi(o, v(a, 0).min(v(a, 2))));
    v2i_case::<4>("max", |o, a| put_vi(o, v(a, 0).max(v(a, 2))));
    v2i_case::<4>("distance_to", |o, a| o.put(v(a, 0).distance_to(v(a, 2))));
    v2i_case::<4>("distance_squared_to", |o, a| {
        o.put(v(a, 0).distance_squared_to(v(a, 2)))
    });
    v2i_case::<4>("snapped", |o, a| put_vi(o, v(a, 0).snapped(v(a, 2))));
    v2i_case::<4>("comparator", |o, a| {
        o.put(HashMapComparatorDefault::<Vector2i>::compare(
            &v(a, 0),
            &v(a, 2),
        ))
    });
    v2i_case::<4>("clampi", |o, a| put_vi(o, v(a, 0).clampi(a[2], a[3])));
    v2i_case::<6>("clamp", |o, a| put_vi(o, v(a, 0).clamp(v(a, 2), v(a, 4))));
}

#[test]
fn scalar_cases_match_cpp() {
    v2i_case::<3>("mul_s", |o, a| put_vi(o, v(a, 0) * a[2]));
    v2i_case::<3>("div_s", |o, a| {
        if a[2] == 0 {
            o.tok("Z");
            return;
        }
        put_vi(o, v(a, 0) / a[2]);
    });
    v2i_case::<3>("rem_s", |o, a| {
        if a[2] == 0 {
            o.tok("Z");
            return;
        }
        put_vi(o, v(a, 0) % a[2]);
    });
    v2i_case::<3>("mul_assign_s", |o, a| {
        let mut w = v(a, 0);
        w *= a[2];
        put_vi(o, w);
    });
    v2i_case::<3>("div_assign_s", |o, a| {
        if a[2] == 0 {
            o.tok("Z");
            return;
        }
        let mut w = v(a, 0);
        w /= a[2];
        put_vi(o, w);
    });
    v2i_case::<3>("rem_assign_s", |o, a| {
        if a[2] == 0 {
            o.tok("Z");
            return;
        }
        let mut w = v(a, 0);
        w %= a[2];
        put_vi(o, w);
    });
    v2i_case::<3>("mini", |o, a| put_vi(o, v(a, 0).mini(a[2])));
    v2i_case::<3>("maxi", |o, a| put_vi(o, v(a, 0).maxi(a[2])));
    v2i_case::<3>("snappedi", |o, a| put_vi(o, v(a, 0).snappedi(a[2])));

    // scalar * vector: each overload converts its scalar to int32_t (float and double: out
    // of range and NaN give the reference build's value, ADR-0016 §4).
    v2i_scalar_case("smul_int32", &I32, |o, s, w| put_vi(o, s * w));
    v2i_scalar_case("smul_int64", &I64, |o, s, w| put_vi(o, s * w));
    v2i_scalar_case("smul_float", &pool_f(), |o, s, w| put_vi(o, s * w));
    v2i_scalar_case("smul_double", &pool_d(), |o, s, w| put_vi(o, s * w));
}

#[test]
fn layout_matches_cpp() {
    use core::mem::{align_of, offset_of, size_of};
    let g = golden(UNIT, "layout");
    let e = as_list(&g["value"]);
    let pair = |v: &Value| {
        let l = as_list(v);
        (as_int(&l[0]) as i32, as_int(&l[1]) as i32)
    };
    assert_eq!(size_of::<Vector2i>() as i64, as_int(&e[0]));
    assert_eq!(align_of::<Vector2i>() as i64, as_int(&e[1]));
    assert_eq!(offset_of!(Vector2i, x) as i64, as_int(&e[2]));
    assert_eq!(offset_of!(Vector2i, y) as i64, as_int(&e[3]));
    // `width` / `height` are the union aliases of `x` / `y` (accessors in Rust).
    assert_eq!(offset_of!(Vector2i, x) as i64, as_int(&e[4]));
    assert_eq!(offset_of!(Vector2i, y) as i64, as_int(&e[5]));
    // The unscoped enum: `unsigned int`.
    assert_eq!(size_of::<Vector2i_Axis>() as i64, as_int(&e[6]));
    assert!(
        !as_bool(&e[7]),
        "Vector2i::Axis is unsigned, like its Rust newtype"
    );
    assert_eq!(Vector2i_Axis::AxisX.0 as i64, as_int(&e[8]));
    assert_eq!(Vector2i_Axis::AxisY.0 as i64, as_int(&e[9]));
    assert_eq!(Vector2i::AXIS_COUNT as i64, as_int(&e[10]));
    for (c, ge) in [
        (Vector2i::LEFT, &e[11]),
        (Vector2i::RIGHT, &e[12]),
        (Vector2i::UP, &e[13]),
        (Vector2i::DOWN, &e[14]),
        (Vector2i::default(), &e[15]),
    ] {
        assert_eq!((c.x, c.y), pair(ge));
    }
    assert_eq!(<Vector2i as is_zero_constructible>::VALUE, as_bool(&e[16]));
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
            let w = Vector2i::new(1, 2);
            let _ = w[i];
        }
        "dev_index_get_neg" => {
            let w = Vector2i::new(1, 2);
            let _ = w[std::hint::black_box(-1)];
        }
        "dev_index_set_2" => {
            let mut w = Vector2i::new(1, 2);
            w[i] = 3;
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
    let mut w = Vector2i::new(1, 2);
    w[0] = w[1];
    w[1] = 5;
    let g = golden(UNIT, "dev_ok");
    let e = as_list(&g["value"]);
    assert_eq!(w[0] as i64, as_int(&e[0]));
    assert_eq!(w[Vector2i_Axis::AxisY] as i64, as_int(&e[1]));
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
    let w = Vector2i::new(1, 2);
    let _ = w[std::hint::black_box(2)];
}

/// As `out_of_bounds_index_panics`, for the mutable `operator[]` and a negative index.
#[cfg(not(feature = "dev"))]
#[test]
#[should_panic(expected = "index out of bounds: the len is 2 but the index is -1")]
fn out_of_bounds_index_mut_panics() {
    let mut w = Vector2i::new(1, 2);
    w[std::hint::black_box(-1)] = 3;
}

/// Division by zero: SIGFPE in C++ (not guarded; Variant rejects it before), a panic in
/// Rust (ADR-0016 §3).
#[test]
#[should_panic(expected = "attempt to divide by zero")]
fn division_by_zero_panics() {
    let _ = Vector2i::new(1, 2) / std::hint::black_box(Vector2i::new(1, 0));
}

// --- doctest TEST_CASEs of tests/core/math/test_vector2i.cpp ------------------------------

/// `(real_t)v` of a C++ `double` literal.
fn r(v: f64) -> real_t {
    v as real_t
}

// @godot-test: [Vector2i] Constructor methods
#[test]
fn cpp_doctest_constructor_methods() {
    let vector_empty = Vector2i::default();
    let vector_zero = Vector2i::new(0, 0);
    assert!(
        vector_empty == vector_zero,
        "Vector2i Constructor with no inputs should return a zero Vector2i."
    );
}

// @godot-test: [Vector2i] Axis methods
#[test]
fn cpp_doctest_axis_methods() {
    let mut vector = Vector2i::new(2, 3);
    assert!(
        vector.max_axis_index() == Vector2i_Axis::AxisY,
        "Vector2i max_axis_index should work as expected."
    );
    assert!(
        vector.min_axis_index() == Vector2i_Axis::AxisX,
        "Vector2i min_axis_index should work as expected."
    );
    assert!(
        vector[vector.min_axis_index()] == 2,
        "Vector2i array operator should work as expected."
    );
    vector[Vector2i_Axis::AxisY] = 5;
    assert!(
        vector[Vector2i_Axis::AxisY] == 5,
        "Vector2i array operator setter should work as expected."
    );
}

// @godot-test: [Vector2i] Clamp method
#[test]
fn cpp_doctest_clamp_method() {
    let vector = Vector2i::new(10, 10);
    assert!(
        Vector2i::new(-5, 15).clamp(Vector2i::default(), vector) == Vector2i::new(0, 10),
        "Vector2i clamp should work as expected."
    );
    assert!(
        vector.clamp(Vector2i::new(0, 15), Vector2i::new(5, 20)) == Vector2i::new(5, 15),
        "Vector2i clamp should work as expected."
    );
}

// @godot-test: [Vector2i] Length methods
#[test]
#[allow(clippy::excessive_precision)]
fn cpp_doctest_length_methods() {
    let vector1 = Vector2i::new(10, 10);
    let vector2 = Vector2i::new(20, 30);
    assert!(
        vector1.length_squared() == 200,
        "Vector2i length_squared should work as expected and return exact result."
    );
    check_approx(vector1.length(), 10.0 * Math::SQRT2);
    assert!(
        vector2.length_squared() == 1300,
        "Vector2i length_squared should work as expected and return exact result."
    );
    check_approx(vector2.length(), 36.05551275463989293119);
    assert!(
        vector1.distance_squared_to(vector2) == 500,
        "Vector2i distance_squared_to should work as expected and return exact result."
    );
    check_approx(vector1.distance_to(vector2), 22.36067977499789696409);
}

// @godot-test: [Vector2i] Operators
#[test]
fn cpp_doctest_operators() {
    let vector1 = Vector2i::new(5, 9);
    let vector2 = Vector2i::new(2, 3);

    assert!(
        (vector1 + vector2) == Vector2i::new(7, 12),
        "Vector2i addition with integers should give exact results."
    );
    assert!(
        (vector1 - vector2) == Vector2i::new(3, 6),
        "Vector2i subtraction with integers should give exact results."
    );
    assert!(
        (vector1 * vector2) == Vector2i::new(10, 27),
        "Vector2i multiplication with integers should give exact results."
    );
    assert!(
        (vector1 / vector2) == Vector2i::new(2, 3),
        "Vector2i division with integers should give exact results."
    );

    assert!(
        (vector1 * 2) == Vector2i::new(10, 18),
        "Vector2i multiplication with integers should give exact results."
    );
    assert!(
        (vector1 / 2) == Vector2i::new(2, 4),
        "Vector2i division with integers should give exact results."
    );

    assert!(
        Vector2::from(vector1) == Vector2::new(5.0, 9.0),
        "Vector2i cast to Vector2 should work as expected."
    );
    assert!(
        Vector2::from(vector2) == Vector2::new(2.0, 3.0),
        "Vector2i cast to Vector2 should work as expected."
    );
    assert!(
        Vector2i::from(Vector2::new(r(1.1), r(2.9))) == Vector2i::new(1, 2),
        "Vector2i constructed from Vector2 should work as expected."
    );
}

// @godot-test: [Vector2i] Other methods
#[test]
#[allow(clippy::unnecessary_cast)] // `real_t` is `f64` in double precision
fn cpp_doctest_other_methods() {
    let vector = Vector2i::new(1, 3);
    check_approx(
        vector.aspect() as f64,
        (1.0 as real_t / 3.0 as real_t) as f64,
    );

    assert!(
        vector.min(Vector2i::new(3, 2)) == Vector2i::new(1, 2),
        "Vector2i min should return expected value."
    );

    assert!(
        vector.max(Vector2i::new(5, 2)) == Vector2i::new(5, 3),
        "Vector2i max should return expected value."
    );

    assert!(
        vector.snapped(Vector2i::new(4, 2)) == Vector2i::new(0, 4),
        "Vector2i snapped should work as expected."
    );
}

// @godot-test: [Vector2i] Abs and sign methods
#[test]
fn cpp_doctest_abs_and_sign_methods() {
    let vector1 = Vector2i::new(1, 3);
    let vector2 = Vector2i::new(1, -3);
    assert!(
        vector1.abs() == vector1,
        "Vector2i abs should work as expected."
    );
    assert!(
        vector2.abs() == vector1,
        "Vector2i abs should work as expected."
    );

    assert!(
        vector1.sign() == Vector2i::new(1, 1),
        "Vector2i sign should work as expected."
    );
    assert!(
        vector2.sign() == Vector2i::new(1, -1),
        "Vector2i sign should work as expected."
    );
}

// @godot-test: [Vector2i] Division and modulo by -1
#[test]
#[allow(clippy::modulo_one)] // `% -1` is what this TEST_CASE checks
fn cpp_doctest_division_and_modulo_by_minus_one() {
    // `INT32_MIN / -1` overflows the quotient. That is undefined behavior, and on x86
    // it traps at the hardware level rather than wrapping.
    let overflowing = Vector2i::new(i32::MIN, 0);
    let minus_one_v = Vector2i::new(-1, 1);

    assert!(
        overflowing / minus_one_v == Vector2i::new(i32::MIN, 0),
        "Vector2i division of INT32_MIN by -1 should wrap instead of overflowing."
    );
    assert!(
        overflowing / -1 == Vector2i::new(i32::MIN, 0),
        "Vector2i division of INT32_MIN by the -1 scalar should wrap instead of overflowing."
    );
    assert!(
        overflowing % minus_one_v == Vector2i::new(0, 0),
        "Vector2i modulo of INT32_MIN by -1 should be zero instead of overflowing."
    );
    assert!(
        overflowing % -1 == Vector2i::new(0, 0),
        "Vector2i modulo of INT32_MIN by the -1 scalar should be zero instead of overflowing."
    );

    let mut assigned = overflowing;
    assigned /= -1;
    assert!(
        assigned == Vector2i::new(i32::MIN, 0),
        "Vector2i division assignment by -1 should wrap instead of overflowing."
    );
    assigned = overflowing;
    assigned %= -1;
    assert!(
        assigned == Vector2i::new(0, 0),
        "Vector2i modulo assignment by -1 should be zero instead of overflowing."
    );

    // Values that do not overflow must keep their ordinary results.
    let ordinary = Vector2i::new(10, -20);
    assert!(
        ordinary / -1 == Vector2i::new(-10, 20),
        "Vector2i division by -1 should still negate when the quotient fits."
    );
    assert!(
        ordinary % -1 == Vector2i::new(0, 0),
        "Vector2i modulo by -1 should still be zero when the quotient fits."
    );
}
