//! Parity tests for unit core/string/locales.
//! Goldens: port/golden/core__string__locales/ from the standalone C++ oracle
//! port/oracle/standalone/core__string__locales.cpp: every entry of every table, sentinels
//! included (`false` for a `nullptr` entry).
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/string/locales

use gd_core::string::locales::*;
use gd_core::typedefs::char32_t;
use gd_parity::{Value, as_list, as_string, as_u64, golden, tag};

const UNIT: &str = "core/string/locales";

/// `locales` and the four `char32_t` strings of a `NumSystemData`.
type Row = (Option<String>, [Option<Vec<u64>>; 4]);

fn entry(v: &Value) -> Option<String> {
    match tag(v) {
        "bool" => None,
        _ => Some(as_string(v)),
    }
}

fn entry32(v: &Value) -> Option<Vec<u64>> {
    match tag(v) {
        "bool" => None,
        _ => Some(as_list(v).iter().map(as_u64).collect()),
    }
}

fn check<const W: usize>(case: &str, t: &[[Option<&str>; W]]) {
    let exp: Vec<Vec<Option<String>>> = as_list(&golden(UNIT, case)["value"])
        .iter()
        .map(|r| as_list(r).iter().map(entry).collect())
        .collect();
    let got: Vec<Vec<Option<String>>> = t
        .iter()
        .map(|r| r.iter().map(|e| e.map(str::to_owned)).collect())
        .collect();
    assert_eq!(got, exp, "{case}");
}

#[test]
fn tables_match_cpp() {
    check("locale_renames", &locale_renames);
    check("locale_scripts", &locale_scripts);
    check("country_renames", &country_renames);
    check("country_names", &country_names);
    check("language_list", &language_list);
    check("language_script_list", &language_script_list);
    check("locale_variants", &locale_variants);
    check("script_list", &script_list);
    check("plural_rules", &plural_rules);
}

#[test]
fn num_system_data_matches_cpp() {
    let to32 =
        |s: Option<&[char32_t]>| s.map(|s| s.iter().map(|&c| c as u64).collect::<Vec<u64>>());
    let got: Vec<Row> = num_system_data
        .iter()
        .map(|d| {
            (
                d.locales.map(str::to_owned),
                [
                    to32(d.digits),
                    to32(d.percent_sign),
                    to32(d.exp_l),
                    to32(d.exp_u),
                ],
            )
        })
        .collect();
    let exp: Vec<Row> = as_list(&golden(UNIT, "num_system_data")["value"])
        .iter()
        .map(|r| {
            let r = as_list(r);
            (
                entry(&r[0]),
                [
                    entry32(&r[1]),
                    entry32(&r[2]),
                    entry32(&r[3]),
                    entry32(&r[4]),
                ],
            )
        })
        .collect();
    assert_eq!(got, exp);
}
