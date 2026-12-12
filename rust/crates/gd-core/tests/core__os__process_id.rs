//! Parity tests for unit core/os/process_id.
//! Golden: port/golden/core__os__process_id/ from the standalone C++ oracle
//! port/oracle/standalone/core__os__process_id.cpp.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/os/process_id

use gd_core::os::process_id::ProcessID;
use gd_parity::{as_bool, as_int, as_list, golden};

#[test]
fn type_matches_cpp() {
    let v = as_list(&golden("core/os/process_id", "type")["value"]).clone();
    assert_eq!(size_of::<ProcessID>() as i64, as_int(&v[0]));
    assert_eq!(ProcessID::MIN < 0, as_bool(&v[1]));
    assert!(as_bool(&v[2]), "int64_t");
    assert_eq!(ProcessID::MIN, as_int(&v[3]));
    assert_eq!(ProcessID::MAX, as_int(&v[4]));
}
