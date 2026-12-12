//! Parity tests for unit core/string/alt_codes.
//! Goldens: port/golden/core__string__alt_codes/ from the standalone C++ oracle
//! port/oracle/standalone/core__string__alt_codes.cpp (every entry of both tables).
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/string/alt_codes

use gd_core::string::alt_codes::{alt_code_cp1252, alt_code_oem437};
use gd_parity::{as_list, as_u64, golden};

fn table(case: &str) -> Vec<u64> {
    as_list(&golden("core/string/alt_codes", case)["value"])
        .iter()
        .map(as_u64)
        .collect()
}

#[test]
fn tables_match_cpp() {
    let oem: Vec<u64> = alt_code_oem437.iter().map(|&c| c as u64).collect();
    let cp: Vec<u64> = alt_code_cp1252.iter().map(|&c| c as u64).collect();
    assert_eq!(oem, table("oem437"));
    assert_eq!(cp, table("cp1252"));
}
