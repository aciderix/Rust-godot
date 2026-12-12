//! Parity tests for unit core/templates/rid.
//! The 5 `[RID]` doctest TEST_CASEs of tests/core/templates/test_rid.cpp are `cpp_doctest_*`
//! (its `[RID_Owner] Thread safety` case belongs to core/templates/rid_owner:
//! port/test_map.toml `[cases]`).
//! Goldens: port/golden/core__templates__rid/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__rid.cpp.
// @godot-unit: core/templates/rid

use gd_core::templates::hashfuncs::{HashMapComparatorDefault, HashMapHasherDefault};
use gd_core::templates::rid::RID;
use gd_core::typedefs::is_zero_constructible_v;
use gd_parity::{Value, as_bool, as_list, as_u64, golden};

const UNIT: &str = "core/templates/rid";

// --- doctests (tests/core/templates/test_rid.cpp) -----------------------------------------

// @godot-test: [RID] Default Constructor
#[test]
fn cpp_doctest_default_constructor() {
    let rid = RID::default();

    assert!(rid.get_id() == 0);
}

// @godot-test: [RID] Factory method
#[test]
fn cpp_doctest_factory_method() {
    let rid = RID::from_uint64(1);

    assert!(rid.get_id() == 1);
}

// @godot-test: [RID] Operators
#[test]
#[allow(clippy::nonminimal_bool)] // the C++ CHECK / CHECK_FALSE, one for one
fn cpp_doctest_operators() {
    let rid = RID::from_uint64(1);

    let rid_zero = RID::from_uint64(0);
    let rid_one = RID::from_uint64(1);
    let rid_two = RID::from_uint64(2);

    assert!(!(rid == rid_zero));
    assert!(rid == rid_one);
    assert!(!(rid == rid_two));

    assert!(!(rid < rid_zero));
    assert!(!(rid < rid_one));
    assert!(rid < rid_two);

    assert!(!(rid <= rid_zero));
    assert!(rid <= rid_one);
    assert!(rid <= rid_two);

    assert!(rid > rid_zero);
    assert!(!(rid > rid_one));
    assert!(!(rid > rid_two));

    assert!(rid >= rid_zero);
    assert!(rid >= rid_one);
    assert!(!(rid >= rid_two));

    assert!(rid != rid_zero);
    assert!(!(rid != rid_one));
    assert!(rid != rid_two);
}

// @godot-test: [RID] 'is_valid' & 'is_null'
#[test]
fn cpp_doctest_is_valid_and_is_null() {
    let rid_zero = RID::from_uint64(0);
    let rid_one = RID::from_uint64(1);

    assert!(!rid_zero.is_valid());
    assert!(rid_zero.is_null());

    assert!(rid_one.is_valid());
    assert!(!rid_one.is_null());
}

// @godot-test: [RID] 'get_local_index'
#[test]
fn cpp_doctest_get_local_index() {
    assert!(RID::from_uint64(1).get_local_index() == 1);
    assert!(RID::from_uint64(4_294_967_295).get_local_index() == 4_294_967_295);
    assert!(RID::from_uint64(4_294_967_297).get_local_index() == 1);
}

// --- oracle cases ---------------------------------------------------------------------------

fn value(case: &str) -> Vec<Value> {
    as_list(&golden(UNIT, case)["value"]).clone()
}

#[test]
fn ids_match_cpp() {
    let rows = value("ids");
    assert_eq!(rows.len(), 8);
    for r in rows {
        let r = as_list(&r);
        let v = as_u64(&r[0]);
        let rid = RID::from_uint64(v);
        assert_eq!(rid.is_valid(), as_bool(&r[1]), "{v}");
        assert_eq!(rid.is_null(), as_bool(&r[2]), "{v}");
        assert_eq!(rid.get_local_index() as u64, as_u64(&r[3]), "{v}");
        assert_eq!(rid.get_id(), as_u64(&r[4]), "{v}");
        assert_eq!(rid.hash() as u64, as_u64(&r[5]), "{v}");
        assert_eq!(
            HashMapHasherDefault::hash(&rid) as u64,
            as_u64(&r[6]),
            "{v}"
        );
    }
}

#[test]
fn comparisons_match_cpp() {
    const IDS: [u64; 8] = [
        0,
        1,
        2,
        0xffffffff,
        0x100000000,
        0x100000001,
        0x8000000000000000,
        0xffffffffffffffff,
    ];
    let exp = value("comparisons");
    let mut k = 0;
    for x in IDS {
        for y in IDS {
            let (a, b) = (RID::from_uint64(x), RID::from_uint64(y));
            let e = as_list(&exp[k]);
            k += 1;
            let got = [
                a == b,
                a != b,
                a < b,
                a <= b,
                a > b,
                a >= b,
                HashMapComparatorDefault::<RID>::compare(&a, &b),
            ];
            let want: Vec<bool> = e.iter().map(as_bool).collect();
            assert_eq!(got.to_vec(), want, "{x} vs {y}");
        }
    }
    assert_eq!(k, exp.len());
}

#[test]
fn default_matches_cpp() {
    let exp = value("default");
    let def = RID::default();
    assert_eq!(def.get_id(), as_u64(&exp[0]));
    assert_eq!(def.is_null(), as_bool(&exp[1]));
    assert_eq!(is_zero_constructible_v::<RID>(), as_bool(&exp[2]));
    assert_eq!(RID::new(), def);
}
