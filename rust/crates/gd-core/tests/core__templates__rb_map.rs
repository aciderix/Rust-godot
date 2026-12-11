//! Parity tests for unit core/templates/rb_map.
//! Goldens: port/golden/core__templates__rb_map/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__rb_map.cpp (rb_map.h unchanged, read with
//! `-fno-access-control`). A state is [size, is_empty, calculate_depth, [key, value] in
//! order, keys backward, shape]; the shape is the tree in pre-order (`[key, color]`, "nil"
//! for the sentinel), compared with `RBMap::_test_shape()`. The `CRASH_COND`s of
//! `operator[] const` run in child processes, as in the oracle.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/templates/rb_map

use core::ffi::c_void;
use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::os::memory::{_GlobalNilClass, Allocator, DefaultAllocator};
use gd_core::templates::pair::KeyValue;
use gd_core::templates::rb_map::{RBMap, RBMap_ConstIterator, RBMap_Element, RBMap_Iterator};
use gd_core::typedefs::{Comparator, Compare};
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden, tag};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};

const UNIT: &str = "core/templates/rb_map";
const CHILD_ENV: &str = "GD_RB_MAP_CHILD";

type M = RBMap<i32, i32>;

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
    let rec = format!("{function}|{error}|{message}|{ed}|{}", t as i64);
    if std::env::var_os(CHILD_ENV).is_some() {
        use std::io::Write;
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "REC {rec}");
        let _ = o.flush();
    }
    ERRORS
        .lock()
        .unwrap()
        .push((std::thread::current().id(), rec));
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
    kvs: Vec<(i64, i64)>,
    backward: Vec<i64>,
    shape: Vec<Option<(i64, i64)>>,
}

fn shape<C, A: Allocator>(m: &RBMap<i32, i32, C, A>) -> Vec<Option<(i64, i64)>> {
    m._test_shape()
        .into_iter()
        .map(|n| n.map(|(k, c)| (*k as i64, c as i64)))
        .collect()
}

fn state<C, A: Allocator>(m: &RBMap<i32, i32, C, A>) -> State {
    let mut backward = Vec::new();
    let mut e = m.back();
    while let Some(x) = e {
        backward.push(*x.key() as i64);
        e = x.prev();
    }
    State {
        size: m.size() as i64,
        empty: m.is_empty(),
        depth: m.calculate_depth() as i64,
        kvs: m
            .iter()
            .map(|kv| (*kv.key() as i64, kv.value as i64))
            .collect(),
        backward,
        shape: shape(m),
    }
}

fn ints(v: &Value) -> Vec<i64> {
    as_list(v).iter().map(as_int).collect()
}

fn pairs(v: &Value) -> Vec<(i64, i64)> {
    as_list(v)
        .iter()
        .map(|p| {
            let p = as_list(p);
            (as_int(&p[0]), as_int(&p[1]))
        })
        .collect()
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
        kvs: pairs(&v[3]),
        backward: ints(&v[4]),
        shape: shape_of(&v[5]),
    }
}

/// Ints and bools of a golden row, as strings.
fn mixed(v: &Value) -> Vec<String> {
    as_list(v)
        .iter()
        .map(|x| match tag(x) {
            "bool" => as_bool(x).to_string(),
            "String" => as_string(x),
            _ => as_int(x).to_string(),
        })
        .collect()
}

fn kv(k: i32, v: i32) -> KeyValue<i32, i32> {
    KeyValue::new(k, v)
}

// --- cases ---------------------------------------------------------------------------------

#[test]
fn sequence_matches_cpp() {
    install();
    take_errors();
    let mut m = M::new();
    let mut rows = Vec::new();
    let mut states = Vec::new();
    for i in 0..300 {
        let k = (i * 7919 + 13) % 101;
        if i % 3 == 2 {
            let r = m.erase(&k);
            rows.push(vec![
                "erase".into(),
                k.to_string(),
                r.to_string(),
                m.size().to_string(),
                m.calculate_depth().to_string(),
            ]);
        } else {
            let e = *m.insert(&k, &i).value();
            rows.push(vec![
                "insert".into(),
                k.to_string(),
                e.to_string(),
                m.size().to_string(),
                m.calculate_depth().to_string(),
            ]);
        }
        if i % 50 == 49 {
            states.push(state(&m));
        }
    }
    let v = value("sequence");
    let exp_rows: Vec<Vec<String>> = as_list(&v[0]).iter().map(mixed).collect();
    assert_eq!(rows, exp_rows);
    let exp_states: Vec<State> = as_list(&v[1]).iter().map(state_of).collect();
    assert_eq!(states, exp_states);
    assert_eq!(take_errors(), recs_of(&v[2]));
}

#[test]
fn ascending_descending_matches_cpp() {
    install();
    take_errors();
    let mut a = M::new();
    let mut d = M::new();
    for i in 0..64 {
        a.insert(&i, &(i * 10));
        d.insert(&(63 - i), &i);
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
    let mut m = M::new();
    for i in 0..32 {
        m.insert(&i, &-i);
    }
    let v = value("erase_all");
    let exp = as_list(&v[0]);
    for i in 0..32 {
        let k = (i * 13 + 5) % 32;
        let r = m.erase(&k);
        let again = m.erase(&k);
        let e = as_list(&exp[i as usize]);
        assert_eq!(k as i64, as_int(&e[0]));
        assert_eq!(r, as_bool(&e[1]));
        assert_eq!(again, as_bool(&e[2]));
        assert_eq!(state(&m), state_of(&e[3]), "after erasing {k}");
    }
    assert!(as_bool(&v[1]), "the root is freed with the last element");
    assert!(m._test_shape().is_empty() && m.front().is_none());
    assert_eq!(take_errors(), recs_of(&v[2]));
}

fn key_or_null(e: Option<&RBMap_Element<i32, i32>>) -> String {
    e.map_or("null".to_owned(), |e| e.key().to_string())
}

#[test]
fn lookups_match_cpp() {
    install();
    take_errors();
    let mut empty = M::new();
    let mut rows = vec![vec![
        key_or_null(empty.find(&1)),
        key_or_null(empty.find_closest(&1)),
        key_or_null(empty.lower_bound(&1)),
        key_or_null(empty.lower_bound_mut(&1).map(|e| &*e)),
        empty.has(&1).to_string(),
        empty.erase(&1).to_string(),
    ]];
    let mut m = M::new();
    for i in (10..=100).step_by(10) {
        m.insert(&i, &(i / 10));
    }
    for x in (0..=110).step_by(5) {
        let mut row = vec![
            x.to_string(),
            key_or_null(m.find(&x)),
            key_or_null(m.find_closest(&x)),
            key_or_null(m.lower_bound(&x)),
        ];
        row.push(key_or_null(m.lower_bound_mut(&x).map(|e| &*e)));
        row.push(m.has(&x).to_string());
        // The non-const overloads find the same elements.
        assert_eq!(key_or_null(m.find_mut(&x).map(|e| &*e)), row[1]);
        assert_eq!(key_or_null(m.find_closest_mut(&x).map(|e| &*e)), row[2]);
        rows.push(row);
    }
    let v = value("lookups");
    let exp: Vec<Vec<String>> = as_list(&v[0]).iter().map(mixed).collect();
    assert_eq!(rows, exp);
    assert_eq!(take_errors(), recs_of(&v[1]));
}

#[test]
fn subscript_matches_cpp() {
    install();
    take_errors();
    let mut m = M::new();
    let mut rows: Vec<String> = Vec::new();
    rows.push(m.index_mut(&5).to_string()); // inserts 5 -> 0
    *m.index_mut(&5) = 50;
    *m.index_mut(&7) += 3; // inserts 7 -> 0, then 3
    rows.push(m.index(&5).to_string());
    rows.push(m.index(&7).to_string());
    rows.push(m.size().to_string());
    let e: *mut RBMap_Element<i32, i32> = m.insert(&5, &55); // existing: new value
    // SAFETY: an element of `m`.
    unsafe {
        rows.push((*e).get().to_string());
        rows.push(core::ptr::eq(e, m.find(&5).unwrap()).to_string());
        *(*e).get_mut() = 56;
        *(*e).value_mut() += 1;
    }
    rows.push(m.index(&5).to_string());
    let v = value("subscript");
    assert_eq!(rows, mixed(&v[0]));
    assert_eq!(state(&m), state_of(&v[1]));
    assert_eq!(take_errors(), recs_of(&v[2]));
}

/// Child side of [`const_subscript_crashes_match_cpp`] (a no-op test in the normal run).
#[test]
fn child_case() {
    let Some(case) = std::env::var_os(CHILD_ENV) else {
        return;
    };
    install();
    match case.to_str().unwrap() {
        "const_subscript_empty" => {
            let m = M::new();
            let _ = m.index(&1);
        }
        "const_subscript_missing" => {
            let mut m = M::new();
            m.insert(&1, &1);
            let _ = m.index(&2);
        }
        c => panic!("unknown case {c}"),
    }
    println!("RETURNED");
}

#[test]
fn const_subscript_crashes_match_cpp() {
    use std::os::unix::process::ExitStatusExt;
    for case in ["const_subscript_empty", "const_subscript_missing"] {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "child_case", "--nocapture", "--test-threads=1"])
            .env(CHILD_ENV, case)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let recs: Vec<String> = text
            .lines()
            .filter_map(|l| l.find("REC ").map(|i| l[i + 4..].to_owned()))
            .collect();
        let v = value(case);
        assert_eq!(recs, recs_of(&v[0]), "{case}: records before the trap");
        assert!(!text.contains("RETURNED"), "{case}: must not return");
        let sig = out.status.signal().unwrap_or(-1);
        if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
            assert_eq!(sig as i64, as_int(&v[1]), "{case}: terminating signal");
        } else {
            assert_ne!(sig, -1, "{case}: must die from a signal");
        }
    }
}

#[test]
fn iterators_match_cpp() {
    install();
    take_errors();
    let mut m = M::from_slice(&[
        kv(5, 50),
        kv(1, 10),
        kv(4, 40),
        kv(2, 20),
        kv(3, 30),
        kv(1, 11),
    ]);
    let mut rows: Vec<String> = Vec::new();
    // SAFETY: the iterators point at elements of `m` (or are compared only).
    unsafe {
        let mut it = m.begin();
        rows.push((*it.ptr()).key().to_string());
        rows.push(it.get().value.to_string());
        it.inc();
        it.inc();
        rows.push((*it.ptr()).key().to_string());
        it.dec();
        rows.push((*it.ptr()).value.to_string());
        let mut it2 = RBMap_Iterator::<i32, i32>::default();
        rows.push(it2.is_valid().to_string());
        it2 = it; // operator=
        rows.push((it2 == it).to_string());
        rows.push((it2 != m.end()).to_string());
        (*it.ptr()).value = 21;
        let cm = &m;
        let cit = cm.begin_const();
        let mut cit2 = RBMap_ConstIterator::<i32, i32>::default();
        assert!(!cit2.is_valid()); // ConstIterator()
        cit2 = cit; // operator=
        cit2.inc();
        rows.push((*cit2.ptr()).key().to_string());
        cit2.dec();
        rows.push((cit2 == cit).to_string());
        rows.push(cm.end_const().is_valid().to_string());
        m.remove(&it); // removes key 2
        let e: *mut RBMap_Element<i32, i32> = m.find_mut(&4).unwrap();
        m.erase_element(e);
        m.erase_element(core::ptr::null_mut());
    }
    rows.push(m.front().unwrap().key_value().key().to_string());
    rows.push(m.back().unwrap().key_value().value.to_string());
    let v = value("iterators");
    assert_eq!(rows, mixed(&v[0]));
    assert_eq!(state(&m), state_of(&v[1]));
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
    let mut m = RBMap::<i32, i32, Greater>::new();
    for i in 0..20 {
        m.insert(&((i * 7) % 20), &i);
    }
    let v = value("custom_comparator");
    let order: Vec<(i64, i64)> = m
        .iter()
        .map(|kv| (*kv.key() as i64, kv.value as i64))
        .collect();
    assert_eq!(order, pairs(&v[0]));
    assert_eq!(shape(&m), shape_of(&v[1]));
    assert_eq!(m.calculate_depth() as i64, as_int(&v[2]));
    assert_eq!(*m.find_closest(&7).unwrap().key() as i64, as_int(&v[3]));
    assert_eq!(*m.lower_bound(&7).unwrap().key() as i64, as_int(&v[4]));
    assert_eq!(take_errors(), recs_of(&v[5]));
}

#[test]
fn copy_move_matches_cpp() {
    install();
    take_errors();
    let mut a = M::from_slice(&[kv(3, 30), kv(1, 10), kv(2, 20)]);
    let mut b = a.clone();
    let mut c = M::from_slice(&[kv(9, 90)]);
    c.assign(&a);
    a.insert(&10, &100);
    a.insert(&1, &11);
    let mv = M::from_moved(&mut b);
    let mut t = M::from_slice(&[kv(7, 70), kv(8, 80)]);
    t.assign_move(&mut c);
    let v = value("copy_move");
    assert_eq!(state(&a), state_of(&v[0]));
    assert_eq!(state(&b), state_of(&v[1]));
    assert_eq!(state(&c), state_of(&v[2]));
    assert_eq!(state(&mv), state_of(&v[3]));
    assert_eq!(state(&t), state_of(&v[4]));
    let mut d = M::from_slice(&[kv(1, 1)]);
    d.clone_from(&a); // operator=(const RBMap &)
    assert_eq!(state(&d), state(&a));
    assert_eq!(take_errors(), recs_of(&v[5]));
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
        let mut m = RBMap::<i32, i32, Comparator<i32>, CountingAllocator>::new();
        rows.push(counts());
        m.insert(&1, &1);
        rows.push(counts());
        m.insert(&2, &2);
        m.insert(&1, &3);
        *m.index_mut(&3) = 3;
        *m.index_mut(&2) = 4;
        rows.push(counts());
        m.erase(&2);
        rows.push(counts());
        m.clear();
        rows.push(counts());
        *m.index_mut(&4) = 4;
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
    let mut m = M::new();
    let nil = _GlobalNilClass::_nil().cast::<RBMap_Element<i32, i32>>();
    // SAFETY: the sentinel.
    let (after_red, after_black) = unsafe {
        m._set_color(nil, 0); // RED
        let after_red = (*_GlobalNilClass::_nil()).color;
        m._set_color(nil, 1); // BLACK
        (after_red, (*_GlobalNilClass::_nil()).color)
    };
    let v = value("set_color_nil");
    assert_eq!(after_red as i64, as_int(&v[0]));
    assert_eq!(after_black as i64, as_int(&v[1]));
    assert_eq!(take_errors(), recs_of(&v[2]));
}
