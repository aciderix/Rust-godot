//! Parity tests for unit core/templates/self_list.
//! Goldens: port/golden/core__templates__self_list/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__self_list.cpp and its DEV_ENABLED variant
//! core__templates__self_list.dev.cpp (`dev_*.json`: `cargo test -p gd-core --features dev
//! --test core__templates__self_list`).
//! The doctest TEST_CASE of tests/core/templates/test_self_list.cpp is `cpp_doctest_sort`.
// @godot-unit: core/templates/self_list

use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{
    DEV_ENABLED, ErrorHandlerList, ErrorHandlerType, add_error_handler,
};
use gd_core::templates::self_list::{
    SelfList, SelfList_List, SelfList_List_ConstIterator, SelfList_List_Iterator,
};
use gd_core::typedefs::Compare;
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden, tag};
use std::sync::Mutex;

const UNIT: &str = "core/templates/self_list";
const CHILD_ENV: &str = "GD_SELF_LIST_CHILD";

fn rows(case: &str) -> Vec<Value> {
    as_list(&golden(UNIT, case)["value"]).clone()
}

// --- errors --------------------------------------------------------------------------------

static ERRORS: Mutex<Vec<(std::thread::ThreadId, String)>> = Mutex::new(Vec::new());

#[allow(clippy::too_many_arguments)]
fn handler(
    _ud: *mut std::ffi::c_void,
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
        CoreGlobals::print_ready.store(true, std::sync::atomic::Ordering::Relaxed);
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
        .filter(|c| !(tag(c) == "String" && as_string(c) == "flush"))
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

// --- list inspection -----------------------------------------------------------------------

/// The owners' values, forward through `next()` then backward through `prev()` from the
/// last element.
fn order(list: &SelfList_List<i32>) -> (Vec<i64>, Vec<i64>) {
    let (mut fwd, mut bwd) = (Vec::new(), Vec::new());
    let mut last = core::ptr::null_mut::<SelfList<i32>>();
    let mut e = list.first();
    // SAFETY: the elements of the list and their owners are alive.
    unsafe {
        while !e.is_null() {
            fwd.push(*(*e).self_() as i64);
            last = e;
            e = (*e).next();
        }
        let mut e = last;
        while !e.is_null() {
            bwd.push(*(*e).self_() as i64);
            e = (*e).prev();
        }
    }
    (fwd, bwd)
}

fn order_of(v: &Value) -> (Vec<i64>, Vec<i64>) {
    let v = as_list(v);
    (
        as_list(&v[0]).iter().map(as_int).collect(),
        as_list(&v[1]).iter().map(as_int).collect(),
    )
}

// --- operations ----------------------------------------------------------------------------

#[test]
fn operations_match_cpp() {
    install();
    take_errors();
    const N: usize = 8;
    let mut vals: [i32; N] = [10, 11, 12, 13, 14, 15, 16, 17];
    let vp = vals.as_mut_ptr();
    // SAFETY: `vals` outlives the elements; the elements and the lists do not move while
    // linked, and every list is emptied before it is dropped.
    let mut els: [SelfList<i32>; N] = core::array::from_fn(|i| SelfList::new(unsafe { vp.add(i) }));
    let mut list = SelfList_List::new();
    let mut list2 = SelfList_List::new();
    let mut got: Vec<String> = Vec::new();
    macro_rules! row {
        ($step:expr) => {{
            let flags: Vec<bool> = els.iter().map(|e| e.in_list()).collect();
            got.push(format!(
                "{}|{:?}|{:?}|{:?}|{:?}",
                $step,
                order(&list),
                order(&list2),
                flags,
                take_errors()
            ));
        }};
    }
    let ep = els.as_mut_ptr();
    unsafe {
        row!("start");
        list.add(ep);
        row!("add 0");
        list.add(ep.add(1));
        row!("add 1");
        list.add_last(ep.add(2));
        row!("add_last 2");
        list.add(ep.add(3));
        row!("add 3");
        list.add(ep.add(1));
        row!("add 1 again");
        list.add_last(ep.add(2));
        row!("add_last 2 again");
        list2.add_last(ep.add(1));
        row!("list2.add_last 1 (in list)");
        list.remove(ep);
        row!("remove 0 (middle)");
        list.remove(ep.add(3));
        row!("remove 3 (first)");
        list.remove(ep.add(2));
        row!("remove 2 (last)");
        list.remove(ep.add(3));
        row!("remove 3 (not in a list)");
        list2.add(ep.add(4));
        row!("list2.add 4");
        list.remove(ep.add(4));
        row!("remove 4 (in list2)");
        (*ep.add(4)).remove_from_list();
        row!("4.remove_from_list");
        (*ep.add(4)).remove_from_list();
        row!("4.remove_from_list (not in a list)");
        (*ep.add(1)).remove_from_list();
        row!("1.remove_from_list (last element)");
        for i in 0..N {
            list.add_last(ep.add(i));
        }
        row!("add_last all");
        list.clear();
        row!("clear");
        list.clear();
        row!("clear (empty)");
        {
            let mut v = 99;
            let mut tmp = SelfList::new(&raw mut v);
            list.add(ep.add(5));
            list.add(&raw mut tmp);
            list.add_last(ep.add(6));
            row!("add 5, tmp, add_last 6");
        }
        row!("tmp destroyed");
        list.clear();
        row!("clear");
    }

    let exp: Vec<String> = rows("operations")
        .iter()
        .map(|r| {
            let r = as_list(r);
            let flags: Vec<bool> = as_list(&r[3]).iter().map(as_bool).collect();
            format!(
                "{}|{:?}|{:?}|{:?}|{:?}",
                as_string(&r[0]),
                order_of(&r[1]),
                order_of(&r[2]),
                flags,
                recs_of(&r[4])
            )
        })
        .collect();
    assert_eq!(got.len(), exp.len());
    for (g, e) in got.iter().zip(&exp) {
        assert_eq!(g, e);
    }
}

// --- sorting -------------------------------------------------------------------------------

#[derive(Default)]
struct Greater;
impl Compare<i32> for Greater {
    fn compare(&self, a: &i32, b: &i32) -> bool {
        a > b
    }
}

#[derive(Debug)]
struct Item {
    key: i32,
    id: i32,
}

#[derive(Default)]
struct KeyLess;
impl Compare<Item> for KeyLess {
    fn compare(&self, a: &Item, b: &Item) -> bool {
        a.key < b.key
    }
}

fn values(list: &SelfList_List<i32>) -> Vec<i64> {
    order(list).0
}

#[test]
fn sorting_matches_cpp() {
    let exp: Vec<(String, String)> = rows("sorting")
        .iter()
        .map(|r| {
            let r = as_list(r);
            let vals: Vec<String> = as_list(&r[1])
                .iter()
                .map(|v| {
                    if tag(v) == "int" {
                        as_int(v).to_string()
                    } else {
                        let p = as_list(v);
                        format!("{}:{}", as_int(&p[0]), as_int(&p[1]))
                    }
                })
                .collect();
            (as_string(&r[0]), vals.join(","))
        })
        .collect();
    let join = |v: Vec<i64>| {
        v.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let mut got: Vec<(String, String)> = Vec::new();
    // SAFETY: owners outlive the elements; nothing moves while linked; lists are emptied
    // before they are dropped.
    unsafe {
        let mut v = [3, 2, 5, 1, 4, 2, 9, 0, -1, 7];
        let vp = v.as_mut_ptr();
        let mut e: [SelfList<i32>; 10] = core::array::from_fn(|i| SelfList::new(vp.add(i)));
        let mut l = SelfList_List::new();
        for x in e.iter_mut() {
            l.add_last(x);
        }
        l.sort();
        got.push(("sort".into(), join(values(&l))));
        l.sort_custom::<Greater>();
        got.push(("sort_custom<Greater>".into(), join(values(&l))));
        l.clear();
    }
    unsafe {
        let mut v = 5;
        let mut e = SelfList::new(&raw mut v);
        let mut l = SelfList_List::new();
        l.sort();
        got.push(("sort (empty)".into(), join(values(&l))));
        l.add(&raw mut e);
        l.sort();
        got.push(("sort (one)".into(), join(values(&l))));
        l.clear();
    }
    unsafe {
        // Stability: equal keys keep their order.
        let mut items = [
            Item { key: 2, id: 0 },
            Item { key: 1, id: 1 },
            Item { key: 2, id: 2 },
            Item { key: 0, id: 3 },
            Item { key: 1, id: 4 },
            Item { key: 2, id: 5 },
            Item { key: 0, id: 6 },
        ];
        let ip = items.as_mut_ptr();
        let mut e: [SelfList<Item>; 7] = core::array::from_fn(|i| SelfList::new(ip.add(i)));
        let mut l = SelfList_List::new();
        for x in e.iter_mut() {
            l.add_last(x);
        }
        l.sort_custom::<KeyLess>();
        let mut out = Vec::new();
        let mut x = l.first();
        while !x.is_null() {
            let it = &*(*x).self_();
            out.push(format!("{}:{}", it.key, it.id));
            x = (*x).next();
        }
        got.push(("sort_custom<KeyLess> (stable)".into(), out.join(",")));
        l.clear();
    }
    assert_eq!(got, exp);
}

// --- iterators -----------------------------------------------------------------------------

#[test]
fn iterators_match_cpp() {
    let exp = rows("iterators");
    let ints = |v: &Value| -> Vec<i64> { as_list(v).iter().map(as_int).collect() };
    let mut vals = [10, 11, 12, 13];
    let vp = vals.as_mut_ptr();
    // SAFETY: owners outlive the elements; nothing moves while linked; the list is emptied
    // before it is dropped.
    unsafe {
        let mut els: [SelfList<i32>; 4] = core::array::from_fn(|i| SelfList::new(vp.add(i)));
        let ep = els.as_mut_ptr();
        let mut list = SelfList_List::new();
        for i in 0..4 {
            list.add_last(ep.add(i));
        }

        let mut fwd = Vec::new();
        let mut it = list.begin();
        while it != list.end() {
            fwd.push(*it.get() as i64);
            *it.get() += 100; // Iterator gives a mutable reference.
            it.inc();
        }
        assert_eq!(fwd, ints(&as_list(&exp[0])[1]), "Iterator ++");

        let mut cfwd = Vec::new();
        let mut cit = list.begin_const();
        while cit != list.end_const() {
            cfwd.push(*cit.get() as i64);
            cit.inc();
        }
        assert_eq!(cfwd, ints(&as_list(&exp[1])[1]), "ConstIterator ++");

        let mut bwd = Vec::new();
        let mut it = SelfList_List_Iterator::new(ep.add(3));
        while it != list.end() {
            bwd.push(*it.ptr() as i64);
            it.dec();
        }
        assert_eq!(bwd, ints(&as_list(&exp[2])[1]), "Iterator --");

        let mut cbwd = Vec::new();
        let mut cit = SelfList_List_ConstIterator::new(ep.add(3));
        while cit != list.end_const() {
            cbwd.push(*cit.ptr() as i64);
            cit.dec();
        }
        assert_eq!(cbwd, ints(&as_list(&exp[3])[1]), "ConstIterator --");

        let a = SelfList_List_Iterator::new(ep.add(1));
        let b = a;
        let d = SelfList_List_Iterator::<i32>::default();
        let ca: SelfList_List_ConstIterator<i32> = a.into();
        let cd = SelfList_List_ConstIterator::<i32>::default();
        let eq = vec![
            a == b,
            a != b,
            a == d,
            d == SelfList_List_Iterator::default(),
            ca == SelfList_List_ConstIterator::new(ep.add(1)),
            cd == SelfList_List_ConstIterator::default(),
            ca != cd,
        ];
        let exp_eq: Vec<bool> = as_list(&as_list(&exp[4])[1]).iter().map(as_bool).collect();
        assert_eq!(eq, exp_eq, "equality");

        list.clear();
    }
}

// --- DEV_ENABLED ---------------------------------------------------------------------------

/// Child side of [`dev_destroy_matches_cpp_dev_oracle`] (a no-op test in the normal run).
#[test]
fn child_case() {
    let Some(case) = std::env::var_os(CHILD_ENV) else {
        return;
    };
    install();
    assert_eq!(case.to_str().unwrap(), "dev_destroy_non_empty");
    // The element outlives the list (the trap ends the process first).
    let v: &'static mut i32 = Box::leak(Box::new(1));
    let e: &'static mut SelfList<i32> = Box::leak(Box::new(SelfList::new(v)));
    let mut l = Box::new(SelfList_List::new());
    // SAFETY: both stay at their addresses.
    unsafe { l.add(e) };
    drop(l);
    println!("RETURNED");
}

#[test]
fn dev_destroy_matches_cpp_dev_oracle() {
    if !DEV_ENABLED {
        return; // the oracle build has no DEV_ENABLED: see the module documentation
    }
    install();
    take_errors();
    {
        let mut v = 1;
        let mut e = SelfList::new(&raw mut v);
        let mut l = SelfList_List::new();
        // SAFETY: both stay at their addresses; the list is emptied first.
        unsafe {
            l.add(&raw mut e);
            l.remove(&raw mut e);
        }
    }
    assert_eq!(
        take_errors(),
        recs_of(&golden(UNIT, "dev_destroy_empty")["value"])
    );

    use std::os::unix::process::ExitStatusExt;
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_case", "--nocapture", "--test-threads=1"])
        .env(CHILD_ENV, "dev_destroy_non_empty")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let recs: Vec<String> = text
        .lines()
        .filter_map(|l| l.find("REC ").map(|i| l[i + 4..].to_owned()))
        .collect();
    let v = rows("dev_destroy_non_empty");
    assert_eq!(recs, recs_of(&v[0]), "records before the trap");
    assert!(!text.contains("RETURNED"), "must not return");
    let sig = out.status.signal().unwrap_or(-1);
    if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
        assert_eq!(sig as i64, as_int(&v[1]), "terminating signal");
    } else {
        assert_ne!(sig, -1, "must die from a signal");
    }
}

// --- C++ TEST_CASE (tests/core/templates/test_self_list.cpp) --------------------------------

// @godot-test: [SelfList] Sort
#[test]
fn cpp_doctest_sort() {
    const SIZE: usize = 5;
    let mut numbers: [i32; SIZE] = [3, 2, 5, 1, 4];
    let np = numbers.as_mut_ptr();
    // SAFETY: `numbers` outlives the elements; nothing moves while linked; the elements
    // leave the list before it is dropped.
    unsafe {
        let mut elements: [SelfList<i32>; SIZE] =
            core::array::from_fn(|i| SelfList::new(np.add(i)));
        let ep = elements.as_mut_ptr();

        let mut list = SelfList_List::new();
        for i in 0..SIZE {
            list.add_last(ep.add(i));
        }

        let mut it = list.first();
        for i in 0..SIZE {
            assert_eq!(*np.add(i), *(*it).self_());
            it = (*it).next();
        }

        list.sort();
        it = list.first();
        for i in 1..=SIZE {
            assert_eq!(i as i32, *(*it).self_());
            it = (*it).next();
        }

        for i in 0..SIZE {
            (*ep.add(i)).remove_from_list();
        }
    }
}
