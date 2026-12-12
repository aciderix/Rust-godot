//! Parity tests for unit core/string/ucaps.
//! Goldens: port/golden/core__string__ucaps/ from the standalone C++ oracle
//! port/oracle/standalone/core__string__ucaps.cpp: the lengths, both tables, every code
//! point below 0x20000 that `_find_upper` / `_find_lower` change, and other inputs.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/string/ucaps

use gd_core::string::ucaps::{
    _find_lower, _find_upper, LTU_LEN, UTL_LEN, caps_table, reverse_caps_table,
};
use gd_parity::{Value, as_int, as_list, golden};

const UNIT: &str = "core/string/ucaps";

fn rows(case: &str) -> Vec<Vec<i64>> {
    as_list(&golden(UNIT, case)["value"])
        .iter()
        .map(|r: &Value| as_list(r).iter().map(as_int).collect())
        .collect()
}

#[test]
fn tables_match_cpp() {
    let l: Vec<i64> = as_list(&golden(UNIT, "lengths")["value"])
        .iter()
        .map(as_int)
        .collect();
    assert_eq!(vec![LTU_LEN as i64, UTL_LEN as i64], l);
    let to_rows = |t: &[[i32; 2]]| -> Vec<Vec<i64>> {
        t.iter().map(|p| vec![p[0] as i64, p[1] as i64]).collect()
    };
    assert_eq!(to_rows(&caps_table), rows("caps_table"));
    assert_eq!(to_rows(&reverse_caps_table), rows("reverse_caps_table"));
}

#[test]
fn lookups_match_cpp() {
    let mut changed = Vec::new();
    for c in 0..0x20000 {
        let (up, lo) = (_find_upper(c), _find_lower(c));
        if up != c || lo != c {
            changed.push(vec![c as i64, up as i64, lo as i64]);
        }
    }
    assert_eq!(changed, rows("find_changed"));
    let other: Vec<Vec<i64>> = [-1, -97, 0x10FFFF, 0x7FFFFFFF, i32::MIN]
        .iter()
        .map(|&c| vec![c as i64, _find_upper(c) as i64, _find_lower(c) as i64])
        .collect();
    assert_eq!(other, rows("find_other"));
}
