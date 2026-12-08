//! Parity tests for unit core/error/error_list.
//! Goldens: port/golden/core__error__error_list/ (C++ oracle: port/oracle/project/units/core__error__error_list.gd).
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/error/error_list

use gd_core::error::{ERROR_NAMES, Error};
use gd_parity::{as_int, as_list, as_string, golden};

const UNIT: &str = "core/error/error_list";

fn mechanical_camel(cpp: &str) -> String {
    cpp.split('_')
        .map(|p| {
            let p = p.to_ascii_lowercase();
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

#[test]
fn error_values_and_names_match_cpp() {
    let g = golden(UNIT, "error_values_and_names");
    let rows = as_list(&g["value"]);
    assert_eq!(
        rows.len(),
        Error::COUNT,
        "every enumerator before ERR_MAX is exported by the oracle"
    );
    for (i, row) in rows.iter().enumerate() {
        let cols = as_list(row);
        let cpp_name = as_string(&cols[0]);
        let value = as_int(&cols[1]);
        let desc = as_string(&cols[2]);
        let e = Error::ALL[i];
        assert_eq!(e as i64, value, "value of {cpp_name}");
        assert_eq!(
            format!("{e:?}"),
            mechanical_camel(&cpp_name),
            "ADR-0005 name of {cpp_name}"
        );
        assert_eq!(Error::from_i32(value as i32), Some(e));
        assert_eq!(ERROR_NAMES[i], desc, "error_names[{cpp_name}]");
        assert_eq!(e.name(), Some(desc.as_str()));
    }
}

#[test]
fn err_max_is_the_count() {
    assert_eq!(Error::ErrMax as usize, ERROR_NAMES.len());
    assert_eq!(Error::ErrMax.name(), None);
    assert_eq!(Error::from_i32(-1), None);
    assert_eq!(Error::from_i32(Error::COUNT as i32 + 1), None);
}

#[test]
fn out_of_range_lookup_matches_cpp_guard() {
    // error_string() (core/variant/variant_utility) guards the table; the Rust
    // table accessor must refuse the same indices.
    let g = golden(UNIT, "error_string_out_of_range");
    for v in as_list(&g["value"]) {
        assert_eq!(as_string(v), "(invalid error code)");
    }
    assert!(ERROR_NAMES.get(Error::COUNT).is_none());
}
