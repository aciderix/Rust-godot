//! Parity tests for unit core/templates/sort_list.
//! Goldens: port/golden/core__templates__sort_list/ (standalone C++ oracle
//! port/oracle/standalone/core__templates__sort_list.cpp): full sorts (ascending
//! and with a custom comparator) and every sub-range of each list, with the
//! resulting forward/backward order (stability, NaN, ±0) and returned head/tail.
//! No C++ doctest for this unit.
// @godot-unit: core/templates/sort_list

use gd_core::templates::sort_list::{SortList, SortListAccess};
use gd_core::typedefs::Compare;
use gd_parity::{Value, as_float, as_int, as_list, golden};
use std::ptr;

const UNIT: &str = "core/templates/sort_list";

struct Node {
    key: f64,
    id: i64,
    prev: *mut Node,
    next: *mut Node,
}

/// `SortList<Node, double, &Node::key, &Node::prev, &Node::next>`.
struct ByKey;

unsafe impl SortListAccess for ByKey {
    type Element = Node;
    type Value = f64;
    unsafe fn value<'a>(e: *mut Node) -> &'a f64 {
        unsafe { &(*e).key }
    }
    unsafe fn prev(e: *mut Node) -> *mut Node {
        unsafe { (*e).prev }
    }
    unsafe fn set_prev(e: *mut Node, p: *mut Node) {
        unsafe { (*e).prev = p }
    }
    unsafe fn next(e: *mut Node) -> *mut Node {
        unsafe { (*e).next }
    }
    unsafe fn set_next(e: *mut Node, p: *mut Node) {
        unsafe { (*e).next = p }
    }
}

#[derive(Default)]
struct Greater;
impl Compare<f64> for Greater {
    fn compare(&self, a: &f64, b: &f64) -> bool {
        a > b
    }
}

/// Mirrors `run<S>()` of the oracle; returns (order, back, head id, tail id).
fn run<C: Compare<f64> + Default>(
    keys: &[f64],
    from: usize,
    to: usize,
) -> (Vec<i64>, Vec<i64>, i64, i64) {
    let mut nodes: Vec<Node> = keys
        .iter()
        .enumerate()
        .map(|(i, &k)| Node {
            key: k,
            id: i as i64,
            prev: ptr::null_mut(),
            next: ptr::null_mut(),
        })
        .collect();
    let base = nodes.as_mut_ptr();
    let n = nodes.len();
    unsafe {
        for i in 0..n {
            (*base.add(i)).prev = if i > 0 {
                base.add(i - 1)
            } else {
                ptr::null_mut()
            };
            (*base.add(i)).next = if i + 1 < n {
                base.add(i + 1)
            } else {
                ptr::null_mut()
            };
        }
        let (mut head, mut tail) = if n == 0 {
            (ptr::null_mut(), ptr::null_mut())
        } else {
            (base.add(from), base.add(to))
        };
        let mut sorter: SortList<ByKey, C> = SortList::default();
        sorter.sort(&mut head, &mut tail);
        let mut first = head;
        while !first.is_null() && !(*first).prev.is_null() {
            first = (*first).prev;
        }
        let (mut order, mut back) = (vec![], vec![]);
        let mut last = ptr::null_mut();
        let mut it = first;
        while !it.is_null() {
            order.push((*it).id);
            last = it;
            it = (*it).next;
        }
        let mut it = last;
        while !it.is_null() {
            back.push((*it).id);
            it = (*it).prev;
        }
        let id = |p: *mut Node| if p.is_null() { -1 } else { (*p).id };
        (order, back, id(head), id(tail))
    }
}

fn check<C: Compare<f64> + Default>(case: &str) {
    let rows = as_list(&golden(UNIT, case)["value"]).clone();
    assert!(!rows.is_empty());
    for r in &rows {
        let r = as_list(r);
        let keys: Vec<f64> = as_list(&r[0]).iter().map(as_float).collect();
        let (from, to) = (as_int(&r[1]) as usize, as_int(&r[2]) as usize);
        let ids = |v: &Value| as_list(v).iter().map(as_int).collect::<Vec<_>>();
        let expected = (ids(&r[3]), ids(&r[4]), as_int(&r[5]), as_int(&r[6]));
        assert_eq!(
            run::<C>(&keys, from, to),
            expected,
            "{case}: keys={keys:?} range={from}..={to}"
        );
    }
}

#[test]
fn full_sort_ascending_matches_cpp() {
    check::<gd_core::typedefs::Comparator<f64>>("sort_full_ascending");
}

#[test]
fn full_sort_custom_comparator_matches_cpp() {
    check::<Greater>("sort_full_descending");
}

#[test]
fn sub_range_sorts_match_cpp() {
    check::<gd_core::typedefs::Comparator<f64>>("sort_sub_ranges");
}
