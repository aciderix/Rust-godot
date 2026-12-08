//! Parity tests for unit core/core_globals.
//! Golden: port/golden/core__core_globals/defaults.json (standalone C++ oracle
//! port/oracle/standalone/core__core_globals.cpp): initial value of each flag.
// @godot-unit: core/core_globals

use core::sync::atomic::Ordering;
use gd_core::core_globals::CoreGlobals;
use gd_parity::{as_bool, as_list, golden};

#[test]
fn initial_values_match_cpp() {
    let g = golden("core/core_globals", "defaults");
    let exp: Vec<bool> = as_list(&g["value"]).iter().map(as_bool).collect();
    let got = [
        CoreGlobals::leak_reporting_enabled.load(Ordering::Relaxed),
        CoreGlobals::print_line_enabled.load(Ordering::Relaxed),
        CoreGlobals::print_error_enabled.load(Ordering::Relaxed),
        CoreGlobals::print_ready.load(Ordering::Relaxed),
    ];
    assert_eq!(got.as_slice(), exp.as_slice());
}
