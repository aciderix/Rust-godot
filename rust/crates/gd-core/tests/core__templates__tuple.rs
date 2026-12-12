//! Parity tests for unit core/templates/tuple (Rust tuples, ADR-0014 §4).
//! Golden: port/golden/core__templates__tuple/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__tuple.cpp.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/templates/tuple

use gd_core::templates::tuple::{tuple_get, tuple_get_mut};
use gd_core::typedefs::{is_zero_constructible, is_zero_constructible_v};
use gd_parity::{as_bool, as_int, as_list, as_string, assert_f32_bits, golden};

/// A type that is not zero-constructible (the C++ `NotTrivial`, whose constructor sets 7).
struct NotTrivial;
// SAFETY: VALUE is false.
unsafe impl is_zero_constructible for NotTrivial {
    const VALUE: bool = false;
}

#[test]
fn tuples_match_cpp() {
    let v = as_list(&golden("core/templates/tuple", "tuples")["value"]).clone();
    let mut t: (i32, f32, u8, i64, String) = (1, 2.5, 255, -7, "abc".to_owned());
    assert_eq!(*tuple_get::<0, _>(&t) as i64, as_int(&v[0]));
    assert_f32_bits(*tuple_get::<1, _>(&t), gd_parity::as_float(&v[1]), "get<1>");
    assert_eq!(*tuple_get::<2, _>(&t) as i64, as_int(&v[2]));
    assert_eq!(*tuple_get::<3, _>(&t), as_int(&v[3]));
    assert_eq!(*tuple_get::<4, _>(&t), as_string(&v[4]));
    *tuple_get_mut::<1, _>(&mut t) = 3.75;
    *tuple_get_mut::<3, _>(&mut t) += 10;
    tuple_get_mut::<4, _>(&mut t).push('d');
    let ct = &t;
    assert_f32_bits(
        *tuple_get::<1, _>(ct),
        gd_parity::as_float(&v[5]),
        "get<1> after write",
    );
    assert_eq!(*tuple_get::<3, _>(ct), as_int(&v[6]));
    assert_eq!(*tuple_get::<4, _>(ct), as_string(&v[7]));
    let z: (i32, f32) = Default::default();
    assert_eq!(*tuple_get::<0, _>(&z) as i64, as_int(&v[8]));
    assert_f32_bits(
        *tuple_get::<1, _>(&z),
        gd_parity::as_float(&v[9]),
        "zero float",
    );
    let big = (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16);
    assert_eq!(*tuple_get::<7, _>(&big) as i64, as_int(&v[10]));
    assert_eq!(*tuple_get::<15, _>(&big) as i64, as_int(&v[11]));
    assert_eq!(is_zero_constructible_v::<(i32, f32)>(), as_bool(&v[12]));
    assert_eq!(is_zero_constructible_v::<()>(), as_bool(&v[13]));
    assert_eq!(
        is_zero_constructible_v::<(i32, NotTrivial)>(),
        as_bool(&v[14])
    );
}
