//! Parity tests for unit core/templates/pair.
//! Goldens: port/golden/core__templates__pair/ (standalone C++ oracle
//! port/oracle/standalone/core__templates__pair.cpp): every operator on all
//! combinations of {-1, 0, -0, 1, NaN}² pairs. No C++ doctest for this unit.
// @godot-unit: core/templates/pair

use gd_core::templates::pair::{KeyValue, KeyValueSort, Pair, PairSort};
use gd_core::typedefs::{Compare, is_zero_constructible_v};
use gd_parity::{Value, as_bool, as_float, as_int, as_list, assert_f64_bits, golden};

const UNIT: &str = "core/templates/pair";

fn rows(case: &str) -> Vec<Vec<Value>> {
    as_list(&golden(UNIT, case)["value"])
        .iter()
        .map(|r| as_list(r).clone())
        .collect()
}

fn pf(v: &Value) -> (f64, f64) {
    let l = as_list(v);
    (as_float(&l[0]), as_float(&l[1]))
}

fn check_ops<T: PartialOrd + core::fmt::Debug>(r: &[Value], a: T, b: T) {
    let got = [a == b, a != b, a < b, a <= b, a > b, a >= b];
    let exp: Vec<bool> = r[2..8].iter().map(as_bool).collect();
    assert_eq!(
        got.as_slice(),
        exp.as_slice(),
        "== != < <= > >= for {a:?} vs {b:?}"
    );
}

#[test]
fn pair_f64_operators_match_cpp() {
    let rows = rows("pair_f64_ops");
    assert_eq!(rows.len(), 625);
    for r in &rows {
        let (a, b) = (pf(&r[0]), pf(&r[1]));
        check_ops(r, Pair::new(a.0, a.1), Pair::new(b.0, b.1));
    }
}

#[test]
fn pair_i64_operators_match_cpp() {
    for r in rows("pair_i64_ops") {
        let (a, b) = (as_list(&r[0]), as_list(&r[1]));
        let a = Pair::new(as_int(&a[0]), as_int(&a[1]));
        let b = Pair::new(as_int(&b[0]), as_int(&b[1]));
        check_ops(&r, a, b);
        // Total order: Ord agrees with the C++ operators.
        assert_eq!(a.cmp(&b) == core::cmp::Ordering::Less, as_bool(&r[4]));
    }
}

#[test]
fn keyvalue_f64_operators_match_cpp() {
    for r in rows("keyvalue_f64_ops") {
        let (a, b) = (pf(&r[0]), pf(&r[1]));
        check_ops(&r, KeyValue::new(a.0, a.1), KeyValue::new(b.0, b.1));
    }
}

#[test]
fn sort_comparators_match_cpp() {
    for r in rows("pair_sort_f64") {
        let (a, b) = (pf(&r[0]), pf(&r[1]));
        assert_eq!(
            PairSort.compare(&Pair::new(a.0, a.1), &Pair::new(b.0, b.1)),
            as_bool(&r[2]),
            "PairSort {a:?} {b:?}"
        );
    }
    for r in rows("keyvalue_sort_f64") {
        let (a, b) = (pf(&r[0]), pf(&r[1]));
        let (ka, kb) = (KeyValue::new(a.0, a.1), KeyValue::new(b.0, b.1));
        assert_eq!(
            KeyValueSort.compare(&ka, &kb),
            as_bool(&r[2]),
            "KeyValueSort {a:?} {b:?}"
        );
    }
}

#[test]
fn defaults_and_zero_constructibility_match_cpp() {
    let g = golden(UNIT, "default");
    let v = as_list(&g["value"]);
    let d: Pair<i64, f64> = Pair::default();
    assert_eq!(d.first, as_int(&v[0]));
    assert_f64_bits(d.second, as_float(&v[1]), "Pair default second");
    assert_eq!(is_zero_constructible_v::<Pair<i32, f32>>(), as_bool(&v[2]));
    assert_eq!(
        is_zero_constructible_v::<KeyValue<i32, f32>>(),
        as_bool(&v[3])
    );
}

#[test]
fn keyvalue_from_pair_and_key_access() {
    let kv: KeyValue<i32, &str> = Pair::new(3, "x").into();
    assert_eq!(*kv.key(), 3);
    assert_eq!(kv.value, "x");
    let mut kv2 = kv.clone();
    kv2.value = "y";
    assert_eq!(kv2.into_parts(), (3, "y"));
}
