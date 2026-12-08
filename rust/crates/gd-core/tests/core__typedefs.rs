//! Parity tests for unit core/typedefs.
//! Goldens: port/golden/core__typedefs/ (C++ oracle module:
//! port/oracle/cpp_modules/port_oracle/tests/test_oracle_core_typedefs.h).
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/typedefs

use gd_core::typedefs::*;
use gd_parity::{Value, as_float, as_int, as_list, as_u64, assert_f64_bits, golden};

const UNIT: &str = "core/typedefs";

fn rows(case: &str) -> Vec<Vec<Value>> {
    let g = golden(UNIT, case);
    let rows: Vec<Vec<Value>> = as_list(&g["value"])
        .iter()
        .map(|r| as_list(r).clone())
        .collect();
    assert!(!rows.is_empty(), "{case}: empty golden");
    rows
}

#[test]
fn sign_f64_matches_cpp() {
    for r in rows("sign_f64") {
        let (a, e) = (as_float(&r[0]), as_float(&r[1]));
        assert_f64_bits(SIGN(a), e, &format!("SIGN({a:?})"));
    }
}

#[test]
fn sign_i64_matches_cpp() {
    for r in rows("sign_i64") {
        assert_eq!(
            SIGN(as_int(&r[0])),
            as_int(&r[1]),
            "SIGN({})",
            as_int(&r[0])
        );
    }
}

#[test]
fn min_max_f64_match_cpp() {
    for r in rows("min_f64") {
        let (a, b) = (as_float(&r[0]), as_float(&r[1]));
        assert_f64_bits(MIN(a, b), as_float(&r[2]), &format!("MIN({a:?}, {b:?})"));
    }
    for r in rows("max_f64") {
        let (a, b) = (as_float(&r[0]), as_float(&r[1]));
        assert_f64_bits(MAX(a, b), as_float(&r[2]), &format!("MAX({a:?}, {b:?})"));
    }
}

#[test]
fn clamp_f64_matches_cpp() {
    for r in rows("clamp_f64") {
        let (a, b, c) = (as_float(&r[0]), as_float(&r[1]), as_float(&r[2]));
        assert_f64_bits(
            CLAMP(a, b, c),
            as_float(&r[3]),
            &format!("CLAMP({a:?}, {b:?}, {c:?})"),
        );
    }
}

#[test]
fn min_max_clamp_i64_match_cpp() {
    for r in rows("min_i64") {
        let (a, b) = (as_int(&r[0]), as_int(&r[1]));
        assert_eq!(MIN(a, b), as_int(&r[2]), "MIN({a}, {b})");
    }
    for r in rows("max_i64") {
        let (a, b) = (as_int(&r[0]), as_int(&r[1]));
        assert_eq!(MAX(a, b), as_int(&r[2]), "MAX({a}, {b})");
    }
    for r in rows("clamp_i64") {
        let (a, b, c) = (as_int(&r[0]), as_int(&r[1]), as_int(&r[2]));
        assert_eq!(CLAMP(a, b, c), as_int(&r[3]), "CLAMP({a}, {b}, {c})");
    }
}

#[test]
fn bswap_matches_cpp() {
    for r in rows("bswap16") {
        assert_eq!(BSWAP16(as_u64(&r[0]) as u16) as u64, as_u64(&r[1]));
    }
    for r in rows("bswap32") {
        assert_eq!(BSWAP32(as_u64(&r[0]) as u32) as u64, as_u64(&r[1]));
    }
    for r in rows("bswap64") {
        assert_eq!(BSWAP64(as_u64(&r[0])), as_u64(&r[1]));
    }
    const { assert!(BSWAP32(0x1122_3344) == 0x4433_2211) };
}

#[test]
fn sign_f32_and_unsigned_follow_cpp_template() {
    // Same template, other instantiations: NaN and -0.0 give +0.
    assert_eq!(SIGN(f32::NAN).to_bits(), 0.0f32.to_bits());
    assert_eq!(SIGN(-0.0f32).to_bits(), 0.0f32.to_bits());
    assert_eq!(SIGN(-3.0f32), -1.0);
    assert_eq!(SIGN(7u32), 1);
    assert_eq!(SIGN(0u8), 0);
    // MIN/MAX keep C++ operand order with NaN: MIN(0, NaN) = NaN, MIN(NaN, 0) = 0.
    assert!(MIN(0.0f32, f32::NAN).is_nan());
    assert_eq!(MIN(f32::NAN, 0.0f32), 0.0);
}

#[test]
fn comparator_is_less_than() {
    let c = Comparator::<i32>::new();
    assert!(c.compare(&1, &2));
    assert!(!c.compare(&2, &2));
    assert!(!c.compare(&3, &2));
    let cf = Comparator::<f64>::default();
    assert!(!cf.compare(&f64::NAN, &0.0));
    assert!(!cf.compare(&0.0, &f64::NAN));
    let cs = Comparator::<str>::new();
    assert!(cs.compare("a", "b"));
}

#[test]
fn global_lock_is_recursive_and_scoped() {
    _global_lock();
    _global_lock();
    {
        gd_core::global_lock_function!();
        let _nested = _GlobalLock::new();
    }
    _global_unlock();
    _global_unlock();
    // Another thread can now take it.
    std::thread::spawn(|| {
        let _l = _GlobalLock::new();
    })
    .join()
    .unwrap();
}

#[cfg(feature = "threads")]
#[test]
fn global_lock_excludes_other_threads() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let held = Arc::new(AtomicBool::new(false));
    let g = _GlobalLock::new();
    let h = held.clone();
    let t = std::thread::spawn(move || {
        let _l = _GlobalLock::new();
        h.store(true, Ordering::SeqCst);
    });
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(
        !held.load(Ordering::SeqCst),
        "other thread got the global lock while held"
    );
    drop(g);
    t.join().unwrap();
    assert!(held.load(Ordering::SeqCst));
}

#[test]
fn misc_definitions() {
    assert_eq!(MAX_RECURSION, 100);
    assert!(likely(true) && !likely(false) && unlikely(true) && !unlikely(false));
    assert_eq!(CAST_INT_TO_UCHAR_PTR(16) as usize, 16);
    assert!(is_zero_constructible_v::<u64>());
    assert!(is_zero_constructible_v::<*const u8>());
    assert!(is_zero_constructible_v::<[f32; 4]>());
}
