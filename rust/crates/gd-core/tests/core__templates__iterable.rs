//! Parity tests for unit core/templates/iterable.
//! Golden: port/golden/core__templates__iterable/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__iterable.cpp (pointer ranges).
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/templates/iterable

use gd_core::templates::iterable::Iterable;
use gd_parity::{as_int, as_list, golden};

const DATA: [i32; 8] = [3, 1, 4, 1, 5, 9, 2, 6];

fn collect(it: &mut Iterable<*const i32>) -> Vec<i64> {
    let mut out = Vec::new();
    let (mut p, e) = (it.begin(), it.end());
    while p != e {
        // SAFETY: within `DATA`.
        unsafe {
            out.push(*p as i64);
            p = p.add(1);
        }
    }
    out
}

#[test]
fn ranges_match_cpp() {
    let v = as_list(&golden("core/templates/iterable", "ranges")["value"]).clone();
    let base = DATA.as_ptr();
    // SAFETY: offsets within `DATA`.
    let (b, e) = unsafe { (base.add(1), base.add(6)) };
    let mut by_copy = Iterable::from_refs(&b, &e);
    // SAFETY: as above.
    let mut by_move = Iterable::new(base, unsafe { base.add(8) });
    let ints = |x: &gd_parity::Value| as_list(x).iter().map(as_int).collect::<Vec<i64>>();
    assert_eq!(collect(&mut by_copy), ints(&v[0]));
    assert_eq!(collect(&mut by_move), ints(&v[1]));
    // begin() / end() return copies: the range is unchanged.
    // SAFETY: both ends of the same array.
    unsafe {
        assert_eq!(
            by_move.end().offset_from(by_move.begin()) as i64,
            as_int(&v[2])
        );
        assert_eq!(
            by_copy.end().offset_from(by_copy.begin()) as i64,
            as_int(&v[3])
        );
    }
}
