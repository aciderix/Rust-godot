//! Parity tests for unit core/object/object_id.
//! Goldens: port/golden/core__object__object_id/ from the standalone C++ oracle
//! port/oracle/standalone/core__object__object_id.cpp.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/object/object_id

use gd_core::object::object_id::ObjectID;
use gd_core::templates::hashfuncs::{HashMapComparatorDefault, HashMapHasherDefault};
use gd_core::typedefs::is_zero_constructible_v;
use gd_parity::{Value, as_bool, as_int, as_list, as_u64, golden};

const UNIT: &str = "core/object/object_id";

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
        let id = ObjectID::from_u64(v);
        assert_eq!(id.is_ref_counted(), as_bool(&r[1]), "{v}");
        assert_eq!(id.is_valid(), as_bool(&r[2]), "{v}");
        assert_eq!(id.is_null(), as_bool(&r[3]), "{v}");
        assert_eq!(u64::from(id), as_u64(&r[4]), "{v}");
        assert_eq!(i64::from(id), as_int(&r[5]), "{v}");
        assert_eq!(id.hash() as u64, as_u64(&r[6]), "{v}");
        assert_eq!(HashMapHasherDefault::hash(&id) as u64, as_u64(&r[7]), "{v}");
        assert_eq!(ObjectID::from(v), id);
    }
}

#[test]
fn constructions_match_cpp() {
    let exp = value("constructions");
    let mut a = ObjectID::default();
    let mut got = vec![
        u64::from(ObjectID::new()),
        u64::from(ObjectID::from_i64(-1)),
        u64::from(ObjectID::from_i64(i64::MIN)),
        u64::from(ObjectID::from_i64(42)),
    ];
    a.assign_i64(-2);
    got.push(u64::from(a));
    a.assign_u64(7);
    got.push(u64::from(a));
    let exp_ids: Vec<u64> = exp[..6].iter().map(as_u64).collect();
    assert_eq!(got, exp_ids);
    assert_eq!(ObjectID::from(-1i64), ObjectID::from_i64(-1));
    assert_eq!(is_zero_constructible_v::<ObjectID>(), as_bool(&exp[6]));
}

#[test]
fn comparisons_match_cpp() {
    const IDS: [u64; 8] = [
        0,
        1,
        2,
        12345,
        0x7fffffffffffffff,
        0x8000000000000000,
        0x8000000000000005,
        0xffffffffffffffff,
    ];
    let exp = value("comparisons");
    let mut k = 0;
    for x in IDS {
        for y in IDS {
            let (a, b) = (ObjectID::from_u64(x), ObjectID::from_u64(y));
            let e = as_list(&exp[k]);
            k += 1;
            assert_eq!(a == b, as_bool(&e[0]), "{x} == {y}");
            assert_eq!(a != b, as_bool(&e[1]), "{x} != {y}");
            assert_eq!(a < b, as_bool(&e[2]), "{x} < {y}");
            assert_eq!(
                HashMapComparatorDefault::<ObjectID>::compare(&a, &b),
                as_bool(&e[3])
            );
        }
    }
    assert_eq!(k, exp.len());
}

/// Layout measured by the oracle core__variant__variant.cpp (pilot of ADR-0008): size,
/// alignment and zero-constructibility of ObjectID.
#[test]
fn layout_matches_cpp() {
    let v = value("layout");
    assert_eq!(core::mem::size_of::<ObjectID>() as u64, as_u64(&v[0]));
    assert_eq!(core::mem::align_of::<ObjectID>() as u64, as_u64(&v[1]));
    assert_eq!(is_zero_constructible_v::<ObjectID>(), as_bool(&v[2]));
}
