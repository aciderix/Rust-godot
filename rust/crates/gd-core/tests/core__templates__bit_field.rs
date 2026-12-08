//! Parity tests for unit core/templates/bit_field.
//! Goldens: port/golden/core__templates__bit_field/ (standalone C++ oracle
//! port/oracle/standalone/core__templates__bit_field.cpp). No C++ doctest.
// @godot-unit: core/templates/bit_field

use gd_core::templates::bit_field::{BitField, BitFieldEnum};
use gd_core::typedefs::is_zero_constructible_v;
use gd_parity::{
    Value, as_bool, as_float, as_int, as_list, as_string, as_u64, assert_f64_bits, golden,
};

const UNIT: &str = "core/templates/bit_field";

/// The oracle's `enum TestFlags` (unscoped, underlying type int).
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
struct TestFlags(i32);

impl BitFieldEnum for TestFlags {
    fn to_u64(self) -> u64 {
        self.0 as u64
    }
    fn from_u64(value: u64) -> Self {
        TestFlags(value as i32)
    }
}

fn rows(case: &str) -> Vec<Vec<Value>> {
    as_list(&golden(UNIT, case)["value"])
        .iter()
        .map(|r| as_list(r).clone())
        .collect()
}

#[test]
fn flag_operations_match_cpp() {
    for r in rows("ops") {
        let head = as_list(&r[0]);
        let (a, b) = (as_int(&head[0]), as_int(&head[1]));
        let x = BitField::<TestFlags>::from_arithmetic(a);
        let y = BitField::<TestFlags>::from_arithmetic(b);
        let ctx = format!("a={a} b={b}");
        assert_eq!(x.has_flag(y), as_bool(&head[2]), "has_flag {ctx}");
        assert_eq!(x.is_empty(), as_bool(&head[3]), "is_empty {ctx}");
        assert_eq!(
            x.get_combined(y).bits(),
            as_u64(&head[4]),
            "get_combined {ctx}"
        );
        assert_eq!(x.get_shared(y).bits(), as_u64(&head[5]), "get_shared {ctx}");
        assert_eq!(
            x.get_different(y).bits(),
            as_u64(&head[6]),
            "get_different {ctx}"
        );
        let mut s = x;
        s.set_flag(y);
        assert_eq!(s.bits(), as_u64(&r[1]), "set_flag {ctx}");
        let mut c = x;
        c.clear_flag(y);
        assert_eq!(c.bits(), as_u64(&r[2]), "clear_flag {ctx}");
    }
}

#[test]
fn conversions_match_cpp() {
    for r in rows("conversions") {
        let a = as_int(&r[0]);
        let x = BitField::<TestFlags>::from_arithmetic(a);
        assert_eq!(x.to_arithmetic::<u64>(), as_u64(&r[1]), "u64 {a}");
        assert_eq!(x.to_arithmetic::<i64>(), as_int(&r[2]), "i64 {a}");
        assert_eq!(x.to_arithmetic::<i32>() as i64, as_int(&r[3]), "i32 {a}");
        assert_eq!(x.to_arithmetic::<u32>() as u64, as_u64(&r[4]), "u32 {a}");
        assert_eq!(x.to_arithmetic::<i8>() as i64, as_int(&r[5]), "i8 {a}");
        assert_eq!(x.to_arithmetic::<bool>(), as_bool(&r[6]), "bool {a}");
        assert_f64_bits(
            x.to_arithmetic::<f64>(),
            as_float(&r[7]),
            &format!("f64 {a}"),
        );
        assert_eq!(x.to_enum().0 as i64, as_int(&r[8]), "operator T {a}");
    }
}

#[test]
fn constructors_match_cpp() {
    for r in rows("constructors") {
        let kind = as_string(&r[0]);
        let expected = as_u64(&r[2]);
        let got = match kind.as_str() {
            "i32" => BitField::<TestFlags>::from_arithmetic(as_int(&r[1]) as i32).bits(),
            "u32" => BitField::<TestFlags>::from_arithmetic(as_u64(&r[1]) as u32).bits(),
            "f64" => BitField::<TestFlags>::from_arithmetic(as_float(&r[1])).bits(),
            "enum" => BitField::from(TestFlags(as_int(&r[1]) as i32)).bits(),
            k => panic!("unknown constructor kind {k}"),
        };
        assert_eq!(got, expected, "BitField({kind} {:?})", r[1]);
    }
}

#[test]
fn default_and_zero_constructible() {
    let g = golden(UNIT, "default");
    let v = as_list(&g["value"]);
    assert_eq!(BitField::<TestFlags>::default().bits(), as_u64(&v[0]));
    assert_eq!(
        is_zero_constructible_v::<BitField<TestFlags>>(),
        as_bool(&v[1])
    );
    let mut f = BitField::from(TestFlags(5));
    assert!(f.has_flag(TestFlags(4)));
    f.clear();
    assert!(f.is_empty());
}
