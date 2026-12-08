//! Parity tests for unit core/math/math_funcs_binary.
//! Goldens: port/golden/core__math__math_funcs_binary/ (standalone C++ oracle
//! port/oracle/standalone/core__math__math_funcs_binary.cpp, engine build flags).
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/math/math_funcs_binary

use gd_core::math::Math;
use gd_parity::{Value, as_bool, as_int, as_list, as_u64, golden};

const UNIT: &str = "core/math/math_funcs_binary";

fn rows(case: &str) -> Vec<Vec<Value>> {
    let rows: Vec<Vec<Value>> = as_list(&golden(UNIT, case)["value"])
        .iter()
        .map(|r| as_list(r).clone())
        .collect();
    assert!(!rows.is_empty(), "{case}: empty golden");
    rows
}

fn check_u64(case: &str, f: impl Fn(u64) -> u64) {
    for r in rows(case) {
        let x = as_u64(&r[0]);
        assert_eq!(f(x), as_u64(&r[1]), "{case}({x})");
    }
}

fn check_u32(case: &str, f: impl Fn(u32) -> u32) {
    for r in rows(case) {
        let x = as_u64(&r[0]) as u32;
        assert_eq!(f(x) as u64, as_u64(&r[1]), "{case}({x})");
    }
}

#[test]
fn u64_overloads_match_cpp() {
    check_u64("next_power_of_2_u64", Math::next_power_of_2);
    check_u64("previous_power_of_2_u64", Math::previous_power_of_2);
    check_u64("closest_power_of_2_u64", Math::closest_power_of_2);
    check_u64("nearest_shift_u64", Math::nearest_shift);
    for r in rows("get_shift_from_power_of_2_u64") {
        let x = as_u64(&r[0]);
        assert_eq!(
            Math::get_shift_from_power_of_2(x) as i64,
            as_int(&r[1]),
            "get_shift_from_power_of_2({x})"
        );
    }
}

#[test]
fn u32_overloads_match_cpp() {
    check_u32("next_power_of_2_u32", Math::next_power_of_2_u32);
    check_u32("previous_power_of_2_u32", Math::previous_power_of_2_u32);
    check_u32("closest_power_of_2_u32", Math::closest_power_of_2_u32);
    check_u32("nearest_shift_u32", Math::nearest_shift_u32);
    for r in rows("get_shift_from_power_of_2_u32") {
        let x = as_u64(&r[0]) as u32;
        assert_eq!(
            Math::get_shift_from_power_of_2_u32(x) as i64,
            as_int(&r[1]),
            "get_shift_from_power_of_2({x}u32)"
        );
    }
}

macro_rules! templated {
    ($name:ident, $t:ty, $sfx:literal, $parse:expr) => {
        #[test]
        fn $name() {
            let parse = $parse;
            for r in rows(concat!("is_power_of_2_", $sfx)) {
                let x: $t = parse(&r[0]);
                assert_eq!(Math::is_power_of_2(x), as_bool(&r[1]), "is_power_of_2({x})");
            }
            for r in rows(concat!("nearest_power_of_2_templated_", $sfx)) {
                let x: $t = parse(&r[0]);
                assert_eq!(
                    Math::nearest_power_of_2_templated(x),
                    parse(&r[1]),
                    "nearest_power_of_2_templated({x})"
                );
            }
            for r in rows(concat!("floor_log2_", $sfx)) {
                let x: $t = parse(&r[0]);
                assert_eq!(Math::floor_log2(x), parse(&r[1]), "floor_log2({x})");
            }
            for r in rows(concat!("get_num_bits_", $sfx)) {
                let x: $t = parse(&r[0]);
                assert_eq!(Math::get_num_bits(x), parse(&r[1]), "get_num_bits({x})");
            }
        }
    };
}
templated!(templates_u64_match_cpp, u64, "u64", |v: &Value| as_u64(v));
templated!(templates_u32_match_cpp, u32, "u32", |v: &Value| as_u64(v)
    as u32);
templated!(templates_i64_match_cpp, i64, "i64", |v: &Value| as_int(v));
templated!(templates_i32_match_cpp, i32, "i32", |v: &Value| as_int(v)
    as i32);

#[test]
fn narrow_types_follow_cpp_integer_promotion() {
    // C++ computes `p_x - 1` in int for (u)int8/16: INT8_MIN is not a power of 2.
    assert!(!Math::is_power_of_2(i8::MIN));
    assert!(!Math::is_power_of_2(i16::MIN));
    assert!(Math::is_power_of_2(64i8));
    assert!(Math::is_power_of_2(128u8));
    assert_eq!(Math::nearest_power_of_2_templated(100u8), 128);
    assert_eq!(Math::nearest_power_of_2_templated(129u8), 0); // wraps, like the C++ narrowing
    assert_eq!(Math::nearest_power_of_2_templated(-7i8), 0);
    assert_eq!(Math::floor_log2(255u8), 8);
    assert_eq!(Math::floor_log2(-3i16), -3);
    // Signed-overflow UB in C++ wraps in Rust.
    assert_eq!(Math::nearest_power_of_2_templated(i32::MIN), i32::MIN); // MIN-1 wraps to MAX, +1 wraps back
    assert_eq!(Math::nearest_power_of_2_templated(0x4000_0001i32), i32::MIN);
    // const-usable overloads.
    const N: u64 = Math::next_power_of_2(1000);
    assert_eq!(N, 1024);
}
