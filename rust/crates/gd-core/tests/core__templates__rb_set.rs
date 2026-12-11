//! Parity tests for unit core/templates/rb_set.
//! Goldens: port/golden/core__templates__rb_set/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__rb_set.cpp (rb_set.h unchanged, read with
//! `-fno-access-control`). A state is [size, is_empty, calculate_depth, values in order,
//! values backward, shape]; the shape is the tree in pre-order (`[value, color]`, "nil" for
//! the sentinel), compared with `RBSet::_test_shape()`.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/templates/rb_set

use core::ffi::c_void;
use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::os::memory::{_GlobalNilClass, Allocator, DefaultAllocator};
use gd_core::templates::rb_set::{RBSet, RBSet_ConstIterator, RBSet_Element};
use gd_core::typedefs::{Comparator, Compare};
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden, tag};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};

const UNIT: &str = "core/templates/rb_set";

fn value(case: &str) -> Vec<Value> {
    as_list(&golden(UNIT, case)["value"]).clone()
}

// --- errors --------------------------------------------------------------------------------

static ERRORS: Mutex<Vec<(std::thread::ThreadId, String)>> = Mutex::new(Vec::new());

#[allow(clippy::too_many_arguments)]
fn handler(
    _ud: *mut c_void,
    function: &str,
    _file: &str,
    _line: i32,
    error: &str,
    message: &str,
    ed: bool,
    t: ErrorHandlerType,
) {
    ERRORS.lock().unwrap().push((
        std::thread::current().id(),
        format!("{function}|{error}|{message}|{ed}|{}", t as i64),
    ));
}

fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        CoreGlobals::print_ready.store(true, Relaxed);
        let h = Box::leak(Box::new(ErrorHandlerList {
            errfunc: Some(handler),
            ..Default::default()
        }));
        // SAFETY: the handler entry is leaked, so it outlives its registration.
        unsafe { add_error_handler(h) };
    });
}

fn take_errors() -> Vec<String> {
    let me = std::thread::current().id();
    let mut log = ERRORS.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = log.drain(..).partition(|(t, _)| *t == me);
    *log = rest;
    mine.into_iter().map(|(_, e)| e).collect()
}

fn recs_of(v: &Value) -> Vec<String> {
    as_list(v)
        .iter()
        .filter(|c| tag(c) != "String")
        .map(|c| {
            let c = as_list(c);
            format!(
                "{}|{}|{}|{}|{}",
                as_string(&c[1]),
                as_string(&c[2]),
                as_string(&c[3]),
                as_bool(&c[4]),
                as_int(&c[5])
            )
        })
        .collect()
}

// --- states --------------------------------------------------------------------------------

#[derive(PartialEq, Debug)]
struct State {
    size: i64,
    empty: bool,
    depth: i64,
    values: Vec<i64>,
    backward: Vec<i64>,
    shape: Vec<Option<(i64, i64)>>,
}

fn state<C, A: Allocator>(s: &RBSet<i32, C, A>) -> State {
    let mut backward = Vec::new();
    let mut e = s.back();
    while let Some(x) = e {
        backward.push(*x.get() as i64);
        e = x.prev();
    }
    State {
        size: s.size() as i64,
        empty: s.is_empty(),
        depth: s.calculate_depth() as i64,
        values: s.iter().map(|v| *v as i64).collect(),
        backward,
        shape: s
            ._test_shape()
            .into_iter()
            .map(|n| n.map(|(v, c)| (*v as i64, c as i64)))
            .collect(),
    }
}

fn ints(v: &Value) -> Vec<i64> {
    as_list(v).iter().map(as_int).collect()
}

fn shape_of(v: &Value) -> Vec<Option<(i64, i64)>> {
    as_list(v)
        .iter()
        .map(|n| {
            if tag(n) == "String" {
                assert_eq!(as_string(n), "nil");
                None
            } else {
                let n = as_list(n);
                Some((as_int(&n[0]), as_int(&n[1])))
            }
        })
        .collect()
}

fn state_of(v: &Value) -> State {
    let v = as_list(v);
    State {
        size: as_int(&v[0]),
        empty: as_bool(&v[1]),
        depth: as_int(&v[2]),
        values: ints(&v[3]),
        backward: ints(&v[4]),
        shape: shape_of(&v[5]),
    }
}

// --- cases ---------------------------------------------------------------------------------

#[test]
fn sequence_matches_cpp() {
    install();
    take_errors();
    let mut s = RBSet::<i32>::new();
    let mut rows = Vec::new();
    let mut states = Vec::new();
    for i in 0..300 {
        let v = (i * 7919 + 13) % 101;
        if i % 3 == 2 {
            let r = s.erase(&v);
            rows.push(format!(
                "erase {v} {r} {} {}",
                s.size(),
                s.calculate_depth()
            ));
        } else {
            let e = *s.insert(&v).get();
            rows.push(format!(
                "insert {v} {e} {} {}",
                s.size(),
                s.calculate_depth()
            ));
        }
        if i % 50 == 49 {
            states.push(state(&s));
        }
    }
    let v = value("sequence");
    let exp_rows: Vec<String> = as_list(&v[0])
        .iter()
        .map(|r| {
            let r = as_list(r);
            let res = if tag(&r[2]) == "bool" {
                as_bool(&r[2]).to_string()
            } else {
                as_int(&r[2]).to_string()
            };
            format!(
                "{} {} {res} {} {}",
                as_string(&r[0]),
                as_int(&r[1]),
                as_int(&r[3]),
                as_int(&r[4])
            )
        })
        .collect();
    assert_eq!(rows, exp_rows);
    let exp_states: Vec<State> = as_list(&v[1]).iter().map(state_of).collect();
    assert_eq!(states, exp_states);
    assert_eq!(take_errors(), recs_of(&v[2]));
}

#[test]
fn ascending_descending_matches_cpp() {
    install();
    take_errors();
    let mut a = RBSet::<i32>::new();
    let mut d = RBSet::<i32>::new();
    for i in 0..64 {
        a.insert(&i);
        d.insert(&(63 - i));
    }
    let v = value("ascending_descending");
    assert_eq!(state(&a), state_of(&v[0]));
    assert_eq!(state(&d), state_of(&v[1]));
    assert_eq!(take_errors(), recs_of(&v[2]));
}

#[test]
fn erase_all_matches_cpp() {
    install();
    take_errors();
    let mut s = RBSet::<i32>::new();
    for i in 0..32 {
        s.insert(&i);
    }
    let v = value("erase_all");
    let exp = as_list(&v[0]);
    for i in 0..32 {
        let x = (i * 13 + 5) % 32;
        let r = s.erase(&x);
        let again = s.erase(&x);
        let e = as_list(&exp[i as usize]);
        assert_eq!(x as i64, as_int(&e[0]));
        assert_eq!(r, as_bool(&e[1]));
        assert_eq!(again, as_bool(&e[2]));
        assert_eq!(state(&s), state_of(&e[3]), "after erasing {x}");
    }
    // The root is freed with the last element.
    assert!(as_bool(&v[1]));
    assert!(s._test_shape().is_empty() && s.calculate_depth() == 0);
    assert_eq!(s.front().is_none(), as_bool(&v[2]));
    assert_eq!(take_errors(), recs_of(&v[3]));
}

#[test]
fn find_lower_bound_matches_cpp() {
    install();
    take_errors();
    let v = value("find_lower_bound");
    let exp = as_list(&v[0]);
    let mut empty = RBSet::<i32>::new();
    let e0 = as_list(&exp[0]);
    assert_eq!(empty.find(&1).is_none(), as_bool(&e0[0]));
    assert_eq!(empty.lower_bound(&1).is_none(), as_bool(&e0[1]));
    assert_eq!(empty.has(&1), as_bool(&e0[2]));
    assert_eq!(empty.erase(&1), as_bool(&e0[3]));
    let mut s = RBSet::<i32>::new();
    for i in (10..=100).step_by(10) {
        s.insert(&i);
    }
    let opt = |e: Option<&RBSet_Element<i32>>| e.map_or("null".to_owned(), |e| e.get().to_string());
    let val = |v: &Value| {
        if tag(v) == "String" {
            as_string(v)
        } else {
            as_int(v).to_string()
        }
    };
    for (k, x) in (0..=110).step_by(5).enumerate() {
        let e = as_list(&exp[k + 1]);
        assert_eq!(x as i64, as_int(&e[0]));
        assert_eq!(opt(s.find(&x)), val(&e[1]), "find({x})");
        assert_eq!(opt(s.lower_bound(&x)), val(&e[2]), "lower_bound({x})");
        assert_eq!(s.has(&x), as_bool(&e[3]));
    }
    assert_eq!(take_errors(), recs_of(&v[1]));
}

#[test]
fn iterators_match_cpp() {
    install();
    take_errors();
    let mut s = RBSet::<i32>::from_slice(&[5, 1, 4, 2, 3]);
    let mut rows: Vec<String> = Vec::new();
    // SAFETY: the iterators point at elements of `s` (or are compared only).
    unsafe {
        let mut it = s.begin();
        rows.push(it.get().to_string());
        it.inc();
        rows.push(it.get().to_string());
        it.inc();
        it.inc();
        rows.push(it.get().to_string());
        it.dec();
        rows.push(it.get().to_string());
        rows.push((it == s.begin()).to_string());
        rows.push((it != s.end()).to_string());
        rows.push(it.is_valid().to_string());
        rows.push(s.end().is_valid().to_string());
        *it.get() = 3; // same value: the set stays ordered
        let cs = &s;
        let mut cit = cs.begin_const();
        cit.inc();
        rows.push(cit.get().to_string());
        cit.dec();
        rows.push(cit.get().to_string());
        rows.push((cit == cs.begin_const()).to_string());
        rows.push((cit != cs.end_const()).to_string());
        rows.push(RBSet_ConstIterator::<i32>::default().is_valid().to_string());
        let e: *mut RBSet_Element<i32> = s.find_mut(&3).unwrap();
        s.erase_element(e);
        s.erase_element(core::ptr::null_mut());
        let existing: *mut RBSet_Element<i32> = s.insert(&4);
        rows.push((*existing).get().to_string());
        rows.push(core::ptr::eq(existing, s.find(&4).unwrap()).to_string());
        rows.push(core::ptr::eq((*existing).next().unwrap(), s.find(&5).unwrap()).to_string());
        rows.push(core::ptr::eq((*existing).prev().unwrap(), s.find(&2).unwrap()).to_string());
    }
    let v = value("iterators");
    let exp: Vec<String> = as_list(&v[0])
        .iter()
        .map(|x| {
            if tag(x) == "bool" {
                as_bool(x).to_string()
            } else {
                as_int(x).to_string()
            }
        })
        .collect();
    assert_eq!(rows, exp);
    assert_eq!(state(&s), state_of(&v[1]));
    assert_eq!(take_errors(), recs_of(&v[2]));
}

#[derive(Default)]
struct Greater;
impl Compare<i32> for Greater {
    fn compare(&self, a: &i32, b: &i32) -> bool {
        a > b
    }
}

#[test]
fn custom_comparator_matches_cpp() {
    install();
    take_errors();
    let mut s = RBSet::<i32, Greater>::new();
    for i in 0..20 {
        s.insert(&((i * 7) % 20));
    }
    let v = value("custom_comparator");
    let order: Vec<i64> = s.iter().map(|x| *x as i64).collect();
    assert_eq!(order, ints(&v[0]));
    let shape: Vec<Option<(i64, i64)>> = s
        ._test_shape()
        .into_iter()
        .map(|n| n.map(|(v, c)| (*v as i64, c as i64)))
        .collect();
    assert_eq!(shape, shape_of(&v[1]));
    assert_eq!(s.calculate_depth() as i64, as_int(&v[2]));
    assert_eq!(take_errors(), recs_of(&v[3]));
}

#[test]
fn copy_move_matches_cpp() {
    install();
    take_errors();
    let mut a = RBSet::<i32>::from_slice(&[3, 1, 2, 3]);
    let mut b = a.clone();
    let mut c = RBSet::<i32>::from_slice(&[9]);
    c.assign(&a);
    a.insert(&10);
    let m = RBSet::from_moved(&mut b);
    let mut t = RBSet::<i32>::from_slice(&[7, 8]);
    t.assign_move(&mut c); // swaps: c gets t's old elements
    // `self = self` returns at once in C++; Rust cannot alias the two arguments.
    let self_ = RBSet::<i32>::from_slice(&[4]);
    let v = value("copy_move");
    assert_eq!(state(&a), state_of(&v[0]));
    assert_eq!(state(&b), state_of(&v[1]));
    assert_eq!(state(&c), state_of(&v[2]));
    assert_eq!(state(&m), state_of(&v[3]));
    assert_eq!(state(&t), state_of(&v[4]));
    assert_eq!(state(&self_), state_of(&v[5]));
    let mut d = RBSet::<i32>::from_slice(&[1]);
    d.clone_from(&a); // operator=(const RBSet &)
    assert_eq!(state(&d), state(&a));
    assert_eq!(take_errors(), recs_of(&v[6]));
}

static ALLOCS: AtomicI64 = AtomicI64::new(0);
static FREES: AtomicI64 = AtomicI64::new(0);

struct CountingAllocator;
impl Allocator for CountingAllocator {
    unsafe fn alloc(memory: usize) -> *mut c_void {
        ALLOCS.fetch_add(1, Relaxed);
        // SAFETY: caller's contract.
        unsafe { DefaultAllocator::alloc(memory) }
    }
    unsafe fn free(ptr: *mut c_void) {
        FREES.fetch_add(1, Relaxed);
        // SAFETY: caller's contract.
        unsafe { DefaultAllocator::free(ptr) }
    }
}

#[test]
fn allocator_matches_cpp() {
    install();
    take_errors();
    let counts = || vec![ALLOCS.load(Relaxed), FREES.load(Relaxed)];
    let mut rows = Vec::new();
    {
        let mut s = RBSet::<i32, Comparator<i32>, CountingAllocator>::new();
        rows.push(counts());
        s.insert(&1);
        rows.push(counts());
        s.insert(&2);
        s.insert(&3);
        s.insert(&2);
        rows.push(counts());
        s.erase(&2);
        rows.push(counts());
        s.erase(&1);
        s.erase(&3);
        rows.push(counts());
        s.insert(&4);
        s.insert(&5);
        s.clear();
        rows.push(counts());
        s.insert(&6);
    }
    rows.push(counts());
    let v = value("allocator");
    let exp: Vec<Vec<i64>> = as_list(&v[0]).iter().map(ints).collect();
    assert_eq!(rows, exp);
    assert_eq!(take_errors(), recs_of(&v[1]));
}

#[test]
fn set_color_nil_matches_cpp() {
    install();
    take_errors();
    let mut s = RBSet::<i32>::new();
    let nil = _GlobalNilClass::_nil().cast::<RBSet_Element<i32>>();
    // SAFETY: the sentinel.
    let (after_red, after_black) = unsafe {
        s._set_color(nil, 0); // RED
        let after_red = (*_GlobalNilClass::_nil()).color;
        s._set_color(nil, 1); // BLACK
        (after_red, (*_GlobalNilClass::_nil()).color)
    };
    let v = value("set_color_nil");
    assert_eq!(after_red as i64, as_int(&v[0]));
    assert_eq!(after_black as i64, as_int(&v[1]));
    assert_eq!(take_errors(), recs_of(&v[2]));
}

/// Sets used by several threads at once share the sentinel without data race.
#[test]
fn concurrent_sets() {
    std::thread::scope(|sc| {
        for t in 0..4 {
            sc.spawn(move || {
                let mut s = RBSet::<i32>::new();
                for i in 0..2000 {
                    s.insert(&((i * 31 + t) % 997));
                    if i % 3 == 0 {
                        s.erase(&((i * 17) % 997));
                    }
                }
                let v: Vec<i32> = s.iter().copied().collect();
                assert!(v.windows(2).all(|w| w[0] < w[1]));
            });
        }
    });
}
