//! Parity tests for unit core/variant/variant_deep_duplicate.
//! Golden: port/golden/core__variant__variant_deep_duplicate/ from the standalone C++ oracle
//! port/oracle/standalone/core__variant__variant_deep_duplicate.cpp.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/variant/variant_deep_duplicate

use gd_core::templates::hashfuncs::HashMapHasherDefault;
use gd_core::variant::variant_deep_duplicate::ResourceDeepDuplicateMode as M;
use gd_parity::{as_bool, as_int, as_list, as_u64, golden};

#[test]
fn values_match_cpp() {
    let v = as_list(&golden("core/variant/variant_deep_duplicate", "values")["value"]).clone();
    let all = [
        M::ResourceDeepDuplicateNone,
        M::ResourceDeepDuplicateInternal,
        M::ResourceDeepDuplicateAll,
        M::ResourceDeepDuplicateMax,
    ];
    let got: Vec<(i64, u64)> = all
        .iter()
        .map(|m| (m.0 as i64, HashMapHasherDefault::hash(m) as u64))
        .collect();
    let exp: Vec<(i64, u64)> = as_list(&v[0])
        .iter()
        .map(|r| {
            let r = as_list(r);
            (as_int(&r[0]), as_u64(&r[1]))
        })
        .collect();
    assert_eq!(got, exp);
    assert_eq!(size_of::<M>() as i64, as_int(&v[1]));
    assert!(!as_bool(&v[2]), "unsigned underlying type");
}
